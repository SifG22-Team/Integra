//! Iconos de los botones, dibujados con líneas: se ven iguales en cualquier ordenador (no
//! dependen de que una fuente tenga el símbolo, que es como salían cuadros en vez de
//! iconos) y toman el color del tema. También los botones que los llevan.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};

use crate::theme::Palette;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Plus,
    Play,
    PlayAll,
    Stop,
    Up,
    Down,
    Close,
    Trash,
    Undo,
    Redo,
    Copy,
    Matrix,
    Chart,
    PanelLeft,
    PanelRight,
    Sun,
    Moon,
    Auto,
    Clock,
    Warning,
    Info,
    Reset,
    ZoomIn,
    ZoomOut,
    Help,
    Text,
    Heading,
    Folder,
    Save,
    New,
    Pencil,
    Search,
    Settings,
    Check,
    SaveAs,
    Pdf,
    Tex,
    Link,
    Exit,
    Fold,
    Unfold,
    Fit,
    Home,
    ToNotebook,
    Image,
    Book,
    List,
    Stairs,
    Dots,
    Loop,
    Ring,
    Cube,
    Wand,
    Expand,
    Compress,
    Replace,
    Notebook,
    Sliders,
    Target,
}

impl Icon {
    pub const ALL: [Icon; 59] = [
        Icon::Plus,
        Icon::Play,
        Icon::PlayAll,
        Icon::Stop,
        Icon::Up,
        Icon::Down,
        Icon::Close,
        Icon::Trash,
        Icon::Undo,
        Icon::Redo,
        Icon::Copy,
        Icon::Matrix,
        Icon::Chart,
        Icon::PanelLeft,
        Icon::PanelRight,
        Icon::Sun,
        Icon::Moon,
        Icon::Auto,
        Icon::Clock,
        Icon::Warning,
        Icon::Info,
        Icon::Reset,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::Help,
        Icon::Text,
        Icon::Heading,
        Icon::Folder,
        Icon::Save,
        Icon::New,
        Icon::Pencil,
        Icon::Search,
        Icon::Settings,
        Icon::Check,
        Icon::SaveAs,
        Icon::Pdf,
        Icon::Tex,
        Icon::Link,
        Icon::Exit,
        Icon::Fold,
        Icon::Unfold,
        Icon::Fit,
        Icon::Home,
        Icon::ToNotebook,
        Icon::Image,
        Icon::Book,
        Icon::List,
        Icon::Stairs,
        Icon::Dots,
        Icon::Loop,
        Icon::Ring,
        Icon::Cube,
        Icon::Wand,
        Icon::Expand,
        Icon::Compress,
        Icon::Replace,
        Icon::Notebook,
        Icon::Sliders,
        Icon::Target,
    ];
}

