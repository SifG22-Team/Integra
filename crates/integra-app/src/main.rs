#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assist;
mod azar;
mod explorer;
mod find;
mod highlight;
mod icon;
mod icons;
mod mathview;
mod pdf;
mod plotview;
mod raster;
mod pretty;
mod report;
mod richtext;
mod selftest;
mod setup;
mod svg;
mod theme;
mod update;

use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui;

fn window_icon() -> egui::IconData {
    const N: usize = 64;
    egui::IconData { rgba: icon::icon_rgba(N), width: N as u32, height: N as u32 }
}

/// Tarjeta gráfica en modo de bajo consumo y solo Vulkan si lo hay (como en Voltio: un
/// cuaderno no necesita más y así gasta menos memoria).
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut create = WgpuSetupCreateNew::default();
    if wgpu::Backends::from_env().is_none() && vulkan_available() {
        create.instance_descriptor.backends = wgpu::Backends::VULKAN;
    }
    create.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
    let base = create.device_descriptor.clone();
    create.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..base(adapter) });
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(create), ..Default::default() }
}

fn vulkan_available() -> bool {
    use eframe::wgpu;
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..Default::default() });
    instance.enumerate_adapters(wgpu::Backends::VULKAN).iter().any(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
}

const MIN_W: f32 = 760.0;
const MIN_H: f32 = 440.0;

