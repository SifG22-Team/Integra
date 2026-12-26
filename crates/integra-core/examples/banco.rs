//! Calcula una lista de cuentas con el motor de Integra y dice qué da cada una y cuánto
//! tarda. Sirve para medir (el banco de problemas de `anuncio/banco`) sin abrir la ventana.
//!
//! Uso: `cargo run --release --offline -p integra-core --example banco -- entrada.txt salida.tsv`
//!
//! Entrada: una cuenta por línea, `identificador<TAB>cuenta`. Salida, por línea:
//! `identificador<TAB>milisegundos<TAB>estado<TAB>resultado<TAB>aviso`, con estado `ok` o
//! `error` (y el resultado es entonces el mensaje). Cada cuenta va en una sesión nueva y con
//! 20 segundos como mucho.

use std::time::{Duration, Instant};

use integra_core::eval::Session;
use integra_core::text;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(src), Some(dst)) = (args.next(), args.next()) else {
        eprintln!("uso: banco entrada.txt salida.tsv");
        std::process::exit(2);
    };
    let input = std::fs::read_to_string(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let mut out = String::new();
    for line in input.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let Some((id, cmd)) = line.split_once('\t') else { continue };
        let mut s = Session::new();
        s.time_limit = Some(Duration::from_secs(20));
        let t = Instant::now();
        let r = s.eval_cell(cmd);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let (state, value, note) = match (&r.error, r.outputs.last()) {
            (Some(e), _) => ("error", clean(&e.msg), String::new()),
            (None, Some(o)) => ("ok", clean(&text::linear(&o.value)), clean(o.note.as_deref().unwrap_or(""))),
            (None, None) => ("ok", String::new(), String::new()),
        };
        out.push_str(&format!("{id}\t{ms:.3}\t{state}\t{value}\t{note}\n"));
    }
    std::fs::write(&dst, out).unwrap_or_else(|e| panic!("{dst}: {e}"));
}
