//! Leer el texto de un recibo en el propio equipo, sin internet y sin GPU: de un PDF, el texto que lleva dentro; de
//! una foto o una captura, con OCR.
//!
//! - PDF: las palabras de sus 3 primeras páginas (`pdfplumber`, como en el entrenamiento). Los escaneados (sin texto
//!   dentro): la imagen de cada página, por el OCR, como una foto.
//! - OCR: PP-OCRv6 small, detección y reconocimiento (Apache-2.0), pasados de ONNX a MNN con `mnnconvert` 3.6.2, en
//!   fp32, dentro del ejecutable (`modelos/ocr`, unos 31 MB). Motor: MNN, con el crate `ocr-rs`, en la CPU (en un Mac
//!   M, unas 0,25 s por recibo). Ajustes: los de rapidocr 3.10, con el que se entrenó el modelo que lee los recibos.
//! - Salida: el texto por filas (`lineas`), lo mismo para los dos.
use crate::lineas;

use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, imageops::FilterType};
use ocr_rs::{DetOptions, OcrEngine, OcrEngineConfig, RecOptions};
use std::io::Cursor;
use std::sync::OnceLock;

const DET: &[u8] = include_bytes!("../modelos/ocr/det.mnn");
const REC: &[u8] = include_bytes!("../modelos/ocr/rec.mnn");
const DICCIONARIO: &[u8] = include_bytes!("../modelos/ocr/dict.txt");

/// El texto de un recibo, por filas: un PDF o una imagen (JPG, PNG, GIF o WebP). La primera imagen carga los modelos.
pub fn texto(bytes: &[u8]) -> Result<String, String> {
    let items = match es_pdf(bytes) {
        true => match palabras_pdf(bytes)? {
            v if v.is_empty() => imagenes_pdf(bytes)?,
            v => v,
        },
        false => cajas_imagen(bytes)?,
    };
    let texto = lineas::limpia(&lineas::texto(&items, 2.5));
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
    Ok(items)
}

/// Un PDF escaneado (sin texto dentro): la imagen más grande de cada una de sus 3 primeras páginas, por el OCR, una
/// debajo de otra (50 píxeles entre medias). Se leen las que el PDF guarda en JPEG (las de casi todos los escáneres y
/// móviles) o tal cual, en gris o en color de 8 bits; las de fax (CCITT, JBIG2) y las demás, no. El EXIF no se mira:
/// el PDF la enseña como está. Todavía no: una página girada en el PDF (`/Rotate`) o partida en tiras (de cada una
/// se lee solo la tira más grande). Y si el PDF lleva algo de texto (una capa de texto del escáner), se lee ese.
fn imagenes_pdf(bytes: &[u8]) -> Result<Vec<lineas::Item>, String> {
    use pdfplumber::{ExtractOptions, Pdf};
    let opciones = ExtractOptions { extract_image_data: true, ..ExtractOptions::default() };
    let pdf = Pdf::open_bytes(bytes, Some(opciones)).map_err(|e| format!("el PDF no se puede abrir ({e})"))?;
    let (mut items, mut dy, mut alguna) = (Vec::new(), 0.0, false);
    for (i, p) in pdf.pages_iter().enumerate().take(3) {
        let p = p.map_err(|e| format!("la página {} no se puede leer ({e})", i + 1))?;
        let Some(img) = p.images().iter().filter_map(imagen).max_by_key(|x| x.width() as u64 * x.height() as u64) else { continue };
        alguna = true;
        let alto = img.height() as f32;
        items.extend(cajas(img)?.into_iter().map(|mut it| {
            it.q = it.q.map(|(x, y)| (x, y + dy));
            it
        }));
        dy += alto + 50.0;
    }
    match (alguna, items.is_empty()) {
        (false, _) => Err("es un PDF escaneado y su imagen no se puede leer (no es JPEG ni una imagen sin comprimir)".into()),
        (true, true) => Err("es un PDF escaneado y no se ve texto en su imagen".into()),
        (true, false) => Ok(items),
    }
}

/// Una imagen de un PDF, si es de las que se leen (ver `imagenes_pdf`): en JPEG, o sus píxeles tal cual (gris o
/// color, de 8 bits: se sabe cuál por lo que ocupan).
fn imagen(i: &pdfplumber::Image) -> Option<DynamicImage> {
    let datos = i.data.as_ref()?;
    if i.filter == Some(pdfplumber::ImageFilter::DCTDecode) {
        return image::load_from_memory_with_format(datos, image::ImageFormat::Jpeg).ok();
    }
    let (w, h) = (i.src_width?, i.src_height?);
    if i.bits_per_component != Some(8) {
        return None;
    }
    let n = w as usize * h as usize;
    match datos.len() {
        x if x == n => image::GrayImage::from_raw(w, h, datos.clone()).map(DynamicImage::ImageLuma8),
        x if x == 3 * n => image::RgbImage::from_raw(w, h, datos.clone()).map(DynamicImage::ImageRgb8),
        _ => None,
    }
}

