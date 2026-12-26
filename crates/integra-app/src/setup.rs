//! Instalador y desinstalador (Windows; solo para el usuario actual, sin administrador).
//!
//! El instalador es el mismo `integra.exe`: si el archivo se llama con «instalador» o «setup»
//! (se publica como `Integra-<versión>-instalador-x64.exe`) o se abre con `--instalar`, enseña
//! una ventana para instalarlo. Instalar es:
//! - copiarse a `%LOCALAPPDATA%\Programs\Integra\integra.exe` (si ya hay uno, abierto o no, se
//!   aparta como `integra.exe.viejo`, igual que al actualizarse, y se borra al abrir);
//! - un acceso directo en el menú Inicio y, si se quiere, otro en el escritorio;
//! - asociar los `.integra` (y ofrecerse para `.wxmx` y `.wxm`), si se quiere;
//! - darse de alta en «Aplicaciones instaladas» de Windows (`HKCU\…\Uninstall\Integra`), con
//!   `integra.exe --desinstalar` para quitarlo.
//!
//! Desinstalar quita todo eso y los archivos del programa; los cuadernos y las preferencias
//! (`%APPDATA%\Integra`) se quedan.
//!
//! `INTEGRA_SIMULAR_INSTALACION=<carpeta>` instala dentro de esa carpeta (los accesos directos,
//! en `Menú Inicio` y `Escritorio` dentro de ella) y apunta en `registro.txt` lo que
//! escribiría en el registro, sin escribirlo. Es lo que usan las pruebas: así no se toca el
//! registro de este equipo.

use eframe::egui::{self, vec2, Color32, RichText};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Mutex};

use crate::theme::Palette;

/// La entrada de «Aplicaciones instaladas».
pub const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Integra";
const CLASSES: &str = r"HKCU\Software\Classes";
const DESCRIPTION: &str = "Cuaderno de cálculo simbólico";

/// Un valor del registro.
#[derive(Clone, Debug, PartialEq)]
pub enum RegValue {
    Str(String),
    Dword(u32),
}

/// Un cambio en el registro (siempre en `HKCU`).
#[derive(Clone, Debug, PartialEq)]
pub enum RegOp {
    /// `name: None` es el valor predeterminado de la clave.
    Set { key: String, name: Option<String>, value: RegValue },
    DeleteKey { key: String },
    DeleteValue { key: String, name: String },
}

fn set(key: &str, name: Option<&str>, value: &str) -> RegOp {
    RegOp::Set { key: key.into(), name: name.map(Into::into), value: RegValue::Str(value.into()) }
}

fn set_dword(key: &str, name: &str, value: u32) -> RegOp {
    RegOp::Set { key: key.into(), name: Some(name.into()), value: RegValue::Dword(value) }
}

/// Lo que asocia los cuadernos con `exe`: icono de cuaderno, doble clic para abrir y «Abrir
/// con → Integra» (también para los cuadernos de Maxima, sin quitarle el sitio a otro programa).
pub fn file_type_ops(exe: &str) -> Vec<RegOp> {
    let open = format!("\"{exe}\" \"%1\"");
    let icon = format!("\"{exe}\",1");
    let mut ops = vec![
        set(&format!(r"{CLASSES}\.integra"), None, "Integra.Cuaderno"),
        set(&format!(r"{CLASSES}\.integra"), Some("Content Type"), "application/x-integra"),
        set(&format!(r"{CLASSES}\Integra.Cuaderno"), None, "Cuaderno de Integra"),
        set(&format!(r"{CLASSES}\Integra.Cuaderno\DefaultIcon"), None, &icon),
        set(&format!(r"{CLASSES}\Integra.Cuaderno\shell\open\command"), None, &open),
        set(&format!(r"{CLASSES}\Integra.Maxima"), None, "Cuaderno de Maxima"),
        set(&format!(r"{CLASSES}\Integra.Maxima\DefaultIcon"), None, &icon),
        set(&format!(r"{CLASSES}\Integra.Maxima\shell\open\command"), None, &open),
        set(&format!(r"{CLASSES}\Applications\integra.exe\shell\open\command"), None, &open),
    ];
    for ext in [".wxmx", ".wxm"] {
        ops.push(set(&format!(r"{CLASSES}\{ext}\OpenWithProgids"), Some("Integra.Maxima"), ""));
    }
    ops
}

