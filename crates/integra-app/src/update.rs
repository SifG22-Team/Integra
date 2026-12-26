//! Actualización automática (Windows). Al abrir Integra, si está activado en Preferencias, y
//! desde Ayuda → «Buscar actualizaciones», un hilo lee el manifiesto de la última versión
//! publicada. Si es más nueva que esta, baja el ejecutable de este procesador al lado del
//! actual, comprueba su SHA-256 y solo entonces la ofrece. Al aceptar, el `.exe` en uso se
//! renombra a `integra.exe.viejo` (Windows deja renombrar un programa abierto), el nuevo ocupa
//! su sitio y se ofrece reiniciar; el viejo se borra la siguiente vez que se abre.
//!
//! El manifiesto (`latest.json`) va en cada versión de GitHub junto a los ejecutables:
//!
//! ```json
//! {"version": "0.1.1", "notes": "…",
//!  "x64": {"url": "https://…/Integra-0.1.1-x64.exe", "sha256": "…"},
//!  "arm64": {"url": "https://…/Integra-0.1.1-arm64.exe", "sha256": "…"}}
//! ```
//!
//! Para bajar y para el SHA-256 se usan `curl.exe` y `certutil.exe` de Windows, por su ruta
//! completa y sin ventana: el programa no lleva cliente de red y no manda ningún dato.
//! Ningún fallo molesta: si se buscó solo, se calla; si lo pidió el usuario, se lo dice.
//! `INTEGRA_NO_UPDATE=1` lo desactiva. En las autopruebas no se llama nunca a la red.

use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// De dónde se lee la última versión.
pub const MANIFEST_URL: &str = "https://github.com/SifG22-Team/Integra/releases/latest/download/latest.json";
/// Solo se baja de las versiones de este repositorio.
const DOWNLOAD_PREFIX: &str = "https://github.com/SifG22-Team/Integra/releases/download/";
/// La página a la que se manda cuando no se puede actualizar solo.
pub const RELEASES_PAGE: &str = "https://github.com/SifG22-Team/Integra/releases/latest";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Todavía no se ha buscado.
    Idle,
    Checking,
    /// Buscado: esta es la última.
    UpToDate,
    /// Bajada y comprobada: lista para ponerse.
    Ready { version: String, notes: String, file: PathBuf },
    /// Ya está en su sitio: se usará al abrir Integra otra vez.
    Installed { version: String },
    Failed(String),
}

/// Una versión publicada, para este procesador.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
}

/// El nombre de este procesador en el manifiesto.
pub fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

/// Los números de una versión («0.10.2» → [0, 10, 2]); `None` si no son solo números y puntos.
fn version_numbers(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    if v.is_empty() {
        return None;
    }
    v.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// ¿`candidate` es posterior a `current`? Lo que no se entiende no es más nuevo.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (version_numbers(candidate), version_numbers(current)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        _ => false,
    }
}

/// Lee el manifiesto y se queda con lo de este procesador. Solo vale una dirección https de
/// las versiones de Integra y un SHA-256 completo.
pub fn parse_manifest(text: &str, arch: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| "el aviso de versión no se entiende".to_string())?;
    let version = v["version"].as_str().filter(|s| version_numbers(s).is_some()).ok_or("el aviso de versión no dice cuál es")?.to_string();
    let entry = &v[arch];
    let url = entry["url"].as_str().filter(|u| u.starts_with(DOWNLOAD_PREFIX) && !u.contains(['"', ' ', '\\'])).ok_or("no hay descarga para este equipo")?.to_string();
    let sha256 = entry["sha256"].as_str().map(|s| s.trim().to_ascii_lowercase()).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("falta la huella de la descarga")?;
    let notes = v["notes"].as_str().unwrap_or_default().to_string();
    Ok(Release { version, notes, url, sha256 })
}

/// Las novedades en texto llano (vienen en Markdown): sin negritas ni enlaces, y cortas.
pub fn plain_notes(notes: &str) -> String {
    let mut out = String::new();
    for line in notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let line = line.replace("**", "").replace('`', "");
        let line = line.trim_start_matches(['-', '*', '#', ' ']);
        out.push_str("• ");
        out.push_str(line);
        out.push('\n');
        if out.chars().count() > 700 {
            out.push_str("…\n");
            break;
        }
    }
    out.trim_end().to_string()
}

