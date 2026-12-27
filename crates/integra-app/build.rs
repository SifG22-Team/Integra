//! Incrusta en el ejecutable de Windows:
//! - el icono de la aplicación (grupo 1) y el de los cuadernos `.integra` (grupo 2), que
//!   el Explorador muestra en `integra.exe` y en los archivos asociados;
//! - la información de versión (nombre «Integra», descripción, versión), que es lo que
//!   enseñan el Administrador de tareas y las propiedades del archivo.
//!
//! No usa herramientas externas: escribe a mano un archivo de recursos `.res`
//! (formato binario documentado por Microsoft) y se lo pasa al enlazador.

use std::path::PathBuf;

include!("src/icon.rs");

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const SIZES: [usize; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Imagen de icono en formato DIB: cabecera, píxeles BGRA de abajo arriba y máscara.
fn icon_dib(rgba: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes()); // biSize
    out.extend((n as i32).to_le_bytes());
    out.extend((2 * n as i32).to_le_bytes()); // imagen + máscara
    out.extend(1u16.to_le_bytes()); // planos
    out.extend(32u16.to_le_bytes()); // bits por píxel
    out.extend([0u8; 24]); // sin compresión; el resto de campos a cero
    for y in (0..n).rev() {
        for x in 0..n {
            let p = &rgba[(y * n + x) * 4..(y * n + x) * 4 + 4];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    // Máscara AND de 1 bit por píxel, con filas alineadas a 32 bits.
    let row = n.div_ceil(32) * 4;
    for y in (0..n).rev() {
        let mut bits = vec![0u8; row];
        for x in 0..n {
            if rgba[(y * n + x) * 4 + 3] == 0 {
                bits[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend(bits);
    }
    out
}

/// Añade un recurso (tipo y nombre numéricos) al archivo `.res`.
fn push_resource(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes()); // tamaño de la cabecera
    res.extend([0xFF, 0xFF]);
    res.extend(kind.to_le_bytes());
    res.extend([0xFF, 0xFF]);
    res.extend(name.to_le_bytes());
    res.extend(0u32.to_le_bytes()); // versión de los datos
    res.extend(flags.to_le_bytes());
    res.extend(0u16.to_le_bytes()); // idioma neutro
    res.extend([0u8; 8]); // versión y características
    res.extend(data);
    while !res.len().is_multiple_of(4) {
        res.push(0);
    }
}

/// Un grupo de iconos con sus tamaños; `first_id` es el número del primer RT_ICON.
fn push_icon_group(res: &mut Vec<u8>, group_id: u16, first_id: u16, draw: fn(usize) -> Vec<u8>) {
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes()); // tipo: icono
    group.extend((SIZES.len() as u16).to_le_bytes());
    for (i, &n) in SIZES.iter().enumerate() {
        let dib = icon_dib(&draw(n), n);
        let id = first_id + i as u16;
        push_resource(res, RT_ICON, id, 0x1010, &dib);
        let side = if n >= 256 { 0 } else { n as u8 };
        group.extend([side, side, 0, 0]);
        group.extend(1u16.to_le_bytes()); // planos
        group.extend(32u16.to_le_bytes()); // bits por píxel
        group.extend((dib.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    push_resource(res, RT_GROUP_ICON, group_id, 0x1030, &group);
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
}

fn pad4(b: &mut Vec<u8>) {
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
}

/// Bloque de VS_VERSIONINFO: longitud, longitud del valor, tipo, clave, valor e hijos.
fn block(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    b.extend(utf16z(key));
    pad4(&mut b);
    b.extend(value);
    for c in children {
        pad4(&mut b);
        b.extend(c);
    }
    let len = b.len() as u16;
    b[0..2].copy_from_slice(&len.to_le_bytes());
    b[2..4].copy_from_slice(&value_len.to_le_bytes());
    b[4..6].copy_from_slice(&(text as u16).to_le_bytes());
    b
}

fn version_info() -> Vec<u8> {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let (major, minor, patch) = (parts.first().copied().unwrap_or(0), parts.get(1).copied().unwrap_or(0), parts.get(2).copied().unwrap_or(0));
    let ms = (major << 16) | minor;
    let ls = patch << 16;
    let mut fixed = Vec::new();
    for v in [0xFEEF_04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0] {
        fixed.extend(v.to_le_bytes());
    }
    let strings: Vec<Vec<u8>> = [
        ("CompanyName", "SifG22"),
        ("FileDescription", "Integra"),
        ("FileVersion", version.as_str()),
        ("InternalName", "Integra"),
        ("LegalCopyright", "SifG22 · www.sifg.net"),
        ("OriginalFilename", "integra.exe"),
        ("ProductName", "Integra"),
        ("ProductVersion", version.as_str()),
    ]
    .iter()
    .map(|(k, v)| {
        let val = utf16z(v);
        block(k, &val, (val.len() / 2) as u16, true, &[])
    })
    .collect();
    // Español (España), Unicode
    let table = block("0C0A04B0", &[], 0, true, &strings);
    let string_info = block("StringFileInfo", &[], 0, true, &[table]);
    let mut translation = Vec::new();
    translation.extend(0x0C0Au16.to_le_bytes());
    translation.extend(0x04B0u16.to_le_bytes());
    let var = block("Translation", &translation, 4, false, &[]);
    let var_info = block("VarFileInfo", &[], 0, true, &[var]);
    block("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[string_info, var_info])
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !(windows && msvc) {
        return;
    }
    let mut res = Vec::new();
    push_resource(&mut res, 0, 0, 0, &[]); // marca de archivo .res de 32 bits
    push_icon_group(&mut res, 1, 1, icon_rgba);
    push_icon_group(&mut res, 2, 101, doc_icon_rgba);
    push_resource(&mut res, RT_VERSION, 1, 0x0030, &version_info());
    let path = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("integra.res");
    std::fs::write(&path, res).expect("no se pudo escribir el recurso de icono");
    println!("cargo:rustc-link-arg-bins={}", path.display());
    // El modo gráficas calcula en el hilo de la ventana, que en Windows tiene 1 MB de pila: una
    // función que se llama a sí misma lo desbordaba y cerraba el programa. Con 64 MB, como el hilo
    // de cálculo, sale su aviso (solo se reservan direcciones: no ocupa memoria).
    println!("cargo:rustc-link-arg-bins=/STACK:{}", 64 << 20);
}
