//! El Rust de gesshtor que usa la web: las palabras de un PDF, las filas (`lineas.rs`) y el esquema con su filtro
//! (`esquema.rs`). Todo entra y sale en bytes: `reservar`, escribir, llamar, leer `(puntero << 32) | largo` y
//! `soltar`. La entrada la suelta la propia función.
#[path = "../../../src/lector/esquema.rs"]
#[allow(dead_code, clippy::all)]
mod esquema;
#[path = "../../../src/ocr/lineas.rs"]
#[allow(dead_code, clippy::all)]
mod lineas;

use serde_json::Value;

#[unsafe(no_mangle)]
pub extern "C" fn reservar(n: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; n].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `p` y `n`, los de `reservar` o los de un resultado.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn soltar(p: *mut u8, n: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)) });
}

unsafe fn entrada(p: *mut u8, n: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)) }
}

fn salida(s: String) -> u64 {
    let b = s.into_bytes().into_boxed_slice();
    let n = b.len() as u64;
    ((Box::into_raw(b) as *mut u8 as usize as u64) << 32) | n
}

/// Como el final de `ocr::texto`.
fn en_filas(items: &[lineas::Item]) -> String {
    let t = lineas::limpia(&lineas::texto(items, 2.5));
    t.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// El texto de un PDF por filas; vacío si no lleva texto dentro o no se puede abrir. Igual que `ocr::palabras_pdf`.
/// # Safety
/// `p` y `n`, los de `reservar`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pdf(p: *mut u8, n: usize) -> u64 {
    use pdfplumber::{Pdf, WordOptions};
    let bytes = unsafe { entrada(p, n) };
    let leer = || {
        let pdf = Pdf::open_bytes(&bytes, None).ok()?;
        let op = WordOptions { x_tolerance: 1.5, y_tolerance: 2.0, ..WordOptions::default() };
        let mut items = Vec::new();
        for (i, p) in pdf.pages_iter().enumerate().take(3) {
            let p = p.ok()?;
            let dy = i as f64 * (p.height() + 50.0);
            for w in p.extract_words(&op) {
                let (x0, x1) = (w.bbox.x0 as f32, w.bbox.x1 as f32);
                let (y0, y1) = ((w.bbox.top + dy) as f32, (w.bbox.bottom + dy) as f32);
                items.push(lineas::Item { q: [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], t: w.text });
            }
        }
        Some(en_filas(&items))
    };
    salida(leer().unwrap_or_default())
}

/// Las cajas del OCR, `[[[[x, y] × 4], "texto"], …]`, en texto por filas.
/// # Safety
/// `p` y `n`, los de `reservar`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn filas(p: *mut u8, n: usize) -> u64 {
    let v: Vec<([(f32, f32); 4], String)> = serde_json::from_slice(&unsafe { entrada(p, n) }).unwrap_or_default();
    let items: Vec<_> = v.into_iter().map(|(q, t)| lineas::Item { q, t }).collect();
    salida(en_filas(&items))
}

/// `["lo que contesta el modelo", "el texto que leyó"]` → `{campos, aceptado, motivo}`.
/// # Safety
/// `p` y `n`, los de `reservar`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn procesa(p: *mut u8, n: usize) -> u64 {
    let (r, t): (String, String) = serde_json::from_slice(&unsafe { entrada(p, n) }).unwrap_or_default();
    let v: Value = esquema::procesa(&r, &t);
    salida(v.to_string())
}
