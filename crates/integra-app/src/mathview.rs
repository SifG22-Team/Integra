//! Dibujo de fórmulas: mide y pinta las cajas (`MBox`) del motor. Las letras salen de la
//! fuente; raíces, paréntesis que se estiran, llaves, integrales y sumatorios se dibujan
//! con trazos, así se ven bien a cualquier tamaño.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, FontId, Galley, Painter, Pos2, Shape, Stroke, TextFormat, Vec2};
use integra_core::layout::{MBox, Style};

use crate::theme;

enum Op {
    Text { pos: Vec2, galley: Arc<Galley> },
    Path { pts: Vec<Vec2>, width: f32 },
}

/// Caja medida. El origen es el principio de la línea base; `asc` sube y `desc` baja.
pub struct Node {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    ops: Vec<Op>,
}

impl Node {
    fn empty() -> Node {
        Node { w: 0.0, asc: 0.0, desc: 0.0, ops: Vec::new() }
    }

    fn put(&mut self, child: Node, dx: f32, dy: f32) {
        for op in child.ops {
            self.ops.push(match op {
                Op::Text { pos, galley } => Op::Text { pos: pos + vec2(dx, dy), galley },
                Op::Path { pts, width } => Op::Path { pts: pts.into_iter().map(|p| p + vec2(dx, dy)).collect(), width },
            });
        }
    }

    pub fn height(&self) -> f32 {
        self.asc + self.desc
    }

    /// Pinta con la línea base empezando en `origin`.
    pub fn paint(&self, painter: &Painter, origin: Pos2, color: Color32) {
        for op in &self.ops {
            match op {
                Op::Text { pos, galley } => {
                    painter.galley(origin + *pos, galley.clone(), color);
                }
                Op::Path { pts, width } => {
                    let pts: Vec<Pos2> = pts.iter().map(|p| origin + *p).collect();
                    painter.add(Shape::line(pts, Stroke::new(*width, color)));
                }
            }
        }
    }
}

/// Altura del eje matemático (donde van las rayas de fracción) sobre la línea base.
fn axis(s: f32) -> f32 {
    0.30 * s
}

pub struct Builder<'a> {
    pub ctx: &'a egui::Context,
    pub color: Color32,
}

