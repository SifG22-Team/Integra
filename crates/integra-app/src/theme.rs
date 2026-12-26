//! Colores y estilo de la interfaz (claro y oscuro) y las fuentes.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke};

/// Qué tema quiere el usuario: claro, oscuro o el que tenga Windows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];

    pub fn name(self) -> &'static str {
        match self {
            ThemeMode::Light => "Claro",
            ThemeMode::Dark => "Oscuro",
            ThemeMode::System => "Como Windows",
        }
    }

    /// ¿Toca oscuro? `system_dark` es lo que dice Windows (si se sabe).
    pub fn is_dark(self, system_dark: Option<bool>) -> bool {
        match self {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => system_dark.unwrap_or(false),
        }
    }
}

#[derive(Clone)]
pub struct Palette {
    pub dark: bool,
    /// Fondo del cuaderno
    pub page: Color32,
    /// Fondo de las barras y los paneles
    pub panel: Color32,
    /// Fondo de una celda de cálculo
    pub cell: Color32,
    pub cell_border: Color32,
    /// Borde de los campos de texto, las casillas y los botones de las ventanas
    pub field_border: Color32,
    pub cell_active: Color32,
    /// Fondo de la celda en la que se está (un velo del color de acento)
    pub active_bg: Color32,
    /// Fondo de los botones (normal y con el ratón encima)
    pub button: Color32,
    pub button_hover: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub math: Color32,
    pub label: Color32,
    pub accent: Color32,
    /// Texto sobre el color de acento (botón principal)
    pub on_accent: Color32,
    pub error: Color32,
    pub error_bg: Color32,
    pub note: Color32,
    pub note_bg: Color32,
    pub preview: Color32,
    pub plot_bg: Color32,
    pub plot_grid: Color32,
    pub plot_axis: Color32,
    /// Resaltado de sintaxis
    pub syn_number: Color32,
    pub syn_function: Color32,
    pub syn_string: Color32,
    pub syn_comment: Color32,
    pub syn_keyword: Color32,
    pub syn_op: Color32,
    /// Colores de las curvas
    pub curves: [Color32; 8],
}