/// Lo contrario de `file_type_ops` (lo que no esté, no molesta).
fn file_type_removal() -> Vec<RegOp> {
    let mut ops: Vec<RegOp> = ["Integra.Cuaderno", "Integra.Maxima", r"Applications\integra.exe"].iter().map(|k| RegOp::DeleteKey { key: format!(r"{CLASSES}\{k}") }).collect();
    ops.push(RegOp::DeleteKey { key: format!(r"{CLASSES}\.integra") });
    for ext in [".wxmx", ".wxm"] {
        ops.push(RegOp::DeleteValue { key: format!(r"{CLASSES}\{ext}\OpenWithProgids"), name: "Integra.Maxima".into() });
    }
    ops
}

/// La entrada de «Aplicaciones instaladas»: nombre, versión, autor, icono y cómo se quita.
pub fn uninstall_ops(exe: &Path, version: &str, size_kb: u32) -> Vec<RegOp> {
    let e = exe.display().to_string();
    let dir = exe.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let k = UNINSTALL_KEY;
    vec![
        set(k, Some("DisplayName"), "Integra"),
        set(k, Some("DisplayVersion"), version),
        set(k, Some("Publisher"), "SifG22"),
        set(k, Some("Comments"), DESCRIPTION),
        set(k, Some("DisplayIcon"), &format!("{e},0")),
        set(k, Some("InstallLocation"), &dir),
        set(k, Some("UninstallString"), &format!("\"{e}\" --desinstalar")),
        set(k, Some("QuietUninstallString"), &format!("\"{e}\" --desinstalar --silencioso")),
        set(k, Some("URLInfoAbout"), "https://www.sifg.net"),
        set(k, Some("HelpLink"), "https://github.com/SifG22-Team/Integra"),
        set_dword(k, "NoModify", 1),
        set_dword(k, "NoRepair", 1),
        set_dword(k, "EstimatedSize", size_kb),
    ]
}