impl Builder<'_> {
    fn text(&self, s: &str, style: Style, size: f32) -> Node {
        let italic = style == Style::Var;
        let real_italic = theme::REAL_ITALIC.load(std::sync::atomic::Ordering::Relaxed);
        let family = if italic && real_italic { theme::math_italic_family() } else { theme::math_family() };
        let mut job = egui::text::LayoutJob::default();
        job.append(
            s,
            0.0,
            TextFormat {
                font_id: FontId::new(size, family),
                color: self.color,
                italics: italic && !real_italic,
                ..Default::default()
            },
        );
        let galley = self.ctx.fonts(|f| f.layout_job(job));
        let h = galley.size().y;
        let base = galley.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y).unwrap_or(0.8 * h);
        // Las fuentes reservan sitio para acentos: se recorta un poco para que las
        // fórmulas no queden tan separadas.
        let asc = (base - 0.12 * size).max(0.55 * size);
        let desc = (h - base).min(0.3 * size);
        let extra = if italic { 0.04 * size } else { 0.0 };
        Node { w: galley.size().x + extra, asc, desc, ops: vec![Op::Text { pos: vec2(0.0, -base), galley }] }
    }

    pub fn build(&self, b: &MBox, s: f32) -> Node {
        match b {
            MBox::Text(t, st) => self.text(t, *st, s),
            MBox::Space(em) => Node { w: em * s, asc: 0.0, desc: 0.0, ops: vec![] },
            MBox::Row(items) => {
                let mut n = Node::empty();
                for it in items {
                    let c = self.build(it, s);
                    let x = n.w;
                    n.w += c.w;
                    n.asc = n.asc.max(c.asc);
                    n.desc = n.desc.max(c.desc);
                    n.put(c, x, 0.0);
                }
                n
            }
            MBox::Frac(a, b) => {
                let inner = (s * 0.92).max(9.0);
                let na = self.build(a, inner);
                let nb = self.build(b, inner);
                let pad = 0.12 * s;
                let w = na.w.max(nb.w) + 2.0 * pad;
                let ax = axis(s);
                let gap = 0.14 * s;
                let thick = (0.055 * s).max(1.0);
                let mut n = Node { w, asc: ax + gap + na.desc + na.asc, desc: (gap + nb.asc + nb.desc - ax).max(0.0), ops: vec![] };
                let ya = -(ax + gap + na.desc);
                let yb = -ax + gap + nb.asc;
                let (wa, wb) = (na.w, nb.w);
                n.put(na, (w - wa) / 2.0, ya);
                n.put(nb, (w - wb) / 2.0, yb);
                n.ops.push(Op::Path { pts: vec![vec2(pad * 0.4, -ax), vec2(w - pad * 0.4, -ax)], width: thick });
                n
            }
            MBox::Sup(base, e) => {
                let nb = self.build(base, s);
                let ne = self.build(e, (s * 0.68).max(8.0));
                let rise = (nb.asc - 0.42 * s).max(0.40 * s);
                let mut n = Node { w: nb.w + 0.04 * s + ne.w, asc: nb.asc.max(rise + ne.asc), desc: nb.desc.max(ne.desc - rise), ops: vec![] };
                let bw = nb.w;
                n.put(nb, 0.0, 0.0);
                n.put(ne, bw + 0.04 * s, -rise);
                n
            }
            MBox::Sub(base, sub) => {
                let nb = self.build(base, s);
                let ns = self.build(sub, (s * 0.68).max(8.0));
                let drop = 0.22 * s + (nb.desc - 0.2 * s).max(0.0);
                let mut n = Node { w: nb.w + 0.03 * s + ns.w, asc: nb.asc.max(ns.asc - drop), desc: nb.desc.max(drop + ns.desc), ops: vec![] };
                let bw = nb.w;
                n.put(nb, 0.0, 0.0);
                n.put(ns, bw + 0.03 * s, drop);
                n
            }
            MBox::Sqrt(inner, index) => {
                let ni = self.build(inner, s);
                let gap = 0.12 * s;
                let thick = (0.055 * s).max(1.0);
                let top = -(ni.asc + gap);
                let bottom = ni.desc + 0.02 * s;
                let ws = (0.55 * s).min(0.35 * s + 0.1 * (bottom - top));
                let mid = bottom - 0.42 * (bottom - top).min(1.6 * s);
                let mut lead = 0.0;
                let mut idx_node = None;
                if let Some(k) = index {
                    let nk = self.build(k, (s * 0.55).max(7.0));
                    lead = (nk.w - 0.35 * ws).max(0.0);
                    idx_node = Some(nk);
                }
                let mut n = Node { w: lead + ws + ni.w + 0.18 * s, asc: ni.asc + gap + thick, desc: bottom.max(ni.desc), ops: vec![] };
                n.ops.push(Op::Path {
                    pts: vec![
                        vec2(lead, mid + 0.02 * s),
                        vec2(lead + 0.22 * ws, mid - 0.06 * s),
                        vec2(lead + 0.52 * ws, bottom),
                        vec2(lead + ws, top),
                        vec2(lead + ws + ni.w + 0.12 * s, top),
                    ],
                    width: thick,
                });
                if let Some(nk) = idx_node {
                    let a = nk.desc;
                    n.asc = n.asc.max(-(mid - 0.1 * s - a) + nk.asc);
                    n.put(nk, 0.0, mid - 0.1 * s - a);
                }
                n.put(ni, lead + ws + 0.06 * s, 0.0);
                n
            }
            MBox::Fence(open, inner, close) if matches!(open, '(' | '[' | '|') && !matches!(**inner, MBox::Grid(_)) && {
                let probe = self.build(inner, s);
                probe.asc <= 1.05 * s && probe.desc <= 0.35 * s
            } =>
            {
                // Contenido de una línea: los paréntesis de la fuente (se ven mejor).
                let ni = self.build(inner, s);
                let o = self.text(&open.to_string(), Style::Op, s);
                let c = self.text(&close.to_string(), Style::Op, s);
                let mut n = Node::empty();
                let (wo, wi) = (o.w, ni.w);
                n.asc = o.asc.max(ni.asc).max(c.asc);
                n.desc = o.desc.max(ni.desc).max(c.desc);
                n.put(o, 0.0, 0.0);
                n.put(ni, wo + 0.02 * s, 0.0);
                n.put(c, wo + wi + 0.04 * s, 0.0);
                n.w = wo + wi + 0.04 * s + self.text(&close.to_string(), Style::Op, s).w;
                n
            }
            MBox::Fence(open, inner, close) => {
                let ni = self.build(inner, s);
                let top = -ni.asc - 0.08 * s;
                let bottom = ni.desc + 0.08 * s;
                let h = bottom - top;
                let dw = |c: char| -> f32 {
                    match c {
                        ' ' => 0.0,
                        '|' => 0.28 * s,
                        '{' => (0.42 + 0.04 * (h / s - 1.3).max(0.0)).min(0.7) * s,
                        _ => (0.30 + 0.05 * (h / s - 1.3).max(0.0)).min(0.55) * s,
                    }
                };
                let (wo, wc) = (dw(*open), dw(*close));
                let thick = (0.06 * s).max(1.0);
                let mut n = Node { w: wo + ni.w + wc + 0.06 * s, asc: -top, desc: bottom, ops: vec![] };
                if let Some(p) = delimiter(*open, 0.0, wo, top, bottom, false) {
                    n.ops.push(Op::Path { pts: p, width: thick });
                }
                let x_close = wo + ni.w + 0.06 * s;
                if let Some(p) = delimiter(*close, x_close, wc, top, bottom, true) {
                    n.ops.push(Op::Path { pts: p, width: thick });
                }
                n.put(ni, wo + 0.03 * s, 0.0);
                n
            }
            MBox::Grid(rows) => {
                let cells: Vec<Vec<Node>> = rows.iter().map(|r| r.iter().map(|c| self.build(c, s)).collect()).collect();
                let ncols = cells.iter().map(|r| r.len()).max().unwrap_or(0);
                let mut col_w = vec![0.0f32; ncols];
                for r in &cells {
                    for (j, c) in r.iter().enumerate() {
                        col_w[j] = col_w[j].max(c.w);
                    }
                }
                let row_gap = 0.38 * s;
                let col_gap = 0.9 * s;
                let row_dims: Vec<(f32, f32)> = cells.iter().map(|r| (r.iter().map(|c| c.asc).fold(0.6 * s, f32::max), r.iter().map(|c| c.desc).fold(0.2 * s, f32::max))).collect();
                let total_h: f32 = row_dims.iter().map(|(a, d)| a + d).sum::<f32>() + row_gap * (row_dims.len().saturating_sub(1)) as f32;
                let total_w: f32 = col_w.iter().sum::<f32>() + col_gap * (ncols.saturating_sub(1)) as f32;
                let ax = axis(s);
                let mut n = Node { w: total_w, asc: ax + total_h / 2.0, desc: (total_h / 2.0 - ax).max(0.0), ops: vec![] };
                let mut y = -ax - total_h / 2.0;
                let left_align = ncols == 1;
                for (r, (a, d)) in cells.into_iter().zip(row_dims) {
                    let base = y + a;
                    let mut x = 0.0;
                    for (j, c) in r.into_iter().enumerate() {
                        let off = if left_align { 0.0 } else { (col_w[j] - c.w) / 2.0 };
                        n.put(c, x + off, base);
                        x += col_w[j] + col_gap;
                    }
                    y += a + d + row_gap;
                }
                n
            }
            MBox::BigOp(c, lo, hi) => {
                let small = (s * 0.62).max(8.0);
                let nlo = lo.as_ref().map(|b| self.build(b, small));
                let nhi = hi.as_ref().map(|b| self.build(b, small));
                let ax = axis(s);
                let thick = (0.065 * s).max(1.1);
                match c {
                    '∫' => {
                        let hs = 2.1 * s;
                        let top = -ax - hs / 2.0;
                        let bottom = top + hs;
                        let ws = 0.55 * s;
                        let pts = bezier(vec2(ws, top + 0.09 * hs), vec2(0.35 * ws, top - 0.16 * hs), vec2(0.65 * ws, bottom + 0.16 * hs), vec2(0.0, bottom - 0.09 * hs), 32);
                        let mut n = Node { w: ws + 0.1 * s, asc: -top, desc: bottom, ops: vec![Op::Path { pts, width: thick }] };
                        let mut extra: f32 = 0.0;
                        if let Some(h) = nhi {
                            let x = 0.85 * ws;
                            extra = extra.max(x + h.w - n.w);
                            n.asc = n.asc.max(-top + 0.1 * s + h.desc.max(0.0) + h.asc - h.asc);
                            n.put(h, x, top + 0.25 * s);
                        }
                        if let Some(l) = nlo {
                            let x = 0.15 * ws;
                            extra = extra.max(x + l.w - n.w);
                            n.desc = n.desc.max(bottom + l.desc);
                            n.put(l, x, bottom + 0.05 * s);
                        }
                        n.w += extra.max(0.0) + 0.08 * s;
                        n
                    }
                    _ => {
                        let hs = 1.5 * s;
                        let top = -ax - hs / 2.0;
                        let bottom = top + hs;
                        let wsg = 1.05 * s;
                        let pts = if *c == 'Σ' {
                            vec![vec2(wsg, top + 0.12 * hs), vec2(wsg, top), vec2(0.0, top), vec2(0.48 * wsg, top + hs / 2.0), vec2(0.0, bottom), vec2(wsg, bottom), vec2(wsg, bottom - 0.12 * hs)]
                        } else {
                            vec![vec2(0.0, top), vec2(wsg, top)]
                        };
                        let mut ops = vec![Op::Path { pts, width: thick }];
                        if *c != 'Σ' {
                            ops.push(Op::Path { pts: vec![vec2(0.22 * wsg, top), vec2(0.22 * wsg, bottom)], width: thick });
                            ops.push(Op::Path { pts: vec![vec2(0.78 * wsg, top), vec2(0.78 * wsg, bottom)], width: thick });
                        }
                        let w = wsg.max(nlo.as_ref().map_or(0.0, |l| l.w)).max(nhi.as_ref().map_or(0.0, |h| h.w));
                        let dx = (w - wsg) / 2.0;
                        let mut n = Node { w: w + 0.1 * s, asc: -top, desc: bottom, ops: vec![] };
                        let mut sign = Node { w: wsg, asc: 0.0, desc: 0.0, ops };
                        sign.w = wsg;
                        n.put(sign, dx, 0.0);
                        if let Some(h) = nhi {
                            let y = top - 0.08 * s - h.desc;
                            n.asc = n.asc.max(-y + h.asc);
                            let hw = h.w;
                            n.put(h, (w - hw) / 2.0, y);
                        }
                        if let Some(l) = nlo {
                            let y = bottom + 0.08 * s + l.asc;
                            n.desc = n.desc.max(y + l.desc);
                            let lw = l.w;
                            n.put(l, (w - lw) / 2.0, y);
                        }
                        n
                    }
                }
            }
            MBox::Under(base, under) => {
                let nb = self.build(base, s);
                let nu = self.build(under, (s * 0.62).max(8.0));
                let w = nb.w.max(nu.w);
                let y = nb.desc + 0.04 * s + nu.asc;
                let mut n = Node { w, asc: nb.asc, desc: y + nu.desc, ops: vec![] };
                let (bw, uw) = (nb.w, nu.w);
                n.put(nb, (w - bw) / 2.0, 0.0);
                n.put(nu, (w - uw) / 2.0, y);
                n
            }
        }
    }
}

