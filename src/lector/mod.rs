//! Sacar los datos de un recibo (tipo, número, fecha, proveedor, NIF, IVA, total…) en el propio equipo, sin internet:
//! su texto (`ocr::texto`) pasa por el modelo ajustado (un GGUF: Qwen3-0.6B) y lo que contesta, por el
//! esquema v2 y el filtro que manda a revisión lo dudoso (`esquema`).
//!
//! - Motor: llama.cpp (crate `llama-cpp-2`), compilado dentro del ejecutable. En el Mac usa la GPU (Metal); en Linux y
//!   Windows, la CPU.
//! - El modelo no va dentro (son cientos de MB): se baja la primera vez (`descarga`) o se dice dónde está.
//! - Todo como en el entrenamiento y en la prueba de Rust del paquete del modelo: la misma instrucción, el texto hasta
//!   6.000 caracteres, sin BOS y la palabra más probable cada vez (sin azar) hasta `<|im_end|>`, 512 como mucho.

// Copiado tal cual de la prueba de Rust del paquete del modelo (comprobado igual que Python en 49.776 respuestas): sin
// tocarlo, para poder compararlo con el original.
#[allow(clippy::unnecessary_map_or, clippy::collapsible_if, clippy::get_first, clippy::redundant_guards, clippy::regex_creation_in_loops)]
mod esquema;
pub mod descarga;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use serde_json::Value;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

const INSTRUCCION: &str = "Extrae los datos del gasto en JSON.";
/// Lo que se le pasa del texto, como mucho (como al entrenar).
const MAX_CARACTERES: usize = 6000;
/// Lo que cabe en la memoria del modelo (pregunta y respuesta), en tokens, como poco: si el documento pide más (el
/// chino gasta más tokens por letra), se agranda.
const CONTEXTO: u32 = 4096;
/// Lo más largo que puede contestar, en tokens (las respuestas rondan los 130-220).
const MAX_RESPUESTA: usize = 512;

/// El modelo, cargado (unos segundos la primera vez): se carga una vez y sirve para todos los recibos.
pub struct Lector {
    modelo: LlamaModel,
}

/// llama.cpp se arranca una vez por proceso, callado: escribe mucho en la salida de errores (también la GPU, al
/// arrancar), y eso estropearía la pantalla.
fn backend() -> Result<&'static LlamaBackend, String> {
    static B: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    B.get_or_init(|| {
        llama_cpp_2::send_logs_to_tracing(llama_cpp_2::LogOptions::default().with_logs_enabled(false));
        LlamaBackend::init().map_err(|e| format!("no se puede arrancar llama.cpp ({e})"))
    })
    .as_ref()
    .map_err(String::clone)
}

impl Lector {
    /// Carga el modelo (un .gguf), entero en la GPU si la hay.
    pub fn cargar(ruta: &Path) -> Result<Lector, String> {
        if !ruta.is_file() {
            return Err(format!("{}: no existe el modelo", ruta.display()));
        }
        let params = LlamaModelParams::default().with_n_gpu_layers(999);
        let modelo = LlamaModel::load_from_file(backend()?, ruta, &params)
            .map_err(|e| format!("{}: no se puede cargar el modelo ({e})", ruta.display()))?;
        Ok(Lector { modelo })
    }

    /// Los datos de un recibo a partir de su texto: `{"campos": esquema v2, "aceptado", "motivo", "modelo": lo que ha
    /// contestado}`. Si `aceptado` es falso, hay que revisarlo a mano (`motivo` dice por qué).
    pub fn datos(&self, texto: &str) -> Result<Value, String> {
        let texto: String = texto.chars().take(MAX_CARACTERES).collect();
        let respuesta = self.contestar(&format!("<|im_start|>user\n{INSTRUCCION}\n{texto}<|im_end|>\n<|im_start|>assistant\n"))?;
        let mut r = esquema::procesa(&respuesta, &texto);
        r["modelo"] = Value::String(respuesta);
        Ok(r)
    }