/// Puntos de un arco de circunferencia (ángulos en grados, 0 a la derecha, en el sentido
/// de las agujas del reloj porque la pantalla crece hacia abajo).
fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = (((to - from).abs() / 12.0).ceil() as usize).max(2);
    (0..=n)
        .map(|k| {
            let a = (from + (to - from) * k as f32 / n as f32).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Dibuja el icono dentro de `rect` (un cuadrado) con el color dado. Trazo fino, con los
/// extremos y las esquinas redondeados (un punto del grueso del trazo en cada vértice).
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let u = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - vec2(8.0, 8.0) * u;
    let p = |x: f32, y: f32| o + vec2(x, y) * u;
    let w = (1.3 * u).max(1.15);
    let stroke = Stroke::new(w, color);
    // (con un color translúcido los puntos se verían encima del trazo)
    let round = color.is_opaque();
    let cap = |q: Pos2| {
        if round {
            painter.circle_filled(q, w / 2.0, color);
        }
    };
    // Línea quebrada: puntos redondos en todos los vértices.
    let path = |pts: Vec<Pos2>, closed: bool| {
        for q in &pts {
            cap(*q);
        }
        painter.add(if closed { Shape::closed_line(pts, stroke) } else { Shape::line(pts, stroke) });
    };
    // Curva de muchos puntos: solo se redondean los extremos.
    let curve = |pts: Vec<Pos2>| {
        if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
            cap(*a);
            cap(*b);
        }
        painter.add(Shape::line(pts, stroke));
    };
    let line = |a: (f32, f32), b: (f32, f32)| path(vec![p(a.0, a.1), p(b.0, b.1)], false);
    let poly = |pts: &[(f32, f32)]| path(pts.iter().map(|q| p(q.0, q.1)).collect(), false);
    let closed = |pts: &[(f32, f32)]| path(pts.iter().map(|q| p(q.0, q.1)).collect(), true);
    let dot = |x: f32, y: f32, r: f32| painter.circle_filled(p(x, y), r * u, color);
    let ring = |x: f32, y: f32, r: f32| painter.circle_stroke(p(x, y), r * u, stroke);
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| painter.rect_stroke(Rect::from_min_max(p(x0, y0), p(x1, y1)), r * u, stroke, egui::StrokeKind::Middle);
    // Hoja con la esquina doblada (cuaderno nuevo, exportar).
    let sheet = || {
        closed(&[(4.6, 2.4), (9.0, 2.4), (12.4, 5.8), (12.4, 12.6), (11.4, 13.6), (4.6, 13.6), (3.6, 12.6), (3.6, 3.4)]);
        poly(&[(9.0, 2.4), (9.0, 5.8), (12.4, 5.8)]);
    };
    // Disquete.
    let floppy = || {
        closed(&[(3.8, 2.8), (10.4, 2.8), (13.2, 5.6), (13.2, 12.2), (12.2, 13.2), (3.8, 13.2), (2.8, 12.2), (2.8, 3.8)]);
        poly(&[(5.6, 2.8), (5.6, 5.8), (9.6, 5.8), (9.6, 2.8)]);
    };
    // Lupa.
    let lens = || {
        ring(7.2, 7.2, 4.4);
        line((10.5, 10.5), (13.4, 13.4));
    };
    match icon {
        Icon::Plus => {
            line((8.0, 3.4), (8.0, 12.6));
            line((3.4, 8.0), (12.6, 8.0));
        }
        Icon::Play => {
            closed(&[(5.2, 3.4), (12.6, 8.0), (5.2, 12.6)]);
        }
        Icon::PlayAll => {
            closed(&[(2.6, 4.2), (7.6, 8.0), (2.6, 11.8)]);
            closed(&[(8.6, 4.2), (13.6, 8.0), (8.6, 11.8)]);
        }
        // (relleno: en pequeño, el contorno de un cuadrado redondeado parecía una «o»)
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(p(4.4, 4.4), p(11.6, 11.6)), 1.8 * u, color);
        }
        Icon::Up => {
            line((8.0, 12.6), (8.0, 3.6));
            poly(&[(4.4, 7.2), (8.0, 3.6), (11.6, 7.2)]);
        }
        Icon::Down => {
            line((8.0, 3.4), (8.0, 12.4));
            poly(&[(4.4, 8.8), (8.0, 12.4), (11.6, 8.8)]);
        }
        Icon::Close => {
            line((4.4, 4.4), (11.6, 11.6));
            line((11.6, 4.4), (4.4, 11.6));
        }
        Icon::Trash => {
            line((3.0, 4.8), (13.0, 4.8));
            poly(&[(6.2, 4.6), (6.2, 3.4), (7.0, 2.8), (9.0, 2.8), (9.8, 3.4), (9.8, 4.6)]);
            poly(&[(4.2, 5.0), (4.7, 12.2), (5.7, 13.2), (10.3, 13.2), (11.3, 12.2), (11.8, 5.0)]);
            line((6.9, 7.4), (6.9, 10.6));
            line((9.1, 7.4), (9.1, 10.6));
        }
        Icon::Undo | Icon::Redo => {
            // Flecha curva: la punta arriba a la izquierda (deshacer) o a la derecha (rehacer).
            let m = |x: f32| if icon == Icon::Undo { x } else { 16.0 - x };
            let mut pts = vec![p(m(3.0), 7.2)];
            pts.extend((0..=22).map(|k| {
                let a = (200.0 + 220.0 * k as f32 / 22.0).to_radians();
                p(m(8.4 + 5.0 * a.cos()), 9.0 + 5.0 * a.sin())
            }));
            curve(pts);
            poly(&[(m(3.0), 3.6), (m(3.0), 7.2), (m(6.6), 7.2)]);
        }
        Icon::Copy => {
            rrect(5.8, 5.8, 13.2, 13.2, 1.8);
            poly(&[(10.2, 5.4), (10.2, 4.0), (9.0, 2.8), (4.0, 2.8), (2.8, 4.0), (2.8, 9.0), (4.0, 10.2), (5.4, 10.2)]);
        }
        Icon::Matrix => {
            poly(&[(5.2, 2.8), (3.0, 2.8), (3.0, 13.2), (5.2, 13.2)]);
            poly(&[(10.8, 2.8), (13.0, 2.8), (13.0, 13.2), (10.8, 13.2)]);
            for (x, y) in [(6.4, 6.2), (9.6, 6.2), (6.4, 9.8), (9.6, 9.8)] {
                dot(x, y, 0.9);
            }
        }
        Icon::Chart => {
            poly(&[(2.8, 2.8), (2.8, 12.2), (3.8, 13.2), (13.4, 13.2)]);
            curve(
                (0..=20)
                    .map(|k| {
                        let t = k as f32 / 20.0;
                        p(4.8 + 8.6 * t, 9.8 - 4.8 * t - 1.9 * (t * std::f32::consts::TAU).sin())
                    })
                    .collect(),
            );
        }
        Icon::PanelLeft | Icon::PanelRight => {
            rrect(2.4, 3.2, 13.6, 12.8, 2.0);
            let x = if icon == Icon::PanelLeft { 6.2 } else { 9.8 };
            line((x, 3.4), (x, 12.6));
        }
        Icon::Sun => {
            ring(8.0, 8.0, 2.7);
            for k in 0..8 {
                let a = (k as f32 * 45.0).to_radians();
                let d = vec2(a.cos(), a.sin());
                path(vec![p(8.0, 8.0) + d * 4.8 * u, p(8.0, 8.0) + d * 6.2 * u], false);
            }
        }
        Icon::Moon => {
            // Media luna: el arco de fuera y, de vuelta, el del círculo que la recorta.
            let (c, r) = (p(7.6, 8.4), 5.2 * u);
            let (c2, r2) = (p(10.6, 5.4), 4.6 * u);
            let mut pts: Vec<Pos2> = arc(c, r, 0.0, 360.0).into_iter().filter(|q| (*q - c2).length() >= r2).collect();
            // Empieza donde acaba el recorte para que el contorno quede seguido.
            let first_gap = (1..pts.len()).find(|&k| (pts[k] - pts[k - 1]).length() > 2.5 * u);
            if let Some(k) = first_gap {
                pts.rotate_left(k);
            }
            let (a, b) = (pts[pts.len() - 1], pts[0]);
            let ang = |q: Pos2| (q.y - c2.y).atan2(q.x - c2.x).to_degrees();
            let (mut from, to) = (ang(a), ang(b));
            if from < to {
                from += 360.0;
            }
            pts.extend(arc(c2, r2, from, to));
            painter.add(Shape::closed_line(pts, stroke));
        }
        Icon::Auto => {
            ring(8.0, 8.0, 5.4);
            let mut pts = arc(p(8.0, 8.0), 5.4 * u, -90.0, 90.0);
            pts.push(p(8.0, 13.4));
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Clock => {
            ring(8.0, 8.0, 5.6);
            poly(&[(8.0, 4.8), (8.0, 8.0), (10.2, 9.4)]);
        }
        Icon::Warning => {
            closed(&[(8.0, 2.8), (13.8, 12.8), (2.2, 12.8)]);
            line((8.0, 6.6), (8.0, 9.2));
            dot(8.0, 11.0, 0.8);
        }
        Icon::Info => {
            ring(8.0, 8.0, 5.6);
            dot(8.0, 5.3, 0.8);
            line((8.0, 7.7), (8.0, 11.0));
        }
        Icon::Reset => {
            curve(arc(p(8.0, 8.4), 5.0 * u, -55.0, 235.0));
            poly(&[(11.2, 1.8), (11.2, 4.6), (8.4, 4.6)]);
        }
        Icon::Search => lens(),
        // Engranaje: el contorno con ocho dientes y el agujero del eje.
        Icon::Settings => {
            let mut pts = Vec::new();
            for k in 0..8 {
                let a = k as f32 * 45.0 - 90.0;
                for (da, r) in [(-14.0_f32, 4.7_f32), (-8.5, 6.3), (8.5, 6.3), (14.0, 4.7)] {
                    let t = (a + da).to_radians();
                    pts.push(p(8.0 + r * t.cos(), 8.0 + r * t.sin()));
                }
            }
            painter.add(Shape::closed_line(pts, stroke));
            ring(8.0, 8.0, 1.9);
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            lens();
            line((5.3, 7.2), (9.1, 7.2));
            if icon == Icon::ZoomIn {
                line((7.2, 5.3), (7.2, 9.1));
            }
        }
        Icon::Help => {
            ring(8.0, 8.0, 5.6);
            let mut pts = arc(p(8.0, 6.7), 1.8 * u, 190.0, 400.0);
            pts.push(p(8.0, 9.3));
            curve(pts);
            dot(8.0, 11.1, 0.8);
        }
        // Una T con su pie.
        Icon::Text => {
            line((3.8, 3.6), (12.2, 3.6));
            line((8.0, 3.6), (8.0, 12.4));
            line((6.4, 12.4), (9.6, 12.4));
        }
        Icon::Heading => {
            line((4.2, 3.6), (4.2, 12.4));
            line((11.8, 3.6), (11.8, 12.4));
            line((4.2, 8.0), (11.8, 8.0));
        }
        Icon::Folder => {
            closed(&[(2.4, 4.8), (3.4, 3.8), (6.0, 3.8), (7.4, 5.4), (12.6, 5.4), (13.6, 6.4), (13.6, 11.6), (12.6, 12.6), (3.4, 12.6), (2.4, 11.6)]);
        }
        Icon::Save => {
            floppy();
            poly(&[(5.2, 13.2), (5.2, 9.6), (10.8, 9.6), (10.8, 13.2)]);
        }
        // Hoja con un «+»: cuaderno nuevo.
        Icon::New => {
            sheet();
            line((8.0, 8.0), (8.0, 11.4));
            line((6.3, 9.7), (9.7, 9.7));
        }
        Icon::Pencil => {
            closed(&[(10.8, 2.8), (13.2, 5.2), (5.6, 12.8), (2.8, 13.2), (3.2, 10.4)]);
            line((9.2, 4.4), (11.6, 6.8));
        }
        Icon::Check => {
            poly(&[(3.2, 8.4), (6.6, 11.6), (12.8, 4.8)]);
        }
        Icon::SaveAs => {
            floppy();
            line((8.0, 7.8), (8.0, 11.4));
            line((6.2, 9.6), (9.8, 9.6));
        }
        // Hoja con una flecha hacia abajo: exportar a un archivo.
        Icon::Pdf => {
            sheet();
            line((8.0, 7.2), (8.0, 11.2));
            poly(&[(6.2, 9.4), (8.0, 11.2), (9.8, 9.4)]);
        }
        Icon::Tex => {
            poly(&[(5.4, 4.8), (2.4, 8.0), (5.4, 11.2)]);
            poly(&[(10.6, 4.8), (13.6, 8.0), (10.6, 11.2)]);
            line((9.1, 3.4), (6.9, 12.6));
        }
        // Dos eslabones de cadena.
        Icon::Link => {
            curve(arc(p(5.4, 10.6), 2.8 * u, 5.0, 265.0));
            curve(arc(p(10.6, 5.4), 2.8 * u, 185.0, 445.0));
            line((6.6, 9.4), (9.4, 6.6));
        }
        Icon::Exit => {
            poly(&[(6.4, 2.8), (4.2, 2.8), (3.2, 3.8), (3.2, 12.2), (4.2, 13.2), (6.4, 13.2)]);
            line((6.8, 8.0), (13.2, 8.0));
            poly(&[(10.6, 5.4), (13.2, 8.0), (10.6, 10.6)]);
        }
        Icon::Fold => {
            poly(&[(4.6, 3.0), (8.0, 6.2), (11.4, 3.0)]);
            poly(&[(4.6, 13.0), (8.0, 9.8), (11.4, 13.0)]);
        }
        Icon::Unfold => {
            poly(&[(4.6, 6.0), (8.0, 2.8), (11.4, 6.0)]);
            poly(&[(4.6, 10.0), (8.0, 13.2), (11.4, 10.0)]);
        }
        // Las cuatro esquinas de un encuadre.
        Icon::Fit => {
            poly(&[(2.8, 5.8), (2.8, 3.8), (3.8, 2.8), (5.8, 2.8)]);
            poly(&[(10.2, 2.8), (12.2, 2.8), (13.2, 3.8), (13.2, 5.8)]);
            poly(&[(13.2, 10.2), (13.2, 12.2), (12.2, 13.2), (10.2, 13.2)]);
            poly(&[(5.8, 13.2), (3.8, 13.2), (2.8, 12.2), (2.8, 10.2)]);
            dot(8.0, 8.0, 1.5);
        }
        Icon::Home => {
            poly(&[(2.6, 8.0), (8.0, 3.0), (13.4, 8.0)]);
            poly(&[(4.2, 6.8), (4.2, 13.0), (11.8, 13.0), (11.8, 6.8)]);
            poly(&[(6.8, 13.0), (6.8, 10.0), (9.2, 10.0), (9.2, 13.0)]);
        }
        // Una flecha que entra en un recuadro: llevar algo a otro sitio.
        Icon::ToNotebook => {
            poly(&[(9.4, 2.8), (12.2, 2.8), (13.2, 3.8), (13.2, 12.2), (12.2, 13.2), (9.4, 13.2)]);
            line((2.6, 8.0), (9.6, 8.0));
            poly(&[(7.0, 5.4), (9.6, 8.0), (7.0, 10.6)]);
        }
        Icon::Image => {
            rrect(2.4, 3.2, 13.6, 12.8, 2.0);
            poly(&[(3.2, 11.4), (6.2, 8.0), (8.8, 10.6), (10.4, 9.0), (12.8, 11.4)]);
            dot(10.4, 6.2, 1.0);
        }
        Icon::Book => {
            poly(&[(8.0, 4.4), (5.6, 3.2), (2.4, 3.2), (2.4, 11.8), (5.6, 11.8), (8.0, 13.0)]);
            poly(&[(8.0, 4.4), (10.4, 3.2), (13.6, 3.2), (13.6, 11.8), (10.4, 11.8), (8.0, 13.0)]);
            line((8.0, 4.4), (8.0, 13.0));
        }
        Icon::List => {
            for y in [4.4, 8.0, 11.6] {
                dot(3.2, y, 0.85);
                line((6.0, y), (13.2, y));
            }
        }
        Icon::Stairs => {
            poly(&[(2.6, 13.0), (2.6, 9.8), (6.2, 9.8), (6.2, 6.4), (9.8, 6.4), (9.8, 3.0), (13.4, 3.0)]);
        }
        Icon::Dots => {
            poly(&[(2.8, 2.8), (2.8, 12.2), (3.8, 13.2), (13.4, 13.2)]);
            for (x, y) in [(5.8, 10.2), (8.0, 7.6), (10.4, 8.8), (12.2, 4.8)] {
                dot(x, y, 1.0);
            }
        }
        // Una curva cerrada que se cruza (como las paramétricas).
        Icon::Loop => {
            let pts: Vec<Pos2> = (0..48)
                .map(|k| {
                    let t = k as f32 / 48.0 * std::f32::consts::TAU;
                    p(8.0 + 5.6 * t.sin(), 8.0 + 3.8 * (2.0 * t).sin())
                })
                .collect();
            painter.add(Shape::closed_line(pts, stroke));
        }
        Icon::Ring => {
            ring(8.0, 8.0, 5.0);
            line((8.0, 1.8), (8.0, 14.2));
            line((1.8, 8.0), (14.2, 8.0));
        }
        Icon::Cube => {
            closed(&[(8.0, 2.2), (13.2, 5.0), (13.2, 11.0), (8.0, 13.8), (2.8, 11.0), (2.8, 5.0)]);
            poly(&[(2.8, 5.0), (8.0, 7.8), (13.2, 5.0)]);
            line((8.0, 7.8), (8.0, 13.8));
        }
        // Varita con destellos: simplificar.
        Icon::Wand => {
            line((2.8, 13.2), (9.4, 6.6));
            line((11.8, 2.0), (11.8, 5.2));
            line((10.2, 3.6), (13.4, 3.6));
            line((13.0, 8.2), (13.0, 10.2));
            line((12.0, 9.2), (14.0, 9.2));
            dot(5.8, 3.6, 0.8);
        }
        Icon::Expand | Icon::Compress => {
            line((2.4, 8.0), (6.4, 8.0));
            line((9.6, 8.0), (13.6, 8.0));
            if icon == Icon::Expand {
                poly(&[(4.6, 5.8), (2.4, 8.0), (4.6, 10.2)]);
                poly(&[(11.4, 5.8), (13.6, 8.0), (11.4, 10.2)]);
            } else {
                poly(&[(4.2, 5.8), (6.4, 8.0), (4.2, 10.2)]);
                poly(&[(11.8, 5.8), (9.6, 8.0), (11.8, 10.2)]);
            }
        }
        Icon::Replace => {
            line((3.0, 5.4), (12.4, 5.4));
            poly(&[(10.0, 3.0), (12.4, 5.4), (10.0, 7.8)]);
            line((13.0, 10.6), (3.6, 10.6));
            poly(&[(6.0, 8.2), (3.6, 10.6), (6.0, 13.0)]);
        }
        // Cuaderno con su lomo.
        Icon::Notebook => {
            rrect(3.2, 2.4, 12.8, 13.6, 1.8);
            line((5.8, 2.6), (5.8, 13.4));
            line((8.0, 5.8), (10.6, 5.8));
            line((8.0, 8.2), (10.6, 8.2));
        }
        Icon::Sliders => {
            line((2.4, 5.0), (7.6, 5.0));
            line((11.2, 5.0), (13.6, 5.0));
            ring(9.4, 5.0, 1.8);
            line((2.4, 11.0), (4.8, 11.0));
            line((8.4, 11.0), (13.6, 11.0));
            ring(6.6, 11.0, 1.8);
        }
        Icon::Target => {
            ring(8.0, 8.0, 5.4);
            dot(8.0, 8.0, 1.6);
        }
    }
}

