//! Leer el texto de un recibo en el propio equipo, sin internet y sin GPU: de un PDF, el texto que lleva dentro; de
//! una foto o una captura, con OCR.
//!
//! - PDF: las palabras de sus 3 primeras páginas (`pdfplumber`, como en el entrenamiento). Los escaneados (solo una
//!   imagen, sin texto) todavía no se leen.
//! - OCR: PP-OCRv6 small, detección y reconocimiento (Apache-2.0), pasados de ONNX a MNN con `mnnconvert` 3.6.2, en
//!   fp32, dentro del ejecutable (`modelos/ocr`, unos 31 MB). Motor: MNN, con el crate `ocr-rs`, en la CPU (en un Mac
//!   M, unas 0,25 s por recibo). Ajustes: los de rapidocr 3.10, con el que se entrenó el modelo que lee los recibos.
//! - Salida: el texto por filas (`lineas`), lo mismo para los dos.
mod lineas;

use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, imageops::FilterType};
use ocr_rs::{DetOptions, OcrEngine, OcrEngineConfig, RecOptions};
use std::io::Cursor;
use std::sync::OnceLock;

const DET: &[u8] = include_bytes!("../../modelos/ocr/det.mnn");
const REC: &[u8] = include_bytes!("../../modelos/ocr/rec.mnn");
const DICCIONARIO: &[u8] = include_bytes!("../../modelos/ocr/dict.txt");

/// El texto de un recibo, por filas: un PDF o una imagen (JPG, PNG, GIF o WebP). La primera imagen carga los modelos.
pub fn texto(bytes: &[u8]) -> Result<String, String> {
    let items = if es_pdf(bytes) { palabras_pdf(bytes)? } else { cajas_imagen(bytes)? };
    let texto = lineas::texto(&items, 2.5).replace('°', "º");
    Ok(texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"))
}

/// Un PDF empieza por «%PDF-» (puede haber algo antes, dentro del primer KB).
fn es_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}

/// Las palabras de las 3 primeras páginas, una página debajo de otra (50 puntos entre medias), como en el entrenamiento:
/// `extract_words(x_tolerance=1.5, y_tolerance=2)`.
fn palabras_pdf(bytes: &[u8]) -> Result<Vec<lineas::Item>, String> {
    use pdfplumber::{Pdf, WordOptions};
    let pdf = Pdf::open_bytes(bytes, None).map_err(|e| format!("el PDF no se puede abrir ({e})"))?;
    let opciones = WordOptions { x_tolerance: 1.5, y_tolerance: 2.0, ..WordOptions::default() };
    let mut items = Vec::new();
    for (i, p) in pdf.pages_iter().enumerate().take(3) {
        let p = p.map_err(|e| format!("la página {} no se puede leer ({e})", i + 1))?;
        let dy = i as f64 * (p.height() + 50.0);
        for w in p.extract_words(&opciones) {
            let (x0, x1) = (w.bbox.x0 as f32, w.bbox.x1 as f32);
            let (y0, y1) = ((w.bbox.top + dy) as f32, (w.bbox.bottom + dy) as f32);
            items.push(lineas::Item { q: [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], t: w.text });
        }
    }
    if items.is_empty() {
        return Err("es un PDF escaneado (una imagen, sin texto dentro): todavía no se lee".into());
    }
    Ok(items)
}

/// Lo que lee el OCR en una imagen: cada trozo de texto con su caja, en los píxeles de la imagen original.
fn cajas_imagen(bytes: &[u8]) -> Result<Vec<lineas::Item>, String> {
    let (img, escala) = a_medida(abrir(bytes).map_err(|e| format!("no es una imagen ni un PDF que se pueda abrir ({e})"))?);
    let leido = motor()?.recognize(&img).map_err(|e| format!("el OCR ha fallado ({e})"))?;
    Ok(leido
        .into_iter()
        .map(|r| {
            let q = match r.bbox.points {
                Some(p) => [(p[0].x, p[0].y), (p[1].x, p[1].y), (p[2].x, p[2].y), (p[3].x, p[3].y)],
                None => {
                    let (x0, y0) = (r.bbox.rect.left() as f32, r.bbox.rect.top() as f32);
                    let (x1, y1) = (x0 + r.bbox.rect.width() as f32, y0 + r.bbox.rect.height() as f32);
                    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                }
            };
            lineas::Item { q: q.map(|(x, y)| (x / escala, y / escala)), t: r.text }
        })
        .collect())
}

/// La imagen, derecha (las fotos del móvil dicen en el EXIF cómo están giradas).
fn abrir(bytes: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut dec = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    let giro = dec.orientation()?;
    let mut img = DynamicImage::from_decoder(dec)?;
    img.apply_orientation(giro);
    Ok(img)
}