/// La huella de entre lo que escribe `certutil -hashfile … SHA256` (en Windows antiguos, con
/// espacios entre los bytes).
pub fn parse_certutil(text: &str) -> Option<String> {
    text.lines().map(|l| l.replace(' ', "").trim().to_ascii_lowercase()).find(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Un programa de Windows por su ruta completa (no el que haya en la carpeta o en el PATH) y
/// sin ventana de consola.
fn system_tool(exe: &str) -> Command {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut cmd = Command::new(root.join("System32").join(exe));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = system_tool("curl.exe")
        .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-A", "Integra"])
        .args(args)
        .output()
        .map_err(|_| "no se pudo usar curl de Windows".to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err("no hay conexión o GitHub no responde".into())
    }
}

fn sha256(file: &Path) -> Result<String, String> {
    let out = system_tool("certutil.exe").arg("-hashfile").arg(file).arg("SHA256").output().map_err(|_| "no se pudo comprobar la descarga".to_string())?;
    parse_certutil(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "no se pudo comprobar la descarga".to_string())
}

/// Dónde se deja la descarga de una versión: al lado del ejecutable (para poder cambiarlo
/// por ella con un simple cambio de nombre).
fn download_path(exe: &Path, version: &str) -> PathBuf {
    let safe: String = version.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    exe.with_file_name(format!("integra-{safe}.descarga"))
}

/// Busca la última versión y, si es más nueva, la baja y la comprueba.
fn check() -> Result<Status, String> {
    let text = curl(&["--max-time", "20", MANIFEST_URL])?;
    let release = parse_manifest(&String::from_utf8_lossy(&text), arch())?;
    if !is_newer(&release.version, CURRENT) {
        return Ok(Status::UpToDate);
    }
    let exe = std::env::current_exe().map_err(|_| "no sé dónde está Integra".to_string())?;
    let file = download_path(&exe, &release.version);
    let ready = Status::Ready { version: release.version.clone(), notes: plain_notes(&release.notes), file: file.clone() };
    // Ya bajada otra vez y sigue entera.
    if file.exists() && sha256(&file).is_ok_and(|h| h == release.sha256) {
        return Ok(ready);
    }
    let target = file.to_string_lossy().to_string();
    if curl(&["--max-time", "900", "-o", &target, &release.url]).is_err() {
        let _ = std::fs::remove_file(&file);
        return Err("no se pudo bajar la versión nueva (¿la carpeta de Integra deja escribir?)".into());
    }
    if sha256(&file)? != release.sha256 {
        let _ = std::fs::remove_file(&file);
        return Err("la descarga no coincide con la publicada; no se ha instalado".into());
    }
    Ok(ready)
}

/// Pone la versión bajada en el sitio del ejecutable. El que está en uso queda como
/// `integra.exe.viejo` hasta la próxima vez que se abra.
pub fn install(file: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|_| "no sé dónde está Integra".to_string())?;
    swap(&exe, file)?;
    // Si es el instalado, «Aplicaciones instaladas» de Windows enseña la versión nueva.
    if let Some(v) = file.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("integra-")).and_then(|n| n.strip_suffix(".descarga")) {
        crate::setup::version_changed(&exe, v);
    }
    Ok(())
}

fn old_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".viejo");
    exe.with_file_name(name)
}

pub(crate) fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("no se pudo apartar la versión actual: {e}"))?;
    if let Err(e) = std::fs::rename(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("no se pudo poner la versión nueva: {e}"));
    }
    Ok(())
}