/// Lo que va delante del texto de un botón.
#[derive(Clone, Copy)]
pub enum Lead<'a> {
    None,
    Icon(Icon),
    /// Un signo de matemáticas (∂, ∫, lím…), con la fuente de las fórmulas.
    Glyph(&'a str),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    /// Botón normal de una ventana o un aviso: con su borde fino.
    Normal,
    /// Botón de la barra de herramientas: sin fondo hasta que se pasa el ratón.
    Flat,
    /// El principal (Calcular): con el color de acento.
    Primary,
    /// Sin fondo hasta que se pasa el ratón; `true` si está marcado (panel visible…).
    Quiet(bool),
    /// Una de las opciones de un selector (`segmented`); `true` es la elegida.
    Segment(bool),
}

/// Botón de la barra de herramientas: icono, texto o los dos.
pub fn tool_button(ui: &mut Ui, pal: &Palette, lead: Lead, text: &str, tone: Tone) -> Response {
    tool_button_h(ui, pal, lead, text, tone, 28.0)
}

/// Lo mismo, con otra altura (22 para los botones que van dentro de un renglón).
pub fn tool_button_h(ui: &mut Ui, pal: &Palette, lead: Lead, text: &str, tone: Tone, height: f32) -> Response {
    let small = height < 26.0;
    let icon_w = if small { 12.5 } else { 16.0 };
    let font = FontId::proportional(if small { 12.5 } else { 13.5 });
    let enabled = ui.is_enabled();
    let text_galley = (!text.is_empty()).then(|| ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::PLACEHOLDER));
    let glyph_galley = match lead {
        Lead::Glyph(g) => Some(ui.painter().layout_no_wrap(g.to_string(), FontId::new(16.0, crate::theme::math_family()), Color32::PLACEHOLDER)),
        _ => None,
    };
    let lead_w = match lead {
        Lead::None => 0.0,
        Lead::Icon(_) => icon_w,
        Lead::Glyph(_) => glyph_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0),
    };
    let text_w = text_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let gap = if lead_w > 0.0 && text_w > 0.0 { 6.0 } else { 0.0 };
    let pad = if text_w > 0.0 { 9.0 } else { 6.5 };
    let (rect, resp) = ui.allocate_exact_size(vec2(pad * 2.0 + lead_w + gap + text_w, height), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered() && enabled;
        let down = resp.is_pointer_button_down_on() && enabled;
        let (fill, border, mut fg) = match tone {
            Tone::Primary => {
                let base = pal.accent;
                let fill = if down { base.gamma_multiply(0.85) } else if hovered { lighten(base, if pal.dark { 0.14 } else { 0.10 }) } else { base };
                (fill, Stroke::NONE, pal.on_accent)
            }
            Tone::Normal => {
                let fill = if down { pal.accent.linear_multiply(0.22) } else if hovered { pal.button_hover } else { pal.cell };
                (fill, Stroke::new(1.0_f32, if hovered { pal.accent.linear_multiply(0.6) } else { pal.field_border }), pal.text)
            }
            Tone::Flat => {
                let fill = if down { pal.accent.linear_multiply(0.22) } else if hovered { pal.button_hover } else { Color32::TRANSPARENT };
                (fill, Stroke::NONE, pal.text)
            }
            Tone::Quiet(on) => {
                let fill = if down {
                    pal.accent.linear_multiply(0.30)
                } else if hovered {
                    pal.button_hover
                } else if on {
                    // Lo marcado va en gris, no en color: el color queda para «Calcular».
                    pal.button_hover
                } else {
                    Color32::TRANSPARENT
                };
                (fill, Stroke::NONE, if on { pal.text } else { pal.text_dim })
            }
            Tone::Segment(on) => {
                if on {
                    (pal.cell, Stroke::new(1.0_f32, pal.cell_border), pal.text)
                } else {
                    (if hovered { pal.button_hover } else { Color32::TRANSPARENT }, Stroke::NONE, if hovered { pal.text } else { pal.text_dim })
                }
            }
        };
        if !enabled {
            // egui ya atenúa lo desactivado: con un gris más claro no se vería nada.
            fg = pal.text_dim;
        }
        let fill = if enabled { fill } else { fill.gamma_multiply(0.5) };
        ui.painter().rect(rect, 6.0, fill, border, egui::StrokeKind::Inside);
        let mut x = rect.left() + pad;
        match lead {
            Lead::Icon(icon) => {
                let r = Rect::from_center_size(pos2(x + icon_w / 2.0, rect.center().y), vec2(icon_w, icon_w));
                // En la barra, el icono va en gris y el nombre en negro: se lee primero el nombre.
                let ink = if tone == Tone::Flat && enabled && !text.is_empty() { pal.text_dim } else { fg };
                paint(ui.painter(), r, icon, ink);
            }
            Lead::Glyph(_) => {
                if let Some(g) = glyph_galley {
                    let color = if tone == Tone::Primary || tone == Tone::Flat || !enabled { fg } else { pal.accent };
                    ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color);
                }
            }
            Lead::None => {}
        }
        x += lead_w + gap;
        if let Some(g) = text_galley {
            ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0 - 0.5), g, fg);
        }
    }
    resp
}