fn bezier(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, n: usize) -> Vec<Vec2> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
        })
        .collect()
}

/// Trazo de un delimitador en [x, x + w] × [top, bottom].
fn delimiter(c: char, x: f32, w: f32, top: f32, bottom: f32, closing: bool) -> Option<Vec<Vec2>> {
    let h = bottom - top;
    let mid = (top + bottom) / 2.0;
    let fx = |f: f32| if closing { x + w * (1.0 - f) } else { x + w * f };
    let pts = match c {
        ' ' => return None,
        '(' | ')' => (0..=20)
            .map(|i| {
                let t = i as f32 / 20.0;
                let bulge = 1.0 - (2.0 * t - 1.0).powi(2);
                vec2(fx(0.78 - 0.55 * bulge), top + t * h)
            })
            .collect(),
        '[' | ']' => vec![vec2(fx(0.8), top), vec2(fx(0.28), top), vec2(fx(0.28), bottom), vec2(fx(0.8), bottom)],
        '|' => vec![vec2(x + w / 2.0, top), vec2(x + w / 2.0, bottom)],
        '⌊' | '⌋' => vec![vec2(fx(0.3), top), vec2(fx(0.3), bottom), vec2(fx(0.8), bottom)],
        '⌈' | '⌉' => vec![vec2(fx(0.8), top), vec2(fx(0.3), top), vec2(fx(0.3), bottom)],
        '{' | '}' => {
            let mut v = bezier(vec2(fx(0.9), top), vec2(fx(0.45), top), vec2(fx(0.55), top + 0.1 * h), vec2(fx(0.5), mid - 0.12 * h), 10);
            v.extend(bezier(vec2(fx(0.5), mid - 0.12 * h), vec2(fx(0.48), mid - 0.02 * h), vec2(fx(0.3), mid), vec2(fx(0.1), mid), 6));
            v.extend(bezier(vec2(fx(0.1), mid), vec2(fx(0.3), mid), vec2(fx(0.48), mid + 0.02 * h), vec2(fx(0.5), mid + 0.12 * h), 6));
            v.extend(bezier(vec2(fx(0.5), mid + 0.12 * h), vec2(fx(0.55), bottom - 0.1 * h), vec2(fx(0.45), bottom), vec2(fx(0.9), bottom), 10));
            v
        }
        _ => vec![vec2(x + w / 2.0, top), vec2(x + w / 2.0, bottom)],
    };
    Some(pts)
}

