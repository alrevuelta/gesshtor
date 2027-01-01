//! Los recibos de gesshtor: leer una factura o un tique (PDF, foto o captura) y sacar sus datos (número, fecha,
//! emisor, NIF, IVA, total…), todo en el propio equipo, sin mandarlo a ningún sitio.
//!
//! - `ocr`: el texto del documento: del PDF o, en una foto, con el OCR (PP-OCRv6, dentro); `lineas`, en filas.
//! - `lector`: sus datos con el modelo ajustado (un GGUF que `descarga` baja la primera vez); `esquema`, pasar lo que
//!   contesta a los campos de gesshtor y el filtro de lo dudoso.
//!
//! ```no_run
//! # #[cfg(feature = "motores")] {
//! let texto = gesshtor_recibos::ocr::texto(&std::fs::read("factura.pdf").unwrap()).unwrap();
//! let modelo = gesshtor_recibos::descarga::asegurar(&gesshtor_recibos::descarga::MODELO, |_, _| {}).unwrap();
//! let datos = gesshtor_recibos::lector::Lector::cargar(&modelo).unwrap().datos(&texto).unwrap();
//! # }
//! ```
//!
//! Features: `motores` (por defecto) trae los motores en C++, el OCR (MNN) y el modelo (llama.cpp). Sin ella quedan
//! `lineas` y `esquema`, en Rust puro: los usa la web, que corre el OCR y el modelo en el navegador.
//! `mnn-desde-fuente` compila MNN en vez de bajarlo (para Linux musl); `pruebas`, ayudas para las pruebas de quien lo usa.
// Rust puro: también en la web.
// Copiado tal cual de la prueba de Rust del paquete del modelo (comprobado igual que Python en 49.776 respuestas): sin
// tocarlo, para poder compararlo con el original.
#[allow(clippy::unnecessary_map_or, clippy::collapsible_if, clippy::get_first, clippy::redundant_guards, clippy::regex_creation_in_loops)]
pub mod esquema;
pub mod lineas;
// Con los motores en C++.
#[cfg(feature = "motores")]
pub mod descarga;
#[cfg(feature = "motores")]
pub mod lector;
#[cfg(feature = "motores")]
pub mod ocr;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Lo que contestó el modelo en algunos recibos de prueba (inventados), con su texto: el esquema y el filtro dan lo
    /// mismo que el original del paquete del modelo, el comprobado con Python (`pruebas/lector/esquema.jsonl`).
    #[test]
    fn esquema_como_en_python() {
        let casos = include_str!("../pruebas/lector/esquema.jsonl");
        let mut n = 0;
        for l in casos.lines().filter(|l| !l.trim().is_empty()) {
            let c: Value = serde_json::from_str(l).unwrap();
            let r = esquema::procesa(c["salida"].as_str().unwrap(), c["texto"].as_str().unwrap());
            assert_eq!(r, c["esperado"], "{}", c["id"]);
            n += 1;
        }
        assert!(n >= 10);
    }

    /// El nombre del emisor en dos o tres líneas, con el cliente en la otra columna: está, y no hay que avisar. Uno
    /// inventado, a medias o con los trozos desordenados, sí.
    #[test]
    fn emisor_en_varias_lineas() {
        let motivo = |p: &str, t: &str| {
            let r = serde_json::json!({"t": "factura", "p": p, "n": "F1", "f": "01/07/2026", "tot": "60,00€"}).to_string();
            esquema::procesa(&r, &format!("Factura F1   01/07/2026\n{t}\nTOTAL   60,00€"))["motivo"].as_str().unwrap().to_string()
        };
        let dos = "CARDO & ESTELA ASESORES,   Cliente\nS.L.   MIRTO, S.L.\nCalle Alta 1   Calle Baja 2";
        assert_eq!(motivo("CARDO & ESTELA ASESORES, S.L.", dos), "ok");
        assert_eq!(motivo("Cardo & Estela Asesores, S.L.", &format!("Emisor: {dos}")), "ok");
        assert_eq!(motivo("CARDO & ESTELA ASESORES, S.L.", "CARDO & ESTELA   Cliente\nASESORES,   MIRTO\nS.L.   Calle"), "ok");
        for malo in ["CARDO & ESTELA ASESORES, S.A.", "NOGAL & ESTELA ASESORES, S.L.", "CARDO & ESTELA Cliente", "S.L. CARDO & ESTELA ASESORES,"] {
            assert_eq!(motivo(malo, dos), "no_en_ocr:p", "{malo}");
        }
        assert_eq!(motivo("CARDO & ESTELA ASESORES, S.L.", "CARDO & ESTELA ASESORES,   Cliente\nCalle Alta 1\nS.L."), "no_en_ocr:p");
    }
}