/// Botón pequeño solo con icono (barrita de la celda, controles de las gráficas).
pub fn mini_button(ui: &mut Ui, pal: &Palette, icon: Icon, danger: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 22.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::new(egui::WidgetType::Button));
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let down = resp.is_pointer_button_down_on();
        let hot = if danger { pal.error } else { pal.accent };
        let fill = if down {
            hot.linear_multiply(0.30)
        } else if hovered {
            hot.linear_multiply(0.16)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 6.0, fill);
        let fg = if hovered { hot } else { pal.text_dim };
        paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), icon, fg);
    }
    resp
}

/// Icono suelto al lado de un texto (avisos, notas, «en cola»…).
pub fn inline(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

/// Texto pequeño centrado en un recuadro (para rótulos dentro de dibujos).
#[allow(dead_code)]
pub fn label_in(painter: &Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(size), color);
}

// ---------------------------------------------------------------------------
// Menús
// ---------------------------------------------------------------------------

/// Ancho de la columna del icono en los menús y alto de cada opción.
pub const MENU_LEAD: f32 = 28.0;
pub const MENU_ROW: f32 = 26.0;

/// Prepara un menú: opciones más altas (cómodas de pulsar) y un ancho mínimo.
pub fn menu_style(ui: &mut Ui) {
    ui.spacing_mut().interact_size.y = MENU_ROW;
    ui.spacing_mut().item_spacing.y = 1.0;
    ui.set_min_width(200.0);
}