impl Palette {
    pub fn of(dark: bool) -> Palette {
        if dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    pub fn light() -> Palette {
        Palette {
            dark: false,
            page: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            panel: Color32::from_rgb(0xF8, 0xF9, 0xFB),
            cell: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            cell_border: Color32::from_rgb(0xE5, 0xE8, 0xEE),
            field_border: Color32::from_rgb(0xD2, 0xD7, 0xE0),
            cell_active: Color32::from_rgb(0x3F, 0x5F, 0xE0),
            active_bg: Color32::from_rgb(0xF4, 0xF6, 0xFD),
            button: Color32::from_rgb(0xEF, 0xF1, 0xF5),
            button_hover: Color32::from_rgb(0xE3, 0xE7, 0xEF),
            text: Color32::from_rgb(0x1B, 0x1E, 0x25),
            text_dim: Color32::from_rgb(0x5C, 0x64, 0x71),
            math: Color32::from_rgb(0x10, 0x18, 0x28),
            label: Color32::from_rgb(0x8B, 0x93, 0xA1),
            accent: Color32::from_rgb(0x3F, 0x5F, 0xE0),
            on_accent: Color32::WHITE,
            error: Color32::from_rgb(0xC0, 0x2B, 0x2B),
            error_bg: Color32::from_rgb(0xFD, 0xEC, 0xEC),
            note: Color32::from_rgb(0x8A, 0x5A, 0x00),
            note_bg: Color32::from_rgb(0xFF, 0xF4, 0xD6),
            preview: Color32::from_rgb(0x7A, 0x84, 0x96),
            plot_bg: Color32::WHITE,
            plot_grid: Color32::from_rgb(0xEE, 0xF0, 0xF4),
            plot_axis: Color32::from_rgb(0x5A, 0x62, 0x70),
            syn_number: Color32::from_rgb(0x0B, 0x7A, 0x75),
            syn_function: Color32::from_rgb(0x6B, 0x3F, 0xC1),
            syn_string: Color32::from_rgb(0xB5, 0x4A, 0x0B),
            syn_comment: Color32::from_rgb(0x8C, 0x95, 0xA3),
            syn_keyword: Color32::from_rgb(0xC0, 0x2B, 0x6B),
            syn_op: Color32::from_rgb(0x55, 0x5D, 0x6B),
            curves: [
                Color32::from_rgb(0x2F, 0x6F, 0xE0),
                Color32::from_rgb(0xE0, 0x45, 0x3A),
                Color32::from_rgb(0x2E, 0x9E, 0x5B),
                Color32::from_rgb(0xE8, 0x8C, 0x1A),
                Color32::from_rgb(0x8E, 0x4F, 0xD8),
                Color32::from_rgb(0x1B, 0xA3, 0xB8),
                Color32::from_rgb(0xC8, 0x3E, 0x9A),
                Color32::from_rgb(0x6B, 0x72, 0x80),
            ],
        }
    }

    pub fn dark() -> Palette {
        Palette {
            dark: true,
            page: Color32::from_rgb(0x15, 0x17, 0x1B),
            panel: Color32::from_rgb(0x1A, 0x1C, 0x21),
            cell: Color32::from_rgb(0x1F, 0x22, 0x28),
            cell_border: Color32::from_rgb(0x2C, 0x30, 0x38),
            field_border: Color32::from_rgb(0x45, 0x4B, 0x58),
            cell_active: Color32::from_rgb(0x8A, 0xA4, 0xFF),
            active_bg: Color32::from_rgb(0x1E, 0x21, 0x2A),
            button: Color32::from_rgb(0x27, 0x2A, 0x32),
            button_hover: Color32::from_rgb(0x33, 0x38, 0x43),
            text: Color32::from_rgb(0xE4, 0xE7, 0xEC),
            text_dim: Color32::from_rgb(0x9E, 0xA6, 0xB3),
            math: Color32::from_rgb(0xF2, 0xF4, 0xF8),
            label: Color32::from_rgb(0x7B, 0x84, 0x94),
            accent: Color32::from_rgb(0x8A, 0xA4, 0xFF),
            on_accent: Color32::from_rgb(0x0E, 0x14, 0x24),
            error: Color32::from_rgb(0xFF, 0x86, 0x86),
            error_bg: Color32::from_rgb(0x3A, 0x22, 0x24),
            note: Color32::from_rgb(0xE8, 0xB8, 0x5C),
            note_bg: Color32::from_rgb(0x3A, 0x30, 0x1C),
            preview: Color32::from_rgb(0x8C, 0x96, 0xA8),
            plot_bg: Color32::from_rgb(0x1A, 0x1C, 0x21),
            plot_grid: Color32::from_rgb(0x2C, 0x31, 0x3A),
            plot_axis: Color32::from_rgb(0xA0, 0xA8, 0xB6),
            syn_number: Color32::from_rgb(0x5F, 0xD1, 0xC4),
            syn_function: Color32::from_rgb(0xB8, 0x9C, 0xFF),
            syn_string: Color32::from_rgb(0xF0, 0xA6, 0x6E),
            syn_comment: Color32::from_rgb(0x7B, 0x84, 0x94),
            syn_keyword: Color32::from_rgb(0xFF, 0x7E, 0xB6),
            syn_op: Color32::from_rgb(0xAA, 0xB2, 0xC0),
            curves: [
                Color32::from_rgb(0x6A, 0xA5, 0xFF),
                Color32::from_rgb(0xFF, 0x76, 0x6B),
                Color32::from_rgb(0x5E, 0xD0, 0x8A),
                Color32::from_rgb(0xFF, 0xB3, 0x4D),
                Color32::from_rgb(0xC0, 0x8C, 0xFF),
                Color32::from_rgb(0x4F, 0xD4, 0xE8),
                Color32::from_rgb(0xFF, 0x7E, 0xC8),
                Color32::from_rgb(0xB0, 0xB6, 0xC2),
            ],
        }
    }

    /// Estilo de egui a juego: nada se queda con los colores de serie, para que en
    /// oscuro no salga nada claro (menús, ventanas, campos, barras de desplazamiento…).
    pub fn apply(&self, ctx: &egui::Context) {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.panel;
        v.window_fill = self.cell;
        v.window_stroke = Stroke::new(1.0_f32, self.cell_border);
        // Fondo de los campos de texto: blanco (u oscuro) con su borde, para que se vea dónde
        // se escribe (con el gris de antes, sin borde, casi no se distinguían de la ventana).
        v.extreme_bg_color = if self.dark { Color32::from_rgb(0x16, 0x18, 0x1D) } else { Color32::WHITE };
        v.faint_bg_color = self.button;
        v.code_bg_color = self.button;
        v.selection.bg_fill = self.accent.linear_multiply(if self.dark { 0.40 } else { 0.28 });
        v.selection.stroke = Stroke::new(1.0_f32, self.accent);
        v.hyperlink_color = self.accent;
        v.warn_fg_color = self.note;
        v.error_fg_color = self.error;
        v.window_corner_radius = 10.0.into();
        v.menu_corner_radius = 8.0.into();
        let shade = Color32::from_black_alpha;
        v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: shade(if self.dark { 110 } else { 28 }) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: shade(if self.dark { 100 } else { 22 }) };
        v.slider_trailing_fill = true;
        // (5 y no más: con 7 las casillas de marcar salían redondas, como las opciones)
        let radius: egui::CornerRadius = 6.0.into();
        let w = &mut v.widgets;
        w.noninteractive.corner_radius = radius;
        w.noninteractive.bg_fill = self.panel;
        w.noninteractive.weak_bg_fill = self.panel;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.cell_border);
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        w.inactive.corner_radius = radius;
        w.inactive.bg_fill = self.button;
        w.inactive.weak_bg_fill = self.button;
        // Borde fino en botones, campos, casillas y opciones: sin él, una casilla sin marcar
        // o un campo vacío eran una mancha gris casi invisible.
        w.inactive.bg_stroke = Stroke::new(1.0_f32, self.field_border);
        w.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        w.hovered.corner_radius = radius;
        w.hovered.bg_fill = self.button_hover;
        w.hovered.weak_bg_fill = self.button_hover;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent.linear_multiply(0.55));
        w.hovered.fg_stroke = Stroke::new(1.5_f32, self.text);
        w.hovered.expansion = 0.0;
        w.active.corner_radius = radius;
        w.active.bg_fill = self.accent.linear_multiply(0.30);
        w.active.weak_bg_fill = self.accent.linear_multiply(0.30);
        w.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        w.active.fg_stroke = Stroke::new(1.5_f32, self.text);
        w.active.expansion = 0.0;
        w.open.corner_radius = radius;
        // (también es el fondo de la barra de título de las ventanas: discreto)
        w.open.bg_fill = self.button;
        w.open.weak_bg_fill = self.button;
        w.open.bg_stroke = Stroke::new(1.0_f32, self.cell_border);
        w.open.fg_stroke = Stroke::new(1.0_f32, self.text);
        // Se fija el tema (si no, egui sigue el del sistema y deshace esto).
        let theme = if self.dark { egui::Theme::Dark } else { egui::Theme::Light };
        ctx.set_theme(theme);
        ctx.set_visuals_of(theme, v);
        ctx.style_mut_of(theme, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(9.0, 4.0);
            style.spacing.menu_margin = egui::Margin::same(6);
            style.spacing.window_margin = egui::Margin::same(14);
            style.spacing.icon_width = 16.0;
            style.spacing.icon_width_inner = 9.0;
            style.spacing.icon_spacing = 6.0;
            // Barras de desplazamiento grises y discretas que se ensanchan al acercar el ratón,
            // con su sitio reservado (no tapan nada). Las sólidas de egui se pintan con el color
            // del texto sin transparencia: salían blancas en oscuro y negras en claro.
            style.spacing.scroll = egui::style::ScrollStyle {
                floating: true,
                bar_width: 9.0,
                floating_width: 5.0,
                floating_allocated_width: 9.0,
                foreground_color: true,
                dormant_handle_opacity: 0.25,
                active_handle_opacity: 0.4,
                interact_handle_opacity: 0.6,
                ..egui::style::ScrollStyle::solid()
            };
            style.interaction.tooltip_delay = 0.35;
        });
    }
}