/// Parte una fila larga (una suma, una ecuación) en varias líneas por los «+», «−» y «=»
/// de primer nivel.
fn break_lines(b: &MBox) -> Vec<Vec<MBox>> {
    let MBox::Row(items) = b else { return vec![vec![b.clone()]] };
    // Aplana un nivel: [lhs, ' ', '=', ' ', Row(suma)] → todo seguido.
    let mut flat: Vec<MBox> = Vec::new();
    for it in items {
        match it {
            MBox::Row(inner) if inner.len() > 2 => flat.extend(inner.iter().cloned()),
            other => flat.push(other.clone()),
        }
    }
    let mut lines: Vec<Vec<MBox>> = vec![Vec::new()];
    for (i, it) in flat.iter().enumerate() {
        let is_break = matches!(it, MBox::Text(t, Style::Op) if t == "+" || t == "−" || t == "=") && i > 0 && matches!(flat[i - 1], MBox::Space(_));
        if is_break && lines.last().is_some_and(|l| l.len() > 1) {
            // El espacio de antes pasa a la línea nueva.
            if let Some(last) = lines.last_mut() {
                last.pop();
            }
            lines.push(Vec::new());
        }
        if let Some(l) = lines.last_mut() {
            l.push(it.clone());
        }
    }
    lines
}