/// Pinta lo que va delante de una opción (icono o signo), centrado en su columna.
fn paint_lead(ui: &Ui, lead: Lead, col: Rect, color: Color32) {
    match lead {
        Lead::None => {}
        Lead::Icon(icon) => paint(ui.painter(), Rect::from_center_size(col.center(), vec2(15.0, 15.0)), icon, color),
        Lead::Glyph(g) => {
            // Los signos largos («lím», «A⁻¹») se encogen hasta caber en la columna.
            let lay = |size: f32| ui.painter().layout_no_wrap(g.to_string(), FontId::new(size, crate::theme::math_family()), color);
            let mut galley = lay(15.0);
            let room = col.width() - 5.0;
            if galley.size().x > room {
                galley = lay((15.0 * room / galley.size().x).max(9.0));
            }
            ui.painter().galley(col.center() - galley.size() / 2.0, galley, color);
        }
    }
}

/// Opción de menú: icono (o signo de matemáticas), texto y, a la derecha y en gris, el atajo.
pub fn menu_item(ui: &mut Ui, pal: &Palette, lead: Lead, text: &str, shortcut: &str) -> Response {
    menu_row(ui, pal, lead, text, shortcut, false)
}

/// Opción de menú que se marca y se desmarca: lleva una marca delante cuando está puesta.
pub fn menu_check(ui: &mut Ui, pal: &Palette, on: bool, text: &str, shortcut: &str) -> Response {
    menu_row(ui, pal, if on { Lead::Icon(Icon::Check) } else { Lead::None }, text, shortcut, on)
}

