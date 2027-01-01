//! Arrastrar recibos al terminal y que la app los lea sola, sin mandarlos a nadie: su texto (`ocr`) pasa por el
//! modelo que se ha bajado (`lector`, una vez, al abrir la app) y lo que saca se comprueba y se apunta donde va
//! (`entendido`): un gasto en Autónomo › Gastos o, si la factura la emitiste tú (al traerlas de otro programa), en
//! Autónomo › Facturas. Es para recibos y facturas: las nóminas no se leen aquí.
//!
//! - `mod.rs`: las rutas que pega el terminal al soltar ficheros, qué ficheros valen, su huella (para no meter dos
//!   veces el mismo) y su copia en `documentos/`; `entender`, que lo junta todo, y el hilo que lee (`lector_en_marcha`).
//! - `entendido.rs`: lo que saca el modelo, comprobado (no es de fiar), y su paso a gasto o factura con las reglas del
//!   IVA y del IRPF.
mod entendido;

pub use entendido::{categoria, de_recibo, guardar, repetido, Apunte, Entendido};

use crate::dominio::{almacen, fmt, Datos};
use crate::{descarga, lector::Lector};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

/* ================= lo que pega el terminal ================= */

/// Lo que pega el terminal al soltar uno o varios ficheros, como rutas: (las que son ficheros, lo que no se
/// encuentra). Cada terminal lo pega a su manera: con los espacios escapados (`/a/mi\ nómina.pdf`), entre comillas,
/// como `file:///a/mi%20n%C3%B3mina.pdf`, uno por línea o varios en la misma separados por espacios. Una línea
/// entera que ya es un fichero (con espacios sin escapar) vale tal cual.
pub fn rutas_pegadas(texto: &str) -> (Vec<PathBuf>, Vec<String>) {
    let (mut si, mut no) = (Vec::new(), Vec::new());
    for linea in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let entera = ruta_de(linea.trim_matches(|c| c == '"' || c == '\''));
        let trozos = if entera.is_file() { vec![entera] } else { trocear(linea).iter().map(|t| ruta_de(t)).collect() };
        for p in trozos {
            if p.is_file() {
                if !si.contains(&p) {
                    si.push(p);
                }
            } else {
                no.push(p.to_string_lossy().to_string());
            }
        }
    }
    (si, no)
}

/// Una línea en trozos como lo haría la shell: separados por espacios, con comillas y `\` para escapar (en Windows
/// la `\` separa carpetas: no escapa nada).
fn trocear(linea: &str) -> Vec<String> {
    let escapa = !cfg!(windows);
    let (mut v, mut t, mut comilla, mut hay) = (Vec::new(), String::new(), None, false);
    let mut it = linea.chars();
    while let Some(c) = it.next() {
        match (comilla, c) {
            (_, '\\') if escapa && comilla != Some('\'') => {
                if let Some(x) = it.next() {
                    t.push(x);
                }
                hay = true;
            }
            (Some(q), c) if c == q => comilla = None,
            (Some(_), c) => t.push(c),
            (None, '"' | '\'') => {
                comilla = Some(c);
                hay = true;
            }
            (None, c) if c.is_whitespace() => {
                if hay || !t.is_empty() {
                    v.push(std::mem::take(&mut t));
                }
                hay = false;
            }
            (None, c) => t.push(c),
        }
    }
    if hay || !t.is_empty() {
        v.push(t);
    }
    v
}

/// Un trozo como ruta: `file://…` sin el esquema y con los `%XX` descodificados (un `+` es un `+`).
fn ruta_de(t: &str) -> PathBuf {
    let Some(resto) = t.strip_prefix("file://") else { return PathBuf::from(t) };
    let resto = resto.strip_prefix("localhost").unwrap_or(resto);
    let b = resto.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |j: usize| b.get(j).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(a), Some(c)) => {
                out.push((a * 16 + c) as u8);
                i += 3;
            }
            (x, ..) => {
                out.push(x);
                i += 1;
            }
        }
    }
    PathBuf::from(String::from_utf8_lossy(&out).to_string())
}