/// Al abrir: borra lo que dejó la actualización anterior (el ejecutable viejo y descargas de
/// versiones que ya no son más nuevas que esta).
pub fn clean_up() {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::remove_file(old_path(&exe));
    let Some(dir) = exe.parent() else { return };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if let Some(v) = name.strip_prefix("integra-").and_then(|n| n.strip_suffix(".descarga")) {
            if !is_newer(v, CURRENT) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Lo mismo que el aviso y su botón, pero de una vez y sin ventana (`integra --actualizar`).
pub fn update_now() -> Result<String, String> {
    clean_up();
    match check()? {
        Status::Ready { version, file, .. } => {
            install(&file)?;
            Ok(format!("Integra {version} instalada (antes, la {CURRENT})."))
        }
        _ => Ok(format!("Integra está al día (versión {CURRENT}).")),
    }
}

/// Abre Integra otra vez (con el cuaderno que estaba abierto, si tenía archivo).
pub fn relaunch(file: Option<&Path>) {
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = Command::new(exe);
        if let Some(f) = file {
            cmd.arg(f);
        }
        let _ = cmd.spawn();
    }
}

/// ¿Se puede buscar solo? No, si se ha pedido que no con la variable de entorno.
pub fn allowed() -> bool {
    std::env::var_os("INTEGRA_NO_UPDATE").is_none_or(|v| v.is_empty() || v == "0")
}

/// El estado de la actualización, compartido con el hilo que busca.
#[derive(Clone)]
pub struct Updater {
    status: Arc<Mutex<Status>>,
}

impl Default for Updater {
    fn default() -> Self {
        Updater { status: Arc::new(Mutex::new(Status::Idle)) }
    }
}

impl Updater {
    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or(Status::Idle)
    }

    pub fn set(&self, s: Status) {
        if let Ok(mut g) = self.status.lock() {
            *g = s;
        }
    }

    /// Busca en segundo plano (si no se está buscando ya) y avisa a la ventana al acabar.
    pub fn check(&self, ctx: &egui::Context) {
        if matches!(self.status(), Status::Checking | Status::Installed { .. }) {
            return;
        }
        self.set(Status::Checking);
        let (this, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            this.set(check().unwrap_or_else(Status::Failed));
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versiones() {
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(is_newer("1.0.1", "1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        // Lo que no se entiende no es más nuevo.
        assert!(!is_newer("", "0.1.0"));
        assert!(!is_newer("2.0-beta", "0.1.0"));
        assert!(!is_newer("../x", "0.1.0"));
    }

    #[test]
    fn manifiesto() {
        let sha = "e46b06032b3500a53b7ef8adf2cbb75df8fc692e22c437f78748eafe58180422";
        let text = format!(
            r#"{{"version": "0.2.0", "notes": "- **Nuevo**: `Si(x)`\n- Arreglos",
                "x64": {{"url": "{DOWNLOAD_PREFIX}v0.2.0/Integra-0.2.0-x64.exe", "sha256": "{}"}},
                "arm64": {{"url": "{DOWNLOAD_PREFIX}v0.2.0/Integra-0.2.0-arm64.exe", "sha256": "{sha}"}}}}"#,
            sha.to_uppercase()
        );
        let r = parse_manifest(&text, "x64").unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.sha256, sha);
        assert!(r.url.ends_with("Integra-0.2.0-x64.exe"));
        assert_eq!(plain_notes(&r.notes), "• Nuevo: Si(x)\n• Arreglos");
        assert!(parse_manifest(&text, "arm64").unwrap().url.ends_with("-arm64.exe"));
        // Sin descarga para el procesador, con otra web, sin https o sin huella: no vale.
        assert!(parse_manifest(&text, "riscv").is_err());
        assert!(parse_manifest(&text.replace("SifG22-Team/Integra", "otro/sitio"), "x64").is_err());
        assert!(parse_manifest(&text.replace("https://", "http://"), "x64").is_err());
        assert!(parse_manifest(&text.replace(&sha.to_uppercase(), "abc"), "x64").is_err());
        assert!(parse_manifest(&text.replace("0.2.0\", \"notes", "dos\", \"notes"), "x64").is_err());
        assert!(parse_manifest("<html>", "x64").is_err());
    }

    #[test]
    fn huella_de_certutil() {
        let sha = "78a61c3ca5a3694c9295373695a4e40bdd4adf44fe224b7d55a24192b74cdad2";
        let new = format!("SHA256 hash of x.exe:\r\n{sha}\r\nCertUtil: -hashfile command completed successfully.\r\n");
        assert_eq!(parse_certutil(&new).as_deref(), Some(sha));
        let spaced: String = sha.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join(" ");
        assert_eq!(parse_certutil(&format!("SHA256 hash:\r\n{spaced}\r\nCertUtil: ok")).as_deref(), Some(sha));
        assert_eq!(parse_certutil("CertUtil: error"), None);
    }

    #[test]
    fn cambio_de_ejecutable() {
        let dir = std::env::temp_dir().join(format!("integra-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("integra.exe");
        std::fs::write(&exe, "vieja").unwrap();
        let new = download_path(&exe, "0.2.0");
        assert_eq!(new.file_name().unwrap(), "integra-0.2.0.descarga");
        std::fs::write(&new, "nueva").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nueva");
        assert_eq!(std::fs::read_to_string(dir.join("integra.exe.viejo")).unwrap(), "vieja");
        assert!(!new.exists());
        // Si la nueva no está, la actual se queda donde estaba.
        assert!(swap(&exe, &new).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nueva");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