fn menu_row(ui: &mut Ui, pal: &Palette, lead: Lead, text: &str, shortcut: &str, checked: bool) -> Response {
    let enabled = ui.is_enabled();
    let text_galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(13.0), Color32::PLACEHOLDER);
    let short_galley = (!shortcut.is_empty()).then(|| ui.painter().layout_no_wrap(shortcut.to_string(), FontId::proportional(12.0), Color32::PLACEHOLDER));
    let short_w = short_galley.as_ref().map(|g| g.size().x + 28.0).unwrap_or(0.0);
    let want = vec2(MENU_LEAD + text_galley.size().x + short_w + 12.0, MENU_ROW);
    let (rect, resp) = ui.allocate_at_least(want, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if ui.is_rect_visible(rect) {
        let hot = enabled && (resp.hovered() || resp.has_focus());
        if hot {
            ui.painter().rect_filled(rect, 6.0, pal.button_hover);
        }
        let fg = if enabled { pal.text } else { pal.text_dim };
        let lead_color = if enabled && (hot || checked) { pal.accent } else { pal.text_dim };
        let col = Rect::from_min_size(rect.min, vec2(MENU_LEAD, rect.height()));
        paint_lead(ui, lead, col, lead_color);
        ui.painter().galley(pos2(rect.left() + MENU_LEAD, rect.center().y - text_galley.size().y / 2.0 - 0.5), text_galley, fg);
        if let Some(g) = short_galley {
            ui.painter().galley(pos2(rect.right() - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, pal.label);
        }
    }
    resp
}

/// Texto de un submenú con el hueco del icono delante (el icono se pinta con `submenu_icon`).
pub fn submenu_text(pal: &Palette, text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(text, MENU_LEAD - 2.0, egui::TextFormat { font_id: FontId::proportional(13.0), color: pal.text, ..Default::default() });
    job
}

/// Pinta el icono de un submenú encima de su botón (ver `submenu_text`).
pub fn submenu_icon(ui: &Ui, pal: &Palette, button: &Response, icon: Icon) {
    let col = Rect::from_min_size(button.rect.min, vec2(MENU_LEAD, button.rect.height()));
    paint_lead(ui, Lead::Icon(icon), col, if button.hovered() { pal.accent } else { pal.text_dim });
}

/// Rótulo pequeño dentro de un menú («Convertir en», «Tema»).
pub fn menu_caption(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(text).size(11.5).color(pal.label));
    });
}