    /// Lo que contesta el modelo: la palabra más probable cada vez, hasta que termina.
    fn contestar(&self, pregunta: &str) -> Result<String, String> {
        let fallo = |e: &dyn std::fmt::Display| format!("el modelo ha fallado ({e})");
        let vocab = self.modelo.vocab();
        let tokens = vocab.tokenize(pregunta.as_bytes(), false, true);
        // La pregunta va entera de una vez y, con la respuesta, tiene que caber (si no, llama.cpp podría abortar). No
        // crece sin fin: el texto va cortado a `MAX_CARACTERES`.
        let contexto = CONTEXTO.max((tokens.len() + MAX_RESPUESTA) as u32);
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(contexto))
            .with_n_batch(contexto)
            .with_n_threads(hilos())
            .with_n_threads_batch(hilos());
        let mut ctx = self.modelo.new_context(backend()?, params).map_err(|e| fallo(&e))?;
        let mut lote = LlamaBatch::new(contexto as usize, 1);
        let ultimo = tokens.len() as i32 - 1;
        for (i, t) in (0_i32..).zip(&tokens) {
            lote.add(*t, i, &[0], i == ultimo).map_err(|e| fallo(&e))?;
        }
        ctx.decode(&mut lote).map_err(|e| fallo(&e))?;
        let mut muestreo = LlamaSampler::greedy();
        let mut salida = Vec::<u8>::new();
        let inicio = tokens.len() as i32;
        for n in inicio..inicio + MAX_RESPUESTA as i32 {
            let t = muestreo.sample(&ctx, lote.n_tokens() - 1);
            muestreo.accept(t);
            if vocab.is_eog(t) {
                break;
            }
            salida.extend_from_slice(&vocab.token_to_piece(t, false, None));
            if String::from_utf8_lossy(&salida).contains("<|im_end|>") {
                break;
            }
            lote.clear();
            lote.add(t, n, &[0], true).map_err(|e| fallo(&e))?;
            ctx.decode(&mut lote).map_err(|e| fallo(&e))?;
        }
        Ok(String::from_utf8_lossy(&salida).replace("<|im_end|>", "").trim().to_string())
    }
}

/// Hilos para la CPU: los núcleos de verdad (en x86 cada uno suele contar como dos), hasta 8.
fn hilos() -> i32 {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let n = if cfg!(target_arch = "x86_64") { n / 2 } else { n };
    n.clamp(1, 8) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que contestó el modelo en algunos recibos de prueba (inventados), con su texto: el esquema y el filtro dan lo
    /// mismo que el original del paquete del modelo, el comprobado con Python (`pruebas/lector/esquema.jsonl`).
    #[test]
    fn esquema_como_en_python() {
        let casos = include_str!("../../pruebas/lector/esquema.jsonl");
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

    /// Con el modelo de verdad (no está en el repositorio): `GESSHTOR_MODELO=ruta.gguf cargo test -- --ignored lector`.
    /// Lee la factura de prueba (dos tipos de IVA). Un texto enorme sin sentido (cada cifra es un token) no rompe el
    /// programa ni se da por bueno; y lo que no es una factura ni un tique, lo dice.
    #[test]
    #[ignore]
    fn lee_una_factura() {
        let modelo = std::env::var("GESSHTOR_MODELO").expect("falta GESSHTOR_MODELO");
        let lector = Lector::cargar(Path::new(&modelo)).unwrap();
        let texto = crate::ocr::texto(include_bytes!("../../pruebas/ocr/factura.pdf")).unwrap();
        let r = lector.datos(&texto).unwrap();
        assert_eq!(r["campos"]["proveedor_nif"], "A46463303", "{r}");
        assert_eq!(r["campos"]["iva"][1]["cuota"], 9.58, "{r}");
        assert_eq!(r["campos"]["total"], 79.84, "{r}");
        assert_eq!(r["aceptado"], true, "{r}");
        assert_eq!(lector.datos(&"1234567890".repeat(600)).unwrap()["aceptado"], false);
        let r = lector.datos("Lista de la compra\n2 kg de tomates\n1 barra de pan\nLlamar a Marta a las 18:30").unwrap();
        assert_eq!(r["motivo"], "no_es_factura", "{r}");
    }
}