/* ================= los ficheros ================= */

/// Lo más grande que se lee (un recibo, en PDF o en foto, ocupa mucho menos; la foto de un móvil, unos MB).
const MAX: usize = 20 * 1024 * 1024;

/// Un documento arrastrado, leído: su nombre, su tipo, su contenido y su huella.
#[derive(Debug, Clone)]
pub struct Fichero {
    pub nombre: String,
    /// `application/pdf`, `image/jpeg`…
    pub tipo: &'static str,
    pub bytes: Vec<u8>,
    /// Huella del contenido: el mismo documento, con otro nombre, tiene la misma.
    pub huella: String,
}

/// El tipo de un fichero que se puede mandar (PDF o imagen), por su extensión.
fn tipo_de(ruta: &Path) -> Option<&'static str> {
    let ext = ruta.extension()?.to_str()?.to_lowercase();
    Some(match ext.as_str() {
        "pdf" => "application/pdf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}

/// Lee un fichero arrastrado, si es de los que valen (PDF, JPG, PNG, GIF o WebP) y no es demasiado grande.
pub fn leer(ruta: &Path) -> Result<Fichero, String> {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let Some(tipo) = tipo_de(ruta) else {
        return Err(format!("{nombre}: solo se pueden leer PDF y fotos (JPG, PNG, GIF o WebP)."));
    };
    let bytes = std::fs::read(ruta).map_err(|e| format!("{nombre}: no se puede leer ({e})."))?;
    if bytes.len() > MAX {
        return Err(format!("{nombre}: es demasiado grande (más de {} MB).", MAX / 1024 / 1024));
    }
    if bytes.is_empty() {
        return Err(format!("{nombre}: está vacío."));
    }
    let huella = huella(&bytes);
    Ok(Fichero { nombre, tipo, bytes, huella })
}

/// Las 12 primeras cifras del FNV-1a de 64 bits (el de `fuente::Huella`): para reconocer el mismo documento, no para
/// seguridad.
fn huella(bytes: &[u8]) -> String {
    crate::dominio::fuente::Huella::de(bytes).fnv[..12].to_string()
}

/// El nombre de la copia en `documentos/`: el original, sin caracteres raros, y la huella («recibo-taxi-1a2b….jpg»).
pub fn nombre_copia(f: &Fichero) -> String {
    let p = Path::new(&f.nombre);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let base = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut limpio = String::new();
    for c in base.chars() {
        let c = if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' };
        if !(c == '-' && (limpio.is_empty() || limpio.ends_with('-'))) {
            limpio.push(c);
        }
    }
    let limpio: String = limpio.trim_matches('-').chars().take(60).collect();
    let limpio = if limpio.is_empty() { "documento".to_string() } else { limpio };
    format!("{limpio}-{}.{ext}", f.huella)
}

/// Guarda la copia del documento en `documentos/` (si no estaba ya) y devuelve su nombre.
pub fn guardar_copia(dir: &Path, f: &Fichero) -> io::Result<String> {
    let nombre = nombre_copia(f);
    let carpeta = dir.join("documentos");
    std::fs::create_dir_all(&carpeta)?;
    let ruta = carpeta.join(&nombre);
    if !ruta.is_file() {
        almacen::escribir_atomico(&ruta, &f.bytes)?;
    }
    Ok(nombre)
}

/// ¿Ya está metido este documento (por su huella, en el adjunto de un gasto, una factura o una nómina)? Dice dónde.
pub fn ya_metido(d: &Datos, huella: &str) -> Option<String> {
    let suyo = |doc: &str| !doc.is_empty() && doc.contains(&format!("-{huella}."));
    if let Some(g) = d.gastos.iter().find(|g| suyo(&g.doc)) {
        return Some(format!("ya está en tus gastos ({}, {})", g.proveedor, fmt::fecha_corta(&g.fecha)));
    }
    if let Some(f) = d.facturas.iter().find(|f| suyo(&f.doc)) {
        return Some(format!("ya está en tus facturas ({}, {})", f.cliente.nombre, fmt::fecha_corta(&f.fecha)));
    }
    if let Some(n) = d.nominas.iter().find(|n| suyo(&n.doc)) {
        return Some(format!("ya está en tus nóminas ({} de {})", fmt::MESES.get((n.mes as usize).wrapping_sub(1)).unwrap_or(&"?"), n.anio));
    }
    None
}

/* ================= leer ================= */

/// Lo que ha salido de un documento: lo entendido, o por qué no.
#[derive(Debug)]
pub struct Leido {
    pub fichero: Fichero,
    pub resultado: Result<Entendido, String>,
}

/// Lee un documento con el modelo y lo comprueba (ver `entender`).
pub fn clasificar(lector: &Lector, f: Fichero, nif: &str, hoy: &str) -> Leido {
    let resultado = entender(lector, &f.bytes, nif, hoy);
    Leido { fichero: f, resultado }
}

/// Un recibo (un PDF o una foto): su texto, lo que saca de él el modelo y eso, comprobado y pasado a un gasto o a una
/// factura tuya. `nif` es el tuyo (para saber si la factura va a tu nombre o si la emitiste tú) y `hoy`, la fecha de
/// hoy. Tarda un segundo en un Mac y algunos más en un ordenador lento: va en segundo plano.
pub fn entender(lector: &Lector, bytes: &[u8], nif: &str, hoy: &str) -> Result<Entendido, String> {
    let texto = crate::ocr::texto(bytes).map_err(|e| format!("No se ha podido leer: {e}."))?;
    if texto.trim().is_empty() {
        return Err("No se ve ningún texto: no parece un recibo.".into());
    }
    if es_nomina(&texto) {
        return Err("Es una nómina: aquí solo se leen recibos y facturas (las nóminas van en Empleo › Nóminas).".into());
    }
    let v = lector.datos(&texto).map_err(|e| format!("No se ha podido leer: {e}."))?;
    entendido::de_recibo(&v, nif, hoy)
}

/// ¿Es una nómina? El modelo no las conoce y las leería como un recibo. Se reconoce por cómo está hecha (dos o más de
/// sus apartados: devengos, líquido a percibir, base de cotización…), no por la palabra «nómina»: la factura de una
/// gestoría puede decir «confección de nóminas».
fn es_nomina(texto: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    const SUYOS: [&str; 8] = ["devengos", "liquido a percibir", "total devengado", "total a deducir", "base de cotizacion", "contingencias comunes", "salario base", "periodo de liquidacion"];
    let t: String = texto.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    SUYOS.iter().filter(|s| t.contains(*s)).count() >= 2
}

/* ================= el hilo que lee ================= */

/// Un documento que leer, con tu NIF y la fecha de hoy.
pub type Trabajo = (Fichero, String, String);

/// Lo que guarda `bajado` cuando no se está bajando el modelo (si se está bajando, lleva el %).
pub const SIN_BAJAR: u8 = u8::MAX;

/// El hilo que lee los recibos, de uno en uno. Primero baja el modelo, si no está (al abrir la app: así ya está
/// cuando arrastras algo), apuntando el % en `bajado`; luego lee lo que le llega y lo devuelve por `salida`. El modelo
/// se carga con el primero y se queda cargado: un solo modelo, por muchos que arrastres. Si no se ha podido bajar
/// (sin internet), lo intenta otra vez con cada documento. No escribe nada en pantalla (la app está abierta).
pub fn lector_en_marcha(trabajos: Receiver<Trabajo>, salida: Sender<Leido>, bajado: Arc<AtomicU8>) {
    let bajar = || {
        let r = descarga::asegurar(&descarga::MODELO, |n, total| bajado.store((n * 100 / total.max(1)).min(100) as u8, Ordering::Relaxed));
        bajado.store(SIN_BAJAR, Ordering::Relaxed);
        r
    };
    let _ = bajar();
    let mut lector: Option<Lector> = None;
    for (f, nif, hoy) in trabajos {
        if lector.is_none() {
            match bajar().and_then(|ruta| Lector::cargar(&ruta)) {
                Ok(l) => lector = Some(l),
                Err(e) => {
                    if salida.send(Leido { fichero: f, resultado: Err(format!("No se puede leer sin el modelo: {e}.")) }).is_err() {
                        break;
                    }
                    continue;
                }
            }
        }
        let Some(l) = lector.as_ref() else { continue };
        if salida.send(clasificar(l, f, &nif, &hoy)).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dominio::{Gasto, Nomina};

    /// Una carpeta temporal con ficheros inventados, con los nombres raros que dan los terminales.
    fn carpeta(nombres: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gesshtor-pegar-{}", crate::dominio::uid()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in nombres {
            std::fs::write(dir.join(n), b"%PDF-1.4 inventado").unwrap();
        }
        dir
    }

    #[test]
    fn rutas_como_las_pega_cada_terminal() {
        let dir = carpeta(&["Nómina, marzo +.pdf", "tique.jpg", "otro (2).pdf"]);
        let d = dir.to_string_lossy().to_string();
        let a = dir.join("Nómina, marzo +.pdf");
        let b = dir.join("tique.jpg");
        let c = dir.join("otro (2).pdf");
        let escapada = |p: &Path| p.to_string_lossy().replace(' ', "\\ ").replace('(', "\\(").replace(')', "\\)").replace(',', "\\,");
        let casos: Vec<(String, Vec<&PathBuf>)> = vec![
            // macOS (Terminal, iTerm): los espacios y lo raro, escapados; varios, separados por un espacio.
            (format!("{} {}", escapada(&a), escapada(&b)), vec![&a, &b]),
            // Entre comillas simples (GNOME) o dobles (Windows Terminal), con un espacio al final.
            (format!("'{}' \"{}\" ", a.display(), c.display()), vec![&a, &c]),
            // Como URL, con los %XX (el «+» es un «+»), uno por línea.
            (format!("file://{}/N%C3%B3mina,%20marzo%20+.pdf\nfile://localhost{}/tique.jpg\n", d, d), vec![&a, &b]),
            // Una línea entera con espacios sin escapar.
            (format!("{}\n", c.display()), vec![&c]),
            // El mismo dos veces: una.
            (format!("{} {}", escapada(&b), escapada(&b)), vec![&b]),
        ];
        for (texto, esperado) in casos {
            let (si, no) = rutas_pegadas(&texto);
            assert_eq!(si.iter().collect::<Vec<_>>(), esperado, "{texto}");
            assert!(no.is_empty(), "{texto}: {no:?}");
        }
        // Lo que no es un fichero se dice; un texto cualquiera no da ninguna ruta.
        let (si, no) = rutas_pegadas(&format!("{} {}/no-existe.pdf", escapada(&b), d));
        assert_eq!((si.len(), no.len()), (1, 1));
        assert!(no[0].ends_with("no-existe.pdf"));
        let (si, _) = rutas_pegadas("hola, esto es texto");
        assert!(si.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ficheros_huella_y_copia() {
        let dir = carpeta(&["Mi tique (1).PDF", "nota.txt", "foto.heic"]);
        let f = leer(&dir.join("Mi tique (1).PDF")).unwrap();
        assert_eq!(f.tipo, "application/pdf");
        assert_eq!(f.huella.len(), 12);
        // La misma de siempre (va en los nombres de las copias): FNV-1a de 64 bits, sus 12 primeras cifras.
        assert_eq!(huella(b"hola"), "4029fbcc7e6d");
        assert_eq!(nombre_copia(&f), format!("Mi-tique-1-{}.pdf", f.huella));
        assert!(leer(&dir.join("nota.txt")).unwrap_err().contains("solo se pueden leer PDF"));
        assert!(leer(&dir.join("foto.heic")).is_err());
        // La copia va a documentos/ y la app la encuentra; un documento con esa huella ya está metido.
        let nombre = guardar_copia(&dir, &f).unwrap();
        assert!(almacen::documento(&dir, &nombre).is_some());
        let mut d = Datos::default();
        assert!(ya_metido(&d, &f.huella).is_none());
        d.gastos.push(Gasto { proveedor: "Taxi Inventado".into(), fecha: "2026-01-02".into(), doc: nombre.clone(), ..Default::default() });
        assert!(ya_metido(&d, &f.huella).unwrap().contains("gastos"));
        d.gastos.clear();
        d.nominas.push(Nomina { anio: 2025, mes: 3, doc: nombre, ..Default::default() });
        assert!(ya_metido(&d, &f.huella).unwrap().contains("marzo de 2025"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Una nómina se reconoce por sus apartados; la factura de una gestoría que dice «nóminas», no.
    #[test]
    fn las_nominas_no_se_leen_aqui() {
        assert!(es_nomina("EMPRESA INVENTADA SL\nPeriodo de liquidación: marzo 2026\nDEVENGOS\nSalario base 1.800,00\nLíquido a percibir 1.500,00"));
        assert!(es_nomina("TOTAL DEVENGADO 2.000,00   TOTAL A   DEDUCIR 300,00"));
        assert!(!es_nomina("GESTORÍA INVENTADA SL\nConfección de nóminas y seguros sociales, marzo\nBase imponible 100,00\nIVA 21 % 21,00\nTotal 121,00"));
        assert!(!es_nomina("Nómina de marzo\nTotal 121,00"));
    }

    /// El hilo que lee, de verdad (con el modelo de la caché; si no está, lo baja: unos 400 MB):
    ///
    ///     cargo test el_hilo_que_lee -- --ignored --nocapture
    ///
    /// Le llegan un tique en foto, el mismo escaneado en PDF, una factura en PDF y un PDF escaneado sin texto que se
    /// vea; los devuelve por orden, y lo bajado vuelve a «sin bajar».
    #[test]
    #[ignore]
    fn el_hilo_que_lee() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let (tx, rx) = channel();
        let (salida, llegan) = channel();
        let bajado = Arc::new(AtomicU8::new(SIN_BAJAR));
        let b = bajado.clone();
        let hilo = std::thread::spawn(move || lector_en_marcha(rx, salida, b));
        let escaneado = crate::ocr::tique_escaneado();
        let docs: [(&str, &[u8]); 4] = [
            ("tique.jpg", include_bytes!("../../crates/recibos/pruebas/ocr/tique.jpg")),
            ("tique_escaneado.pdf", &escaneado),
            ("factura.pdf", include_bytes!("../../crates/recibos/pruebas/ocr/factura.pdf")),
            ("escaneado.pdf", include_bytes!("../../crates/recibos/pruebas/ocr/escaneado.pdf")),
        ];
        for (nombre, bytes) in docs {
            tx.send((Fichero { nombre: nombre.into(), tipo: "application/pdf", bytes: bytes.to_vec(), huella: huella(bytes) }, String::new(), fmt::hoy())).unwrap();
        }
        drop(tx);
        let (mut leidos, mut visto) = (Vec::new(), Vec::new());
        while leidos.len() < docs.len() {
            match llegan.recv_timeout(std::time::Duration::from_millis(200)) {
                Ok(l) => leidos.push(l),
                Err(RecvTimeoutError::Timeout) => visto.push(bajado.load(Ordering::Relaxed)),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        hilo.join().unwrap();
        assert_eq!(bajado.load(Ordering::Relaxed), SIN_BAJAR);
        let bajando: Vec<u8> = visto.into_iter().filter(|p| *p != SIN_BAJAR).collect();
        println!("bajado (en %), visto mientras tanto: {:?}…{:?} ({} veces)", bajando.first(), bajando.last(), bajando.len());
        let nombres: Vec<&str> = leidos.iter().map(|l| l.fichero.nombre.as_str()).collect();
        assert_eq!(nombres, docs.map(|d| d.0));
        for l in &leidos {
            println!("{}: {:?}", l.fichero.nombre, l.resultado.as_ref().map(|e| (&e.que, e.avisos.len())));
        }
        let pagado = |l: &Leido| match &l.resultado {
            Ok(Entendido { apunte: Apunte::Gasto(g), .. }) => g.iter().map(|g| g.base.v() + g.cuota.0.unwrap_or(fmt::r2(g.base.v() * g.iva_tipo.v() / 100.0))).sum::<f64>(),
            x => panic!("{x:?}"),
        };
        assert!((pagado(&leidos[0]) - 35.0).abs() < 0.01 && (pagado(&leidos[1]) - 35.0).abs() < 0.01);
        assert!((pagado(&leidos[2]) - 79.84).abs() < 0.01);
        assert!(leidos[3].resultado.as_ref().unwrap_err().contains("no se ve texto"));
    }

    /// Con recibos de verdad (sin red, con el modelo; tarda un segundo cada uno):
    ///
    ///     RECIBOS=carpeta GESSHTOR_MODELO=modelo.gguf [NIF=…] cargo test recibos_de_verdad -- --ignored --nocapture
    ///
    /// Lee los PDF y las fotos de la carpeta y saca una tabla: cada uno, qué ha salido (un gasto, cuántos, una factura
    /// o por qué no) y los avisos; y al final, cuántos de cada. Lo leído, con los importes, va aparte (a stderr: el
    /// nombre, los apuntes en JSON y la moneda, separados por tabuladores).
    #[test]
    #[ignore]
    fn recibos_de_verdad() {
        let (Ok(dir), Ok(modelo)) = (std::env::var("RECIBOS"), std::env::var("GESSHTOR_MODELO")) else { return };
        let nif = std::env::var("NIF").unwrap_or_default();
        let lector = Lector::cargar(Path::new(&modelo)).unwrap();
        let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| tipo_de(p).is_some()).collect();
        v.sort();
        let (hoy, mut cuenta) = (fmt::hoy(), std::collections::BTreeMap::<String, usize>::new());
        println!("| Fichero | Sale | Avisos |\n|---|---|---|");
        for p in v {
            let nombre = p.file_name().unwrap().to_string_lossy().to_string();
            let (sale, avisos) = match leer(&p).map(|f| clasificar(&lector, f, &nif, &hoy).resultado) {
                Ok(Ok(e)) => {
                    let json = match &e.apunte {
                        Apunte::Gasto(g) => serde_json::to_string(g),
                        Apunte::Ingreso(f) => serde_json::to_string(f),
                    };
                    eprintln!("{nombre}\t{}\t{}", json.unwrap_or_default(), e.moneda.as_ref().map_or("EUR", |m| m.0.as_str()));
                    let sale = match &e.apunte {
                        Apunte::Gasto(g) if g.len() == 1 => "gasto".to_string(),
                        Apunte::Gasto(g) => format!("{} gastos", g.len()),
                        Apunte::Ingreso(_) => "factura emitida".to_string(),
                    };
                    (sale, e.avisos.iter().map(|a| a.split(':').next().unwrap_or(a).to_string()).collect::<Vec<_>>().join("; "))
                }
                Ok(Err(e)) | Err(e) => (format!("no: {}", e.split([':', '(']).next().unwrap_or(&e).trim()), String::new()),
            };
            *cuenta.entry(sale.clone()).or_default() += 1;
            println!("| {nombre} | {sale} | {avisos} |");
        }
        println!();
        for (k, n) in cuenta {
            println!("{n:>4}  {k}");
        }
    }
}