// ---------------------------------------------------------------------------
// Paneles
// ---------------------------------------------------------------------------

/// Cabecera de un apartado de un panel: icono (o signo) y nombre.
pub fn header(ui: &mut Ui, pal: &Palette, lead: Lead, text: &str) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let (col, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
        paint_lead(ui, lead, col.expand2(vec2(2.5, 0.0)), pal.accent);
        ui.label(egui::RichText::new(text).strong().size(13.5).color(pal.text));
    })
    .response
}

/// Teclas de un atajo, cada una en su recuadro y con «+» entre ellas (Mayús + Intro).
pub fn keys(ui: &mut Ui, pal: &Palette, keys: &[&str]) {
    let font = FontId::proportional(11.5);
    for (k, key) in keys.iter().enumerate() {
        if k > 0 {
            ui.label(egui::RichText::new("+").size(11.5).color(pal.label));
        }
        let galley = ui.painter().layout_no_wrap(key.to_string(), font.clone(), pal.text);
        let (rect, _) = ui.allocate_exact_size(vec2((galley.size().x + 12.0).max(24.0), 20.0), Sense::hover());
        ui.painter().rect(rect, 5.0, pal.button, Stroke::new(1.0_f32, pal.field_border), egui::StrokeKind::Inside);
        ui.painter().galley(rect.center() - galley.size() / 2.0 - vec2(0.0, 0.5), galley, pal.text);
    }
}

/// Selector de dos o tres opciones juntas (Cuaderno | Gráficas, el tema…): dentro van
/// botones con `Tone::Segment`.
pub fn segmented<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::default()
        .fill(pal.button)
        .corner_radius(9.0)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(add).inner
        })
        .inner
}

fn lighten(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * k) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}