/// La carpeta de la simulación, si se ha pedido.
fn simulation() -> Option<PathBuf> {
    std::env::var_os("INTEGRA_SIMULAR_INSTALACION").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Dónde se instala: `%LOCALAPPDATA%\Programs\Integra` (como los programas que se instalan
/// solo para un usuario).
pub fn install_dir() -> Option<PathBuf> {
    match simulation() {
        Some(s) => Some(s.join("Programs").join("Integra")),
        None => std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("Integra")),
    }
}

/// ¿Es el ejecutable instalado (y no una copia suelta)?
pub fn is_installed_exe(exe: &Path) -> bool {
    let same = |a: &Path, b: &Path| a.display().to_string().to_lowercase() == b.display().to_string().to_lowercase();
    install_dir().is_some_and(|d| exe.parent().is_some_and(|p| same(p, &d)))
}

/// ¿Se llama este archivo como un instalador (`Integra-0.2.0-instalador-x64.exe`, `setup.exe`)?
pub fn named_as_installer() -> bool {
    std::env::current_exe().ok().and_then(|e| e.file_stem().map(|s| s.to_string_lossy().to_lowercase())).is_some_and(|s| s.contains("instalador") || s.contains("setup"))
}

/// Un programa de Windows por su ruta completa y sin ventana de consola.
fn system_tool(rel: &str) -> Command {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut cmd = Command::new(root.join("System32").join(rel));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Los argumentos de `reg.exe` para un cambio.
fn reg_args(op: &RegOp) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    match op {
        RegOp::Set { key, name, value } => {
            a.extend(["add".into(), key.clone()]);
            match name {
                Some(n) => a.extend(["/v".into(), n.clone()]),
                None => a.push("/ve".into()),
            }
            match value {
                RegValue::Str(s) => a.extend(["/t".into(), "REG_SZ".into(), "/d".into(), s.clone()]),
                RegValue::Dword(n) => a.extend(["/t".into(), "REG_DWORD".into(), "/d".into(), n.to_string()]),
            }
        }
        RegOp::DeleteKey { key } => a.extend(["delete".into(), key.clone()]),
        RegOp::DeleteValue { key, name } => a.extend(["delete".into(), key.clone(), "/v".into(), name.clone()]),
    }
    a.push("/f".into());
    a
}

/// Hace los cambios en el registro (en la simulación, los apunta en `registro.txt`). Si
/// falla una escritura, para y lo dice; los borrados que fallan no importan (no estaba).
pub fn apply_reg(ops: &[RegOp]) -> Result<(), String> {
    if let Some(sim) = simulation() {
        use std::io::Write;
        std::fs::create_dir_all(&sim).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(sim.join("registro.txt")).map_err(|e| e.to_string())?;
        for op in ops {
            writeln!(f, "reg {}", reg_args(op).join(" | ")).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    for op in ops {
        let ok = system_tool("reg.exe").args(reg_args(op)).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok {
            if let RegOp::Set { key, .. } = op {
                return Err(format!("no se pudo escribir {key}"));
            }
        }
    }
    Ok(())
}

/// ¿Existe la clave? (En la simulación, si se apuntó.)
fn key_exists(key: &str) -> bool {
    if let Some(sim) = simulation() {
        return std::fs::read_to_string(sim.join("registro.txt")).is_ok_and(|t| t.lines().rfind(|l| l.contains(key)).is_some_and(|l| l.starts_with("reg add")));
    }
    system_tool("reg.exe").args(["query", key]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Que el Explorador vuelva a leer los iconos de los archivos.
fn refresh_icons() {
    if simulation().is_none() {
        let _ = system_tool("ie4uinit.exe").arg("-show").status();
    }
}

/// Base64 (para pasarle a PowerShell la orden en UTF-16 sin problemas de comillas ni tildes).
fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Una cadena entre comillas simples de PowerShell.
fn ps_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn powershell(script: &str) -> Command {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut cmd = system_tool(r"WindowsPowerShell\v1.0\powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &base64(&utf16)]);
    cmd
}

fn run_powershell(script: &str) -> Result<(), String> {
    let out = powershell(script).output().map_err(|_| "no se pudo usar PowerShell".to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("error de PowerShell").to_string();
        Err(err)
    }
}

/// Las carpetas de los accesos directos, como expresiones de PowerShell: el menú Inicio y,
/// si se pide, el escritorio (los de Windows, que pueden estar en OneDrive).
fn shortcut_dirs(desktop: bool) -> Vec<String> {
    let mut v = Vec::new();
    match simulation() {
        Some(sim) => {
            for (name, wanted) in [("Menú Inicio", true), ("Escritorio", desktop)] {
                if wanted {
                    let d = sim.join(name);
                    let _ = std::fs::create_dir_all(&d);
                    v.push(ps_str(&d.display().to_string()));
                }
            }
        }
        None => {
            v.push("[Environment]::GetFolderPath('Programs')".into());
            if desktop {
                v.push("[Environment]::GetFolderPath('Desktop')".into());
            }
        }
    }
    v
}

fn create_shortcuts(exe: &Path, desktop: bool) -> Result<(), String> {
    let e = ps_str(&exe.display().to_string());
    let dir = ps_str(&exe.parent().map(|d| d.display().to_string()).unwrap_or_default());
    let script = format!(
        "$ErrorActionPreference = 'Stop'\n$sh = New-Object -ComObject WScript.Shell\nforeach ($d in @({})) {{\n  $l = $sh.CreateShortcut((Join-Path $d 'Integra.lnk'))\n  $l.TargetPath = {e}\n  $l.WorkingDirectory = {dir}\n  $l.IconLocation = {e} + ',0'\n  $l.Description = {}\n  $l.Save()\n}}\n",
        shortcut_dirs(desktop).join(", "),
        ps_str(DESCRIPTION)
    );
    run_powershell(&script)
}

/// Quita los accesos directos que llevan a `exe` (los de otro programa con el mismo nombre se
/// quedan).
fn remove_shortcuts(exe: &Path) -> Result<(), String> {
    let e = ps_str(&exe.display().to_string());
    let script = format!(
        "$sh = New-Object -ComObject WScript.Shell\nforeach ($d in @({})) {{\n  $p = Join-Path $d 'Integra.lnk'\n  if ((Test-Path -LiteralPath $p) -and ($sh.CreateShortcut($p).TargetPath -ieq {e})) {{ Remove-Item -LiteralPath $p -Force }}\n}}\n",
        shortcut_dirs(true).join(", ")
    );
    run_powershell(&script)
}

/// Qué se quiere al instalar.
#[derive(Clone, Copy, Debug)]
pub struct Choices {
    pub desktop: bool,
    pub associate: bool,
}

/// Cómo ha ido la instalación.
#[derive(Clone, Debug)]
pub struct Installed {
    pub exe: PathBuf,
    /// Lo que no ha salido pero no impide usar Integra.
    pub warnings: Vec<String>,
}

/// Instala este ejecutable (ver el principio del módulo).
pub fn install(choices: Choices) -> Result<Installed, String> {
    let src = std::env::current_exe().map_err(|_| "no sé dónde está este programa".to_string())?;
    let dir = install_dir().ok_or("no se encuentra la carpeta de programas del usuario (LOCALAPPDATA)")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    let exe = dir.join("integra.exe");
    if !is_installed_exe(&src) {
        let new = dir.join("integra.exe.nuevo");
        std::fs::copy(&src, &new).map_err(|e| format!("no se pudo copiar Integra a {}: {e}", dir.display()))?;
        if exe.exists() {
            // Si está abierto no se puede sobrescribir, pero sí apartar (como al actualizarse).
            crate::update::swap(&exe, &new)?;
        } else {
            std::fs::rename(&new, &exe).map_err(|e| format!("no se pudo poner Integra en {}: {e}", dir.display()))?;
        }
    }
    let mut warnings = Vec::new();
    if let Err(e) = create_shortcuts(&exe, choices.desktop) {
        warnings.push(format!("No se pudo crear el acceso directo ({e})."));
    }
    let e = exe.display().to_string();
    if choices.associate {
        match apply_reg(&file_type_ops(&e)) {
            Ok(()) => refresh_icons(),
            Err(err) => warnings.push(format!("No se pudieron asociar los cuadernos ({err}).")),
        }
    }
    let size_kb = std::fs::metadata(&exe).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    if let Err(err) = apply_reg(&uninstall_ops(&exe, crate::update::CURRENT, size_kb)) {
        warnings.push(format!("No saldrá en «Aplicaciones instaladas» ({err})."));
    }
    Ok(Installed { exe, warnings })
}

/// Tras actualizarse solo: si es el instalado, «Aplicaciones instaladas» enseña la versión nueva.
pub fn version_changed(exe: &Path, version: &str) {
    if is_installed_exe(exe) && key_exists(UNINSTALL_KEY) {
        let _ = apply_reg(&[set(UNINSTALL_KEY, Some("DisplayVersion"), version)]);
    }
}

/// Quita Integra: accesos directos, asociaciones, la entrada de «Aplicaciones instaladas» y los
/// archivos del programa. Si el que se está ejecutando es el instalado, sus archivos se borran
/// un momento después de cerrarse (un programa abierto no se puede borrar).
pub fn uninstall() -> Result<(), String> {
    let dir = install_dir().ok_or("no se encuentra la carpeta de programas del usuario (LOCALAPPDATA)")?;
    let exe = dir.join("integra.exe");
    let _ = remove_shortcuts(&exe);
    let mut ops = file_type_removal();
    ops.push(RegOp::DeleteKey { key: UNINSTALL_KEY.into() });
    apply_reg(&ops)?;
    refresh_icons();
    if !dir.exists() {
        return Ok(());
    }
    // Solo los archivos de Integra, por su nombre; la carpeta, solo si se queda vacía.
    let script = format!(
        "$dir = {}\nfor ($i = 0; $i -lt 30; $i++) {{\n  foreach ($n in @('integra.exe', 'integra.exe.viejo', 'integra.exe.nuevo')) {{ Remove-Item -LiteralPath (Join-Path $dir $n) -Force -ErrorAction SilentlyContinue }}\n  Get-ChildItem -LiteralPath $dir -Filter 'integra-*.descarga' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue\n  if (-not (Test-Path -LiteralPath (Join-Path $dir 'integra.exe'))) {{ break }}\n  Start-Sleep -Milliseconds 500\n}}\nif (-not (Get-ChildItem -LiteralPath $dir -Force)) {{ Remove-Item -LiteralPath $dir -Force }}\n",
        ps_str(&dir.display().to_string())
    );
    let running_from_dir = std::env::current_exe().is_ok_and(|e| is_installed_exe(&e));
    if running_from_dir {
        // Se espera a que este programa se cierre.
        powershell(&format!("Start-Sleep -Seconds 1\n{script}")).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|_| "no se pudo usar PowerShell".to_string())?;
        Ok(())
    } else {
        run_powershell(&script)
    }
}

/// `integra.exe --desinstalar [--silencioso]`: pregunta (si no es silencioso), desinstala y avisa.
pub fn run_uninstall(quiet: bool) -> ExitCode {
    if !quiet {
        let answer = rfd::MessageDialog::new()
            .set_title("Desinstalar Integra")
            .set_description("¿Quitar Integra de este equipo?\n\nTus cuadernos y tus preferencias no se borran.")
            .set_level(rfd::MessageLevel::Info)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            return ExitCode::SUCCESS;
        }
    }
    match uninstall() {
        Ok(()) => {
            if !quiet {
                rfd::MessageDialog::new().set_title("Integra").set_description("Integra se ha desinstalado.").set_level(rfd::MessageLevel::Info).set_buttons(rfd::MessageButtons::Ok).show();
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if quiet {
                eprintln!("{e}");
            } else {
                rfd::MessageDialog::new().set_title("Integra").set_description(format!("No se pudo desinstalar: {e}")).set_level(rfd::MessageLevel::Error).set_buttons(rfd::MessageButtons::Ok).show();
            }
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------------------
// La ventana del instalador
// ---------------------------------------------------------------------------

/// Opciones de `--instalar`.
#[derive(Default)]
pub struct SetupOptions {
    /// Instala sin ventana (`--sin-ventana`), con `--sin-escritorio` y `--sin-asociar`.
    pub quiet: bool,
    pub no_desktop: bool,
    pub no_associate: bool,
    pub shot: Option<PathBuf>,
    pub hidden: bool,
    pub dark: bool,
    pub scale: Option<f32>,
}

impl SetupOptions {
    pub fn parse(args: &[String]) -> SetupOptions {
        let mut o = SetupOptions::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--sin-ventana" => o.quiet = true,
                "--sin-escritorio" => o.no_desktop = true,
                "--sin-asociar" => o.no_associate = true,
                "--shot" => o.shot = it.next().map(PathBuf::from),
                "--oculto" => o.hidden = true,
                "--dark" => o.dark = true,
                "--escala" => o.scale = it.next().and_then(|s| s.replace(',', ".").parse().ok()).filter(|s: &f32| (0.5..=4.0).contains(s)),
                _ => {}
            }
        }
        o
    }
}

/// `--instalar`: con ventana o, con `--sin-ventana`, de una vez.
pub fn run_installer(opts: SetupOptions, icon: egui::IconData) -> ExitCode {
    if opts.quiet {
        return match install(Choices { desktop: !opts.no_desktop, associate: !opts.no_associate }) {
            Ok(done) => {
                println!("Integra {} instalada en {}.", crate::update::CURRENT, done.exe.display());
                for w in done.warnings {
                    println!("{w}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let mut viewport = egui::ViewportBuilder::default().with_title("Instalar Integra").with_icon(icon).with_inner_size([620.0, 440.0]).with_resizable(false).with_maximize_button(false);
    if opts.hidden {
        viewport = viewport.with_position([-30000.0, -30000.0]).with_active(false).with_taskbar(false);
    }
    let native = eframe::NativeOptions { viewport, ..Default::default() };
    match eframe::run_native("Instalar Integra", native, Box::new(move |cc| Ok(Box::new(SetupApp::new(cc, opts))))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

enum Stage {
    Ask,
    Working,
    Done(Installed),
    Failed(String),
}

struct SetupApp {
    pal: Palette,
    stage: Stage,
    desktop: bool,
    associate: bool,
    dir: Option<PathBuf>,
    /// Ya había un Integra en la carpeta.
    already: bool,
    result: Arc<Mutex<Option<Result<Installed, String>>>>,
    logo: Option<egui::TextureHandle>,
    shot: Option<PathBuf>,
    frame: u64,
    /// En la simulación con captura se pulsa «Instalar» solo, para ver la pantalla final.
    auto: bool,
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>, opts: SetupOptions) -> SetupApp {
        crate::theme::install_fonts(&cc.egui_ctx);
        if let Some(s) = opts.scale {
            cc.egui_ctx.set_zoom_factor(s);
        }
        let system_dark = cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark);
        let dark = opts.dark || (opts.shot.is_none() && system_dark == Some(true));
        let pal = Palette::of(dark);
        pal.apply(&cc.egui_ctx);
        let dir = install_dir();
        let already = dir.as_ref().is_some_and(|d| d.join("integra.exe").exists());
        let auto = opts.shot.is_some() && simulation().is_some();
        SetupApp { pal, stage: Stage::Ask, desktop: !opts.no_desktop, associate: !opts.no_associate, dir, already, result: Arc::new(Mutex::new(None)), logo: None, shot: opts.shot, frame: 0, auto }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.stage = Stage::Working;
        let choices = Choices { desktop: self.desktop, associate: self.associate };
        let slot = self.result.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = install(choices);
            *slot.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal.clone();
        let logo = self
            .logo
            .get_or_insert_with(|| {
                const N: usize = 128;
                ui.ctx().load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([N, N], &crate::icon::icon_rgba(N)), egui::TextureOptions::LINEAR)
            })
            .clone();
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(vec2(64.0, 64.0)));
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("Integra").size(28.0).strong().color(pal.text));
                ui.label(RichText::new(format!("Versión {} · {}, gratis", crate::update::CURRENT, DESCRIPTION.to_lowercase())).size(13.5).color(pal.text_dim));
            });
        });
    }

    fn accent_button(&self, ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(egui::Button::new(RichText::new(text).size(15.0).strong().color(self.pal.on_accent)).fill(self.pal.accent).corner_radius(8.0).min_size(vec2(130.0, 36.0)))
    }

    fn plain_button(&self, ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(egui::Button::new(RichText::new(text).size(15.0).color(self.pal.text)).fill(self.pal.button).corner_radius(8.0).min_size(vec2(110.0, 36.0)))
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        ctx.request_repaint();
        let settled = match self.stage {
            Stage::Ask => !self.auto,
            Stage::Working => false,
            Stage::Done(_) | Stage::Failed(_) => true,
        };
        if settled && self.frame >= 30 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            if let Err(e) = image::save_buffer(&path, image.as_raw(), w as u32, h as u32, image::ColorType::Rgba8) {
                eprintln!("no se pudo guardar la captura: {e}");
            }
            self.shot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        if self.auto && self.frame == 8 {
            if let Stage::Ask = self.stage {
                self.start(ctx);
            }
        }
        if let Stage::Working = self.stage {
            if let Some(r) = self.result.lock().unwrap().take() {
                self.stage = match r {
                    Ok(done) => Stage::Done(done),
                    Err(e) => Stage::Failed(e),
                };
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let pal = self.pal.clone();
        let frame = egui::Frame::new().fill(pal.page).inner_margin(egui::Margin::symmetric(32, 26));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            self.header(ui);
            ui.add_space(18.0);
            let card = egui::Frame::new().fill(pal.cell).stroke(egui::Stroke::new(1.0_f32, pal.cell_border)).corner_radius(12.0).inner_margin(egui::Margin::same(18));
            let mut close = false;
            let mut launch: Option<PathBuf> = None;
            let mut go = false;
            card.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(190.0);
                match &self.stage {
                    Stage::Ask => {
                        ui.label(RichText::new("Se instalará solo para ti, sin permisos de administrador, en:").size(14.0).color(pal.text));
                        ui.add_space(4.0);
                        let dir = self.dir.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "(no se encuentra la carpeta)".into());
                        ui.label(RichText::new(dir).monospace().size(12.5).color(pal.text_dim));
                        if self.already {
                            ui.add_space(6.0);
                            ui.label(RichText::new("Ya hay un Integra en esa carpeta: se cambiará por esta versión. Tus cuadernos y tus preferencias no se tocan.").size(13.0).color(pal.note));
                        }
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.desktop, RichText::new("Acceso directo en el escritorio (en el menú Inicio, siempre)").size(14.0));
                        ui.add_space(2.0);
                        ui.checkbox(&mut self.associate, RichText::new("Abrir los cuadernos .integra con Integra (doble clic e icono)").size(14.0));
                    }
                    Stage::Working => {
                        ui.add_space(50.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(22.0).color(pal.accent));
                            ui.label(RichText::new("Instalando…").size(16.0).color(pal.text));
                        });
                    }
                    Stage::Done(done) => {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                            let green = if pal.dark { Color32::from_rgb(0x5E, 0xD0, 0x8A) } else { Color32::from_rgb(0x2E, 0x9E, 0x5B) };
                            let p = ui.painter();
                            p.circle_filled(r.center(), 17.0, green);
                            let c = r.center();
                            p.line_segment([c + vec2(-8.0, 0.5), c + vec2(-2.5, 6.0)], egui::Stroke::new(3.2_f32, Color32::WHITE));
                            p.line_segment([c + vec2(-2.5, 6.0), c + vec2(8.5, -6.0)], egui::Stroke::new(3.2_f32, Color32::WHITE));
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("Integra {} está instalado", crate::update::CURRENT)).size(19.0).strong().color(pal.text));
                        });
                        ui.add_space(10.0);
                        let where_ = if self.desktop { "en el menú Inicio y en el escritorio" } else { "en el menú Inicio" };
                        ui.label(RichText::new(format!("Lo tienes {where_}. Cuando sale una versión nueva, avisa y se pone con un clic.")).size(14.0).color(pal.text));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Para quitarlo: Configuración → Aplicaciones → Aplicaciones instaladas → Integra → Desinstalar.").size(13.0).color(pal.text_dim));
                        for w in &done.warnings {
                            ui.add_space(4.0);
                            ui.label(RichText::new(w).size(13.0).color(pal.note));
                        }
                    }
                    Stage::Failed(e) => {
                        ui.label(RichText::new("No se ha podido instalar").size(19.0).strong().color(pal.error));
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("{e}.")).size(14.0).color(pal.text));
                        ui.add_space(8.0);
                        ui.label(RichText::new("Integra también funciona sin instalar: este mismo archivo se puede abrir tal cual.").size(13.0).color(pal.text_dim));
                    }
                }
            });
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match &self.stage {
                Stage::Ask => {
                    if self.accent_button(ui, if self.already { "Actualizar" } else { "Instalar" }).clicked() && self.dir.is_some() {
                        go = true;
                    }
                    ui.add_space(8.0);
                    if self.plain_button(ui, "Cancelar").clicked() {
                        close = true;
                    }
                }
                Stage::Working => {}
                Stage::Done(done) => {
                    if self.accent_button(ui, "Abrir Integra").clicked() {
                        launch = Some(done.exe.clone());
                    }
                    ui.add_space(8.0);
                    if self.plain_button(ui, "Cerrar").clicked() {
                        close = true;
                    }
                }
                Stage::Failed(_) => {
                    if self.plain_button(ui, "Cerrar").clicked() {
                        close = true;
                    }
                }
            });
            if go {
                self.start(ctx);
            }
            if let Some(exe) = launch {
                // En la simulación no se abre nada.
                if simulation().is_none() {
                    let _ = Command::new(exe).spawn();
                }
                close = true;
            }
            if close && self.shot.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        self.screenshot(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_como_el_estandar() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
    }

    #[test]
    fn ordenes_del_registro() {
        let ops = uninstall_ops(Path::new(r"C:\U\Programs\Integra\integra.exe"), "0.2.0", 14000);
        let args: Vec<Vec<String>> = ops.iter().map(reg_args).collect();
        assert!(args.iter().any(|a| a.join(" ") == format!(r"add {UNINSTALL_KEY} /v UninstallString /t REG_SZ /d {} /f", "\"C:\\U\\Programs\\Integra\\integra.exe\" --desinstalar")));
        assert!(args.iter().any(|a| a.join(" ") == format!(r"add {UNINSTALL_KEY} /v InstallLocation /t REG_SZ /d C:\U\Programs\Integra /f")));
        assert!(args.iter().any(|a| a.join(" ") == format!("add {UNINSTALL_KEY} /v EstimatedSize /t REG_DWORD /d 14000 /f")));
        // Quitar la asociación no borra la de otro programa con los cuadernos de Maxima: solo
        // el valor de Integra.
        let rm: Vec<String> = file_type_removal().iter().map(|o| reg_args(o).join(" ")).collect();
        assert!(rm.contains(&r"delete HKCU\Software\Classes\.wxmx\OpenWithProgids /v Integra.Maxima /f".to_string()));
        assert!(!rm.iter().any(|r| r.ends_with(r"Classes\.wxmx /f")));
        assert_eq!(ps_str("C:\\O'Neil\\x"), "'C:\\O''Neil\\x'");
    }
}