/// Construye una fórmula que cabe en `max_w`: si es más ancha, la parte en líneas.
pub fn build_wrapped(ctx: &egui::Context, b: &MBox, size: f32, color: Color32, max_w: f32) -> Node {
    let builder = Builder { ctx, color };
    let whole = builder.build(b, size);
    if whole.w <= max_w {
        return whole;
    }
    let pieces = break_lines(b);
    if pieces.len() < 2 {
        return whole;
    }
    // Junta piezas mientras quepan.
    let indent = 1.2 * size;
    let mut lines: Vec<Node> = Vec::new();
    let mut cur: Vec<MBox> = Vec::new();
    for p in pieces {
        let mut trial = cur.clone();
        trial.extend(p.iter().cloned());
        let w = builder.build(&MBox::Row(trial.clone()), size).w + if lines.is_empty() { 0.0 } else { indent };
        if w > max_w && !cur.is_empty() {
            lines.push(builder.build(&MBox::Row(std::mem::take(&mut cur)), size));
            cur = p;
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(builder.build(&MBox::Row(cur), size));
    }
    let mut n = Node::empty();
    let mut y = 0.0;
    let line_gap = 0.35 * size;
    for (i, l) in lines.into_iter().enumerate() {
        let x = if i == 0 { 0.0 } else { indent };
        if i == 0 {
            n.asc = l.asc;
        } else {
            y += l.asc;
        }
        n.w = n.w.max(x + l.w);
        let d = l.desc;
        n.put(l, x, y);
        y += d + line_gap;
    }
    n.desc = y - line_gap;
    n
}

/// Reserva sitio y pinta una fórmula; devuelve la respuesta del área.
pub fn show(ui: &mut egui::Ui, b: &MBox, size: f32, color: Color32, max_w: f32) -> egui::Response {
    let node = build_wrapped(ui.ctx(), b, size, color, max_w);
    show_node(ui, &node, size, color)
}

/// Reserva sitio y pinta una fórmula ya construida.
pub fn show_node(ui: &mut egui::Ui, node: &Node, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(node.w.max(1.0), node.height().max(size)), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let origin = pos2(rect.left(), rect.top() + node.asc);
        node.paint(ui.painter(), origin, color);
    }
    resp
}