/// Al tamaño con el que se midió, como rapidocr: el lado largo, 2000 como mucho; el corto, 736 por lo menos (este
/// agranda la imagen entera). Devuelve también cuánto se ha agrandado, para devolver las cajas a su sitio.
fn a_medida(mut img: DynamicImage) -> (DynamicImage, f32) {
    let (w, h) = img.dimensions();
    if w.max(h) > 2000 {
        let r = 2000.0 / w.max(h) as f64;
        img = img.resize_exact((w as f64 * r) as u32, (h as f64 * r) as u32, FilterType::Triangle);
    }
    let (w, h) = img.dimensions();
    if w.min(h) >= 736 {
        return (img, 1.0);
    }
    let escala = 736.0 / w.min(h).max(1) as f32;
    (img.resize_exact((w as f32 * escala) as u32, (h as f32 * escala) as u32, FilterType::Triangle), escala)
}

/// El motor, cargado una vez. Umbrales de rapidocr: 0,3 y 0,5, unclip 1,6, sin bordes extra ni juntar cajas; líneas con
/// confianza de 0,5 o más; sin quitar letras sueltas por su confianza (rapidocr no lo hace).
fn motor() -> Result<&'static OcrEngine, String> {
    static MOTOR: OnceLock<Result<OcrEngine, String>> = OnceLock::new();
    MOTOR
        .get_or_init(|| {
            let det = DetOptions {
                max_side_len: 4000,
                box_threshold: 0.5,
                unclip_ratio: 1.6,
                score_threshold: 0.3,
                box_border: 0,
                min_area: 9,
                merge_boxes: false,
                ..DetOptions::default()
            };
            let rec = RecOptions { min_score: 0.0, punct_min_score: 0.0, ..RecOptions::default() };
            let hilos = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
            let cfg = OcrEngineConfig::new()
                .with_threads(hilos)
                .with_det_options(det)
                .with_rec_options(rec)
                .with_min_result_confidence(0.5);
            sin_salida(|| OcrEngine::from_bytes(DET, REC, DICCIONARIO, Some(cfg)))
                .map_err(|e| format!("no se pueden cargar los modelos de OCR ({e})"))
        })
        .as_ref()
        .map_err(String::clone)
}

/// MNN escribe en la salida estándar al arrancar («The device supports: …»), y eso estropearía el JSON o la pantalla:
/// mientras carga, la salida va a /dev/null.
#[cfg(unix)]
fn sin_salida<T>(f: impl FnOnce() -> T) -> T {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn dup(fd: i32) -> i32;
        fn dup2(de: i32, a: i32) -> i32;
        fn close(fd: i32) -> i32;
        fn fflush(f: *mut std::ffi::c_void) -> i32;
    }
    let Ok(nulo) = std::fs::OpenOptions::new().write(true).open("/dev/null") else { return f() };
    let _ = std::io::stdout().flush();
    // SAFETY: llamadas de libc sobre descriptores que son nuestros; la salida vuelve a su sitio antes de salir.
    unsafe {
        let copia = dup(1);
        if copia < 0 || dup2(nulo.as_raw_fd(), 1) < 0 {
            if copia >= 0 {
                close(copia);
            }
            return f();
        }
        let r = f();
        fflush(std::ptr::null_mut());
        dup2(copia, 1);
        close(copia);
        r
    }
}

#[cfg(not(unix))]
fn sin_salida<T>(f: impl FnOnce() -> T) -> T {
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_medida_como_rapidocr() {
        let (img, e) = a_medida(DynamicImage::new_rgb8(3000, 1500));
        assert_eq!((img.dimensions(), e), ((2000, 1000), 1.0));
        let (img, e) = a_medida(DynamicImage::new_rgb8(400, 1000));
        assert_eq!((img.dimensions(), e), ((736, 1840), 1.84));
    }

    #[test]
    fn no_es_una_imagen() {
        assert!(texto(b"hola").unwrap_err().contains("no es una imagen ni un PDF"));
    }

    /// Una factura en PDF de las de prueba (inventada), con dos tipos de IVA: sale igual que en el entrenamiento.
    #[test]
    fn lee_un_pdf() {
        let t = texto(include_bytes!("../../pruebas/ocr/factura.pdf")).unwrap();
        for esperado in [
            "N.I.F. A46463303   46019 Valencia",
            "Número: 2023-0778   Fecha: 01.09.2023",
            "IVA 4%   23,68   0,95   24,63   Total IVA   10,53",
            "IVA 21%   45,63   9,58   55,21   TOTAL   79,84 EUR",
        ] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }

    /// Un PDF que solo lleva una imagen (como los de un escáner): lo dice, en vez de dar un texto vacío.
    #[test]
    fn pdf_escaneado() {
        assert!(texto(include_bytes!("../../pruebas/ocr/escaneado.pdf")).unwrap_err().contains("PDF escaneado"));
    }

    /// Una foto de un tique de los de prueba (inventado): lee el NIF, el número, la fecha y el total.
    #[test]
    fn lee_un_tique() {
        let t = texto(include_bytes!("../../pruebas/ocr/tique.jpg")).unwrap();
        for esperado in ["NIF:62132633L", "Recibo T-7232/2024   20/6/24", "TOTAL   35,00€"] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }

    /// La misma foto guardada tumbada, con el EXIF diciendo que se gire (como las del móvil): sin girarla, no se lee
    /// nada.
    #[test]
    fn endereza_por_el_exif() {
        let t = texto(include_bytes!("../../pruebas/ocr/tique_girado.jpg")).unwrap();
        for esperado in ["NIF:62132633L", "TOTAL   35,00€"] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }
}