/// Familia de la fuente de las fórmulas (Cambria si está; si no, la de serie).
pub fn math_family() -> FontFamily {
    FontFamily::Name("math".into())
}

pub fn math_italic_family() -> FontFamily {
    FontFamily::Name("math-italic".into())
}

/// Letra del texto con formato: normal, negrita, cursiva o las dos (el PDF las reconoce por
/// el nombre y usa Helvetica con su variante).
pub fn text_family(bold: bool, italic: bool) -> FontFamily {
    match (bold, italic) {
        (false, false) => FontFamily::Proportional,
        (true, false) => FontFamily::Name("texto-negrita".into()),
        (false, true) => FontFamily::Name("texto-cursiva".into()),
        (true, true) => FontFamily::Name("texto-negrita-cursiva".into()),
    }
}

/// ¿Hay una fuente cursiva de verdad? Si no, se inclina la normal.
pub static REAL_ITALIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn load(path: &str, index: u32) -> Option<FontData> {
    let bytes = std::fs::read(path).ok()?;
    let mut f = FontData::from_owned(bytes);
    f.index = index;
    Some(f)
}

/// Fuentes: Segoe UI para la interfaz, Consolas para escribir y Cambria para las
/// fórmulas (todas vienen con Windows); si falta alguna, las de egui.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let fonts = "C:\\Windows\\Fonts\\";
    let mut add = |name: &str, data: Option<FontData>| -> bool {
        match data {
            Some(d) => {
                defs.font_data.insert(name.to_string(), Arc::new(d));
                true
            }
            None => false,
        }
    };
    let ui = add("segoe", load(&format!("{fonts}segoeui.ttf"), 0));
    let sym = add("segoe-sym", load(&format!("{fonts}seguisym.ttf"), 0));
    let mono = add("consolas", load(&format!("{fonts}consola.ttf"), 0));
    let math = add("cambria", load(&format!("{fonts}cambria.ttc"), 0)) || add("cambria", load(&format!("{fonts}times.ttf"), 0));
    let italic = add("cambria-i", load(&format!("{fonts}cambriai.ttf"), 0)) || add("cambria-i", load(&format!("{fonts}timesi.ttf"), 0));
    REAL_ITALIC.store(italic, std::sync::atomic::Ordering::Relaxed);
    let defaults_prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let defaults_mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut prop = Vec::new();
    if ui {
        prop.push("segoe".to_string());
    }
    prop.extend(defaults_prop.iter().cloned());
    if sym {
        prop.push("segoe-sym".to_string());
    }
    let mut monos = Vec::new();
    if mono {
        monos.push("consolas".to_string());
    }
    monos.extend(defaults_mono.iter().cloned());
    if sym {
        monos.push("segoe-sym".to_string());
    }
    let mut m = Vec::new();
    if math {
        m.push("cambria".to_string());
    }
    m.extend(prop.iter().cloned());
    let mut mi = Vec::new();
    if italic {
        mi.push("cambria-i".to_string());
    }
    mi.extend(m.iter().cloned());
    // Negrita y cursiva del texto con formato (si falta alguna, la letra normal).
    for (bold, italic, file) in [(true, false, "segoeuib.ttf"), (false, true, "segoeuii.ttf"), (true, true, "segoeuiz.ttf")] {
        let name = format!("segoe-{file}");
        let mut v = Vec::new();
        if add(&name, load(&format!("{fonts}{file}"), 0)) {
            v.push(name);
        }
        v.extend(prop.iter().cloned());
        defs.families.insert(text_family(bold, italic), v);
    }
    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(FontFamily::Monospace, monos);
    defs.families.insert(math_family(), m);
    defs.families.insert(math_italic_family(), mi);
    ctx.set_fonts(defs);
}