/// Lo que lee el OCR en una foto o una captura (ver `cajas`).
fn cajas_imagen(bytes: &[u8]) -> Result<Vec<lineas::Item>, String> {
    cajas(abrir(bytes).map_err(|e| format!("no es una imagen ni un PDF que se pueda abrir ({e})"))?)
}

/// Lo que lee el OCR en una imagen: cada trozo de texto con su caja, en los píxeles de la imagen original.
fn cajas(img: DynamicImage) -> Result<Vec<lineas::Item>, String> {
    let (img, escala) = a_medida(img);
    let motor = motor()?;
    let mut leido = motor.recognize(&img).map_err(|e| format!("el OCR ha fallado ({e})"))?;
    let mut altos: Vec<u32> = leido.iter().map(|r| r.bbox.rect.height()).collect();
    altos.sort_unstable();
    let normal = altos.get(altos.len() / 2).copied().unwrap_or(0);
    for r in leido.iter_mut().filter(|r| r.confidence < 0.9 && r.bbox.rect.height() * 2 >= normal * 3) {
        releer(motor, &img, r);
    }
    Ok(leido
        .into_iter()
        .filter(|r| r.confidence >= 0.5)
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

/// Un trozo mucho más alto que los demás y leído con poca confianza se lee otra vez, estirado al doble de ancho: en
/// muchos tiques el total va impreso al doble de alto, y con las cifras tan estrechas se pierde alguna («228,00» →
/// «2,00»). Solo se cambia si sale un importe y con más confianza.
fn releer(motor: &OcrEngine, img: &DynamicImage, r: &mut ocr_rs::OcrResult_) {
    let c = r.bbox.rect;
    let (x, y) = (c.left().max(0) as u32, c.top().max(0) as u32);
    if x >= img.width() || y >= img.height() {
        return;
    }
    let trozo = img.crop_imm(x, y, c.width().min(img.width() - x), c.height().min(img.height() - y));
    let ancho = trozo.resize_exact(trozo.width() * 2, trozo.height(), FilterType::Triangle);
    if let Ok(otra) = motor.recognize_text(&ancho)
        && otra.confidence > r.confidence
        && es_importe(&otra.text)
    {
        (r.text, r.confidence) = (otra.text, otra.confidence);
    }
}

/// ¿Es un importe con céntimos, y nada más? («228,00€», «1.234,50 EUR»)
fn es_importe(t: &str) -> bool {
    let n = t.trim().trim_end_matches("EUR").trim_matches(|c| c == '€' || c == ' ');
    let b = n.as_bytes();
    b.len() >= 4
        && b[0].is_ascii_digit()
        && b.iter().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b','))
        && matches!(b[b.len() - 3], b'.' | b',')
        && b[b.len() - 2..].iter().all(u8::is_ascii_digit)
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

/// El motor, cargado una vez. Umbrales de rapidocr: 0,3 y 0,5, unclip 1,6, sin bordes extra ni juntar cajas; sin
/// descartar aquí las líneas dudosas (lo hace `cajas`, después de releer los totales) ni quitar letras sueltas por su
/// confianza (rapidocr no lo hace).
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
                .with_min_result_confidence(0.0);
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

/// Para las pruebas: un PDF de una página que solo lleva una imagen, como el de un escáner. `filtro` es «DCTDecode»
/// con un JPEG, o «» con los píxeles tal cual (`espacio`: «DeviceRGB» o «DeviceGray», de 8 bits).
#[cfg(any(test, feature = "pruebas"))]
#[doc(hidden)]
pub fn pdf_con_imagen(w: u32, h: u32, espacio: &str, filtro: &str, datos: &[u8]) -> Vec<u8> {
    let (pw, ph) = (w as f32 / 2.0, h as f32 / 2.0);
    let contenido = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
    let filtro = if filtro.is_empty() { String::new() } else { format!(" /Filter /{filtro}") };
    let mut imagen = format!(
        "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{espacio} /BitsPerComponent 8{filtro} /Length {} >>\nstream\n",
        datos.len()
    )
    .into_bytes();
    imagen.extend_from_slice(datos);
    imagen.extend_from_slice(b"\nendstream");
    let objetos = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").into_bytes(),
        imagen,
        format!("<< /Length {} >>\nstream\n{contenido}\nendstream", contenido.len()).into_bytes(),
    ];
    let (mut pdf, mut donde) = (b"%PDF-1.4\n".to_vec(), Vec::new());
    for (i, o) in objetos.iter().enumerate() {
        donde.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(o);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).as_bytes());
    for d in donde {
        pdf.extend_from_slice(format!("{d:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objetos.len() + 1).as_bytes());
    pdf
}

/// Para las pruebas: el tique de `pruebas/ocr/tique.jpg` escaneado, en un PDF (con su JPEG dentro).
#[cfg(any(test, feature = "pruebas"))]
#[doc(hidden)]
pub fn tique_escaneado() -> Vec<u8> {
    let jpg = include_bytes!("../pruebas/ocr/tique.jpg");
    let img = image::load_from_memory(jpg).unwrap();
    pdf_con_imagen(img.width(), img.height(), "DeviceRGB", "DCTDecode", jpg)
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

    /// Un tique inventado con el total al doble de alto y muy junto: sin releerlo, no sale.
    #[test]
    fn total_alto_y_estrecho() {
        let t = texto(include_bytes!("../pruebas/ocr/total_alto.png")).unwrap();
        assert!(t.contains("228,00"), "{t}");
        assert!(es_importe("1.234,50 EUR") && es_importe("228,00€"));
        assert!(!es_importe("2028") && !es_importe("12:30") && !es_importe("Total 2,00") && !es_importe("€"));
    }

    #[test]
    fn no_es_una_imagen() {
        assert!(texto(b"hola").unwrap_err().contains("no es una imagen ni un PDF"));
    }

    /// Una factura en PDF de las de prueba (inventada), con dos tipos de IVA: sale igual que en el entrenamiento.
    #[test]
    fn lee_un_pdf() {
        let t = texto(include_bytes!("../pruebas/ocr/factura.pdf")).unwrap();
        for esperado in [
            "N.I.F. A46463303   46019 Valencia",
            "Número: 2023-0778   Fecha: 01.09.2023",
            "IVA 4%   23,68   0,95   24,63   Total IVA   10,53",
            "IVA 21%   45,63   9,58   55,21   TOTAL   79,84 EUR",
        ] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }

    /// Un PDF que solo lleva una imagen (como los de un escáner): se lee su imagen con el OCR, como la foto (el mismo
    /// tique, metido en un PDF en JPEG, o con sus píxeles tal cual, en color o en gris). Si en la imagen no se ve
    /// texto, o no es de las que se leen (aquí, de 1 bit), lo dice, en vez de dar un texto vacío.
    #[test]
    fn pdf_escaneado() {
        let foto = texto(include_bytes!("../pruebas/ocr/tique.jpg")).unwrap();
        assert_eq!(texto(&tique_escaneado()).unwrap(), foto);
        let img = image::load_from_memory(include_bytes!("../pruebas/ocr/tique.jpg")).unwrap();
        let (w, h) = (img.width(), img.height());
        assert_eq!(texto(&pdf_con_imagen(w, h, "DeviceRGB", "", &img.to_rgb8().into_raw())).unwrap(), foto);
        let gris = texto(&pdf_con_imagen(w, h, "DeviceGray", "", &img.to_luma8().into_raw())).unwrap();
        assert!(gris.contains("NIF:62132633L") && gris.contains("TOTAL   35,00€"), "{gris}");
        assert!(texto(include_bytes!("../pruebas/ocr/escaneado.pdf")).unwrap_err().contains("no se ve texto"));
        let fax = String::from_utf8_lossy(&pdf_con_imagen(8, 8, "DeviceGray", "", &[0; 8])).replace("/BitsPerComponent 8", "/BitsPerComponent 1");
        assert!(texto(fax.as_bytes()).unwrap_err().contains("no se puede leer"), "{:?}", texto(fax.as_bytes()));
    }

    /// Una foto de un tique de los de prueba (inventado): lee el NIF, el número, la fecha y el total.
    #[test]
    fn lee_un_tique() {
        let t = texto(include_bytes!("../pruebas/ocr/tique.jpg")).unwrap();
        for esperado in ["NIF:62132633L", "Recibo T-7232/2024   20/6/24", "TOTAL   35,00€"] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }

    /// La misma foto guardada tumbada, con el EXIF diciendo que se gire (como las del móvil): sin girarla, no se lee
    /// nada.
    #[test]
    fn endereza_por_el_exif() {
        let t = texto(include_bytes!("../pruebas/ocr/tique_girado.jpg")).unwrap();
        for esperado in ["NIF:62132633L", "TOTAL   35,00€"] {
            assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
        }
    }
}