fn main() -> ExitCode {
    if std::env::var_os("VK_LOADER_DRIVERS_DISABLE").is_none() {
        std::env::set_var("VK_LOADER_DRIVERS_DISABLE", "*dzn*");
    }
    // Uso: integra [cuaderno.integra | archivo.wxmx | archivo.wxm | archivo.mac]
    //
    // Opciones para revisar y probar (como en Voltio):
    //   --selftest <guion>   autoprueba (basico, autocompletar, paleta, asistente, maxima,
    //                        practicas, errores…); el informe va junto a --shot
    //   --shot <png>         guarda una captura y sale
    //   --oculto             ventana fuera de la pantalla, sin foco ni botón en la barra
    //   --tam 1280x720       tamaño de la ventana en píxeles; --escala 1.5 píxeles por punto
    //   --dark               tema oscuro;  --ir <n> baja a la celda n
    //   --prueba <nombre>    abre un cuaderno de prueba sin nombre (practica1 … practica4,
    //                        primeros_pasos: están en crates/integra-core/tests/cuadernos)
    //   --abrir ayuda,acerca,integrar,matriz,grafica,resolver,guardar,iconos,buscar  abre ventanas
    //   --convertir <entrada> <salida>   convierte entre .integra, .wxmx y .wxm sin ventana
    //   --registrar          asocia .integra con este ejecutable (doble clic, icono)
    //   cuaderno --pdf salida.pdf   calcula el cuaderno y lo exporta a PDF sin ventana
    //   --instalar           la ventana del instalador (también si el archivo se llama
    //                        «…instalador…» o «…setup…»); --sin-ventana instala de una vez
    //                        (con --sin-escritorio, --sin-asociar)
    //   --desinstalar [--silencioso]   lo quita (es lo que llama «Aplicaciones instaladas»)
    let all: Vec<String> = std::env::args().skip(1).collect();
    if all.iter().any(|a| a == "--desinstalar") {
        return setup::run_uninstall(all.iter().any(|a| a == "--silencioso"));
    }
    // Por el nombre del archivo, salvo con las órdenes que no abren la ventana del cuaderno.
    let other_task = ["--selftest", "--convertir", "--pdf", "--prueba", "--registrar", "--actualizar", "--icono"];
    if all.iter().any(|a| a == "--instalar") || (setup::named_as_installer() && !all.iter().any(|a| other_task.contains(&a.as_str()))) {
        return setup::run_installer(setup::SetupOptions::parse(&all), window_icon());
    }
    let mut opts = app::StartOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--convertir" => {
                let (Some(src), Some(dst)) = (args.next(), args.next()) else {
                    eprintln!("uso: integra --convertir entrada salida");
                    return ExitCode::FAILURE;
                };
                return match convert(&src, &dst) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("{e}");
                        ExitCode::FAILURE
                    }
                };
            }
            // Sin ventana: busca la versión nueva y, si la hay, la baja, la comprueba y la pone.
            "--actualizar" => {
                return match update::update_now() {
                    Ok(text) => {
                        println!("{text}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "--registrar" => {
                return match app::App::register_file_type() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("{e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "--icono" => {
                let Some(dst) = args.next() else {
                    eprintln!("uso: integra --icono hoja.png");
                    return ExitCode::FAILURE;
                };
                return match icon_sheet(&dst) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("{e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "--shot" => opts.shot = args.next().map(PathBuf::from),
            "--selftest" => opts.selftest = args.next(),
            "--oculto" => opts.hidden = true,
            "--dark" => opts.dark = true,
            "--prueba" => opts.test_notebook = args.next(),
            "--ir" => opts.goto = args.next().and_then(|n| n.parse().ok()),
            "--pdf" => {
                opts.pdf = args.next().map(PathBuf::from);
                opts.hidden = true;
            }
            "--tam" => {
                let v: Vec<f32> = args.next().map(|s| s.split(['x', 'X']).filter_map(|n| n.trim().parse().ok()).collect()).unwrap_or_default();
                if let [w, h] = v[..] {
                    if w >= 200.0 && h >= 200.0 {
                        opts.size = Some((w, h));
                    }
                }
            }
            "--escala" => opts.scale = args.next().and_then(|s| s.replace(',', ".").parse().ok()).filter(|s: &f32| (0.5..=4.0).contains(s)),
            "--abrir" => {
                if let Some(l) = args.next() {
                    opts.open.extend(l.split(',').map(|s| s.trim().to_string()));
                }
            }
            // Una opción que no se conoce no es un archivo: se avisa y se sigue (antes se
            // intentaba abrir «--loquesea» como cuaderno).
            other if other.starts_with("--") => eprintln!("opción desconocida: {other}"),
            other => opts.file = Some(PathBuf::from(other)),
        }
    }
    let hidden = opts.hidden;
    // La ventana se abre como se cerró: maximizada o con su tamaño y su sitio. No en las
    // autopruebas, las capturas, el PDF ni con un tamaño fijado para revisar la interfaz.
    let remember = !hidden && opts.selftest.is_none() && opts.shot.is_none() && opts.size.is_none() && opts.scale.is_none() && opts.pdf.is_none();
    let state = if remember { app::WindowState::load().unwrap_or_default() } else { app::WindowState::default() };
    opts.window = remember.then_some(state);
    let mut viewport = egui::ViewportBuilder::default().with_title("Integra").with_icon(window_icon()).with_min_inner_size([MIN_W, MIN_H]).with_drag_and_drop(true);
    if let (true, Some(size), Some(pos)) = (state.maximized && !hidden, state.max_size, state.max_pos) {
        // Tocaba maximizada: no se pide al crearla (Windows enseña la ventana para
        // maximizarla y se vuelve a esconder hasta el primer fotograma: se veía parpadear al
        // abrir). Se crea ya con el tamaño y el sitio que tiene maximizada, y se maximiza en
        // cuanto está a la vista (`App::update`): no se nota el cambio. El tamaño de sin
        // maximizar se le pone al desmaximizarla (`App::track_window`).
        viewport = viewport.with_inner_size(size).with_position(pos);
    } else {
        // (Si tocaba maximizada y no se sabe cuánto mide así, se abre con su tamaño normal y
        // se maximiza enseguida; a partir de ahí queda apuntado.)
        viewport = viewport.with_inner_size([state.size[0].max(MIN_W), state.size[1].max(MIN_H)]);
        if let Some(p) = state.safe_pos() {
            viewport = viewport.with_position(p);
        }
    }
    if hidden {
        viewport = viewport.with_position([-30000.0, -30000.0]).with_active(false).with_taskbar(false);
    }
    let native = eframe::NativeOptions { viewport, wgpu_options: wgpu_options(), ..Default::default() };
    match eframe::run_native("Integra", native, Box::new(move |cc| Ok(Box::new(app::App::new(cc, opts))))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Hoja con los iconos en todos sus tamaños, sobre claro y sobre oscuro (para revisarlos).
fn icon_sheet(dst: &str) -> Result<(), String> {
    const W: usize = 760;
    const H: usize = 620;
    let mut px = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let c: [u8; 3] = if y < H / 2 { [0xF4, 0xF5, 0xF7] } else { [0x17, 0x19, 0x1E] };
            px[(y * W + x) * 4..(y * W + x) * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    let mut blit = |img: &[u8], n: usize, x0: usize, y0: usize| {
        for y in 0..n {
            for x in 0..n {
                let s = &img[(y * n + x) * 4..(y * n + x) * 4 + 4];
                let k = ((y0 + y) * W + x0 + x) * 4;
                let a = s[3] as f32 / 255.0;
                for c in 0..3 {
                    px[k + c] = (px[k + c] as f32 * (1.0 - a) + s[c] as f32 * a) as u8;
                }
            }
        }
    };
    for half in 0..2 {
        let top = half * H / 2 + 20;
        blit(&icon::icon_rgba(256), 256, 20, top);
        let mut x = 300;
        for n in [64, 48, 40, 32, 24, 20, 16] {
            blit(&icon::icon_rgba(n), n, x, top);
            x += n + 14;
        }
        let mut x = 300;
        for n in [128, 64, 48, 32, 16] {
            blit(&icon::doc_icon_rgba(n), n, x, top + 110);
            x += n + 14;
        }
    }
    image::save_buffer(dst, &px, W as u32, H as u32, image::ColorType::Rgba8).map_err(|e| format!("no se pudo escribir {dst}: {e}"))
}

/// Convierte un cuaderno de un formato a otro según las extensiones.
fn convert(src: &str, dst: &str) -> Result<(), String> {
    use integra_core::{maxima, notebook::Notebook};
    let bytes = std::fs::read(src).map_err(|e| format!("no se pudo leer {src}: {e}"))?;
    let nb = Notebook::from_file_bytes(src, &bytes)?;
    let from_maxima = [".wxmx", ".wxm", ".mac"].iter().any(|e| src.to_lowercase().ends_with(e));
    let keep = vec![from_maxima; nb.cells.len()];
    let out = if dst.to_lowercase().ends_with(".wxmx") {
        maxima::to_wxmx(&maxima::convert_cells(&nb, &keep))
    } else if dst.to_lowercase().ends_with(".wxm") {
        maxima::to_wxm(&maxima::convert_cells(&nb, &keep)).into_bytes()
    } else {
        nb.to_json().into_bytes()
    };
    std::fs::write(dst, out).map_err(|e| format!("no se pudo escribir {dst}: {e}"))
}
