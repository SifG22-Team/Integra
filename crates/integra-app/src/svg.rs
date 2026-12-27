//! Exportar gráficas (del cuaderno o del modo gráficas) a SVG vectorial limpio.
//!
//! Convierte las figuras de egui (`ClippedShape`) a SVG 1.1 autocontenido: curvas, ejes,
//! rejillas, rellenos de áreas/regiones/3D (mallas de triángulos), puntos notables y rótulos
//! quedan nítidos a cualquier tamaño.

use std::fmt::Write as _;

use eframe::egui::{self, epaint, Color32, FontFamily, Pos2, Rect, Shape, Vec2};
use integra_core::plot::PlotSpec;

use crate::plotview::{self, PlotView};
use crate::theme::Palette;

fn num(v: f32) -> String {
    if !v.is_finite() || v.abs() < 1e-4 {
        return "0".into();
    }
    let s = format!("{v:.2}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

/// El color sin la opacidad, que va aparte (`Color32` lo guarda ya multiplicado por ella).
fn hex(c: Color32) -> String {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn alpha(c: Color32) -> f32 {
    c.a() as f32 / 255.0
}

fn fill_attr(c: Color32) -> String {
    if c.a() == 0 {
        r#"fill="none""#.into()
    } else if c.a() == 255 {
        format!(r#"fill="{}""#, hex(c))
    } else {
        format!(r#"fill="{}" fill-opacity="{}""#, hex(c), num(alpha(c)))
    }
}

fn stroke_attr(w: f32, c: Color32) -> String {
    if w <= 0.0 || c.a() == 0 {
        return String::new();
    }
    if c.a() == 255 {
        format!(r#" stroke="{}" stroke-width="{}""#, hex(c), num(w))
    } else {
        format!(r#" stroke="{}" stroke-opacity="{}" stroke-width="{}""#, hex(c), num(alpha(c)), num(w))
    }
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn path_color(stroke: &epaint::PathStroke) -> Color32 {
    match &stroke.color {
        epaint::ColorMode::Solid(c) => *c,
        epaint::ColorMode::UV(_) => Color32::TRANSPARENT,
    }
}

/// Convierte una lista de `ClippedShape` de egui en un documento SVG 1.1.
pub fn from_shapes(shapes: &[epaint::ClippedShape], size: Vec2, bg: Color32) -> String {
    let w = size.x.max(1.0);
    let h = size.y.max(1.0);
    let mut defs = String::new();
    let mut body = String::new();
    let mut clip_id = 0usize;

    let _ = writeln!(body, r#"  <rect width="{}" height="{}" {}/>"#, num(w), num(h), fill_attr(bg));

    for s in shapes {
        let clip = s.clip_rect;
        if !clip.is_positive() {
            continue;
        }
        let bb = s.shape.visual_bounding_rect();
        let cut = clip.is_finite() && bb.is_finite() && !clip.contains_rect(bb);
        if cut {
            clip_id += 1;
            let _ = writeln!(
                defs,
                r#"    <clipPath id="c{clip_id}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#,
                num(clip.left()),
                num(clip.top()),
                num(clip.width()),
                num(clip.height())
            );
            let _ = writeln!(body, r#"  <g clip-path="url(#c{clip_id})">"#);
        }
        emit_shape(&mut body, &s.shape);
        if cut {
            body.push_str("  </g>\n");
        }
    }

    let mut svg = String::with_capacity(defs.len() + body.len() + 256);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}">"#,
        num(w),
        num(h),
        num(w),
        num(h)
    );
    if !defs.is_empty() {
        svg.push_str("  <defs>\n");
        svg.push_str(&defs);
        svg.push_str("  </defs>\n");
    }
    svg.push_str(&body);
    svg.push_str("</svg>\n");
    svg
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { ABC[(v >> (18 - 6 * k)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

fn emit_shape(out: &mut String, shape: &Shape) {
    match shape {
        Shape::Noop | Shape::Callback(_) => {}
        Shape::Vec(list) => {
            for s in list {
                emit_shape(out, s);
            }
        }
        Shape::Circle(c) => {
            let _ = writeln!(
                out,
                r#"  <circle cx="{}" cy="{}" r="{}" {}{}/>"#,
                num(c.center.x),
                num(c.center.y),
                num(c.radius),
                fill_attr(c.fill),
                stroke_attr(c.stroke.width, c.stroke.color),
            );
        }
        Shape::Ellipse(e) => {
            let _ = writeln!(
                out,
                r#"  <ellipse cx="{}" cy="{}" rx="{}" ry="{}" {}{}/>"#,
                num(e.center.x),
                num(e.center.y),
                num(e.radius.x),
                num(e.radius.y),
                fill_attr(e.fill),
                stroke_attr(e.stroke.width, e.stroke.color),
            );
        }
        Shape::LineSegment { points, stroke } => {
            let st = stroke_attr(stroke.width, stroke.color);
            if !st.is_empty() {
                let _ = writeln!(
                    out,
                    r#"  <line x1="{}" y1="{}" x2="{}" y2="{}" stroke-linecap="round"{st}/>"#,
                    num(points[0].x),
                    num(points[0].y),
                    num(points[1].x),
                    num(points[1].y),
                );
            }
        }
        Shape::Path(p) => {
            if p.points.len() < 2 {
                return;
            }
            let mut d = String::new();
            for (i, q) in p.points.iter().enumerate() {
                let cmd = if i == 0 { 'M' } else { 'L' };
                let _ = write!(d, "{cmd}{} {} ", num(q.x), num(q.y));
            }
            if p.closed {
                d.push('Z');
            }
            let fill = if p.closed { fill_attr(p.fill) } else { r#"fill="none""#.into() };
            let st = stroke_attr(p.stroke.width, path_color(&p.stroke));
            let _ = writeln!(out, r#"  <path d="{}" {fill}{st} stroke-linejoin="round" stroke-linecap="round"/>"#, d.trim_end());
        }
        Shape::Rect(r) => {
            let w = r.stroke.width;
            let rect = match r.stroke_kind {
                epaint::StrokeKind::Inside => r.rect.shrink(w / 2.0),
                epaint::StrokeKind::Outside => r.rect.expand(w / 2.0),
                epaint::StrokeKind::Middle => r.rect,
            };
            let cr = r.corner_radius;
            let rad = (cr.nw as f32 + cr.ne as f32 + cr.sw as f32 + cr.se as f32) / 4.0;
            let rx = if rad > 0.0 { format!(r#" rx="{}""#, num(rad)) } else { String::new() };
            if r.fill.a() > 0 {
                let _ = writeln!(
                    out,
                    r#"  <rect x="{}" y="{}" width="{}" height="{}"{rx} {}/>"#,
                    num(r.rect.left()),
                    num(r.rect.top()),
                    num(r.rect.width().max(0.0)),
                    num(r.rect.height().max(0.0)),
                    fill_attr(r.fill),
                );
            }
            let st = stroke_attr(w, r.stroke.color);
            if !st.is_empty() {
                let _ = writeln!(
                    out,
                    r#"  <rect x="{}" y="{}" width="{}" height="{}"{rx} fill="none"{st}/>"#,
                    num(rect.left()),
                    num(rect.top()),
                    num(rect.width().max(0.0)),
                    num(rect.height().max(0.0)),
                );
            }
        }
        Shape::Mesh(mesh) => {
            if let Some((w, h, rgba)) = plotview::mesh_image(mesh) {
                let r = mesh.calc_bounds();
                let mut png = std::io::Cursor::new(Vec::new());
                let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba);
                if img.is_some_and(|i| i.write_to(&mut png, image::ImageFormat::Png).is_ok()) {
                    let data = base64(png.get_ref());
                    let _ = writeln!(
                        out,
                        r#"  <image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/png;base64,{data}"/>"#,
                        num(r.left()),
                        num(r.top()),
                        num(r.width()),
                        num(r.height()),
                    );
                }
                return;
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let (Some(v0), Some(v1), Some(v2)) = (mesh.vertices.get(tri[0] as usize), mesh.vertices.get(tri[1] as usize), mesh.vertices.get(tri[2] as usize)) else {
                    continue;
                };
                if v0.color.a() == 0 {
                    continue;
                }
                let _ = writeln!(
                    out,
                    r#"  <polygon points="{},{} {},{} {},{}" shape-rendering="crispEdges" {}/>"#,
                    num(v0.pos.x),
                    num(v0.pos.y),
                    num(v1.pos.x),
                    num(v1.pos.y),
                    num(v2.pos.x),
                    num(v2.pos.y),
                    fill_attr(v0.color),
                );
            }
        }
        Shape::QuadraticBezier(q) => {
            let [a, c, b] = q.points;
            let mut d = format!("M{} {} Q{} {} {} {}", num(a.x), num(a.y), num(c.x), num(c.y), num(b.x), num(b.y));
            if q.closed {
                d.push_str(" Z");
            }
            let fill = if q.closed { fill_attr(q.fill) } else { r#"fill="none""#.into() };
            let st = stroke_attr(q.stroke.width, path_color(&q.stroke));
            let _ = writeln!(out, r#"  <path d="{d}" {fill}{st}/>"#);
        }
        Shape::CubicBezier(c) => {
            let [a, p1, p2, b] = c.points;
            let mut d = format!("M{} {} C{} {} {} {} {} {}", num(a.x), num(a.y), num(p1.x), num(p1.y), num(p2.x), num(p2.y), num(b.x), num(b.y));
            if c.closed {
                d.push_str(" Z");
            }
            let fill = if c.closed { fill_attr(c.fill) } else { r#"fill="none""#.into() };
            let st = stroke_attr(c.stroke.width, path_color(&c.stroke));
            let _ = writeln!(out, r#"  <path d="{d}" {fill}{st}/>"#);
        }
        Shape::Text(t) => emit_text(out, t),
    }
}

fn emit_text(out: &mut String, t: &epaint::TextShape) {
    let galley = &t.galley;
    let sections = &galley.job.sections;
    for row in &galley.rows {
        let glyphs: Vec<&epaint::text::Glyph> = row.glyphs.iter().filter(|g| !g.chr.is_control()).collect();
        let mut start = 0;
        while start < glyphs.len() {
            let section = glyphs[start].section_index;
            let mut end = start + 1;
            while end < glyphs.len() && glyphs[end].section_index == section {
                end += 1;
            }
            let run = &glyphs[start..end];
            start = end;
            let Some(sec) = sections.get(section as usize) else { continue };
            let text: String = run.iter().map(|g| g.chr).collect();
            if text.trim().is_empty() {
                continue;
            }
            let format = &sec.format;
            let family = match &format.font_id.family {
                FontFamily::Monospace => "Consolas, 'Courier New', monospace",
                FontFamily::Name(n) if &**n == "math" || &**n == "math-italic" => "Cambria, 'Times New Roman', serif",
                _ => "'Segoe UI', Arial, sans-serif",
            };
            let italic = matches!(&format.font_id.family, FontFamily::Name(n) if &**n == "math-italic" || &**n == "texto-cursiva" || &**n == "texto-negrita-cursiva") || format.italics;
            let bold = matches!(&format.font_id.family, FontFamily::Name(n) if &**n == "texto-negrita" || &**n == "texto-negrita-cursiva");
            let color = t.override_text_color.unwrap_or(if format.color == Color32::PLACEHOLDER { t.fallback_color } else { format.color });
            let color = if t.opacity_factor < 1.0 { color.gamma_multiply(t.opacity_factor.max(0.0)) } else { color };
            if color.a() == 0 {
                continue;
            }
            let pos: Pos2 = t.pos + run[0].pos.to_vec2();
            let mut style = String::new();
            if italic {
                style.push_str(r#" font-style="italic""#);
            }
            if bold {
                style.push_str(r#" font-weight="bold""#);
            }
            let _ = writeln!(
                out,
                r#"  <text x="{}" y="{}" font-family="{family}" font-size="{}"{style} {}>{}</text>"#,
                num(pos.x),
                num(pos.y),
                num(format.font_id.size),
                fill_attr(color),
                escape_xml(&text),
            );
        }
    }
}

/// Exporta cualquier gráfica del cuaderno (2D o 3D) a SVG con el encuadre actual.
pub fn plot_to_svg(spec: &PlotSpec, view: &PlotView, pal: &Palette, w: f32, h: f32) -> String {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let size = Vec2::new(w.max(200.0), h.max(160.0));
    let rect = Rect::from_min_size(Pos2::ZERO, size);
    let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
    let mut view = view.clone();
    let shapes = ctx
        .run(input, |ctx| {
            let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), rect);
            plotview::paint_any(&painter, rect, spec, &mut view, pal);
        })
        .shapes;
    from_shapes(&shapes, size, pal.plot_bg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Stroke};

    #[test]
    fn figuras_basicas_a_svg() {
        let shapes = vec![
            epaint::ClippedShape {
                clip_rect: Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0)),
                shape: Shape::LineSegment { points: [pos2(0.0, 50.0), pos2(200.0, 50.0)], stroke: Stroke::new(2.0_f32, Color32::RED) },
            },
            epaint::ClippedShape {
                clip_rect: Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0)),
                shape: Shape::circle_filled(pos2(100.0, 50.0), 4.5, Color32::BLUE),
            },
        ];
        let svg = from_shapes(&shapes, vec2(200.0, 100.0), Color32::WHITE);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(r#"<line x1="0" y1="50" x2="200" y2="50""#));
        assert!(svg.contains(r#"<circle cx="100" cy="50" r="4.5""#));
        assert!(svg.ends_with("</svg>\n"));
    }

    #[test]
    fn lo_transparente_no_se_oscurece() {
        // Color32 guarda el color multiplicado por la opacidad: el SVG lo lleva sin multiplicar.
        let c = Color32::from_rgba_unmultiplied(0xdf, 0xea, 0xf5, 51);
        let s = fill_attr(c);
        let v = |k: usize| i32::from_str_radix(&s[7 + 2 * k..9 + 2 * k], 16).unwrap();
        assert!((v(0) - 0xdf).abs() < 5 && (v(1) - 0xea).abs() < 5 && (v(2) - 0xf5).abs() < 5, "{s}");
        assert!(s.contains(r#"fill-opacity="0.2""#), "{s}");
    }

    #[test]
    fn grafica_del_cuaderno_a_svg() {
        let mut s = integra_core::eval::Session::new();
        let r = s.eval_cell("plot2d(sin(x), [x, -3, 3])");
        let integra_core::expr::Expr::Plot(spec) = &r.outputs[0].value else { panic!() };
        let view = PlotView::new(spec);
        let pal = Palette::of(false);
        let svg = plot_to_svg(spec, &view, &pal, 640.0, 400.0);
        assert!(svg.contains("<svg ") && svg.contains("<path ") && svg.contains("<text "));
        assert!(svg.ends_with("</svg>\n"));
    }
}
