//! El modelo que lee los recibos no va dentro del ejecutable (son cientos de MB): se baja de Hugging Face la primera
//! vez que hace falta y se guarda en la caché del equipo. Siempre la misma versión (un commit fijo del repositorio) y
//! comprobada con su huella: si no coincide, no se guarda.
//!
//! Dónde: en el Mac, `~/Library/Caches/gesshtor`; en Linux, `$XDG_CACHE_HOME/gesshtor` (o `~/.cache/gesshtor`); en
//! Windows, `%LOCALAPPDATA%\gesshtor`. Si se borra, se vuelve a bajar.
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Un modelo publicado: dónde está y cómo comprobar que es él.
pub struct Modelo {
    /// Con qué nombre se guarda (con su versión: uno nuevo no pisa al anterior).
    pub fichero: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
}

/// El modelo de ahora: Qwen3-0.6B ajustado con facturas (emitidas y recibidas) y tiques, en Q4_K_M.
pub const MODELO: Modelo = Modelo {
    fichero: "gesshtor-recibos-v2-qwen3-0.6b-Q4_K_M.gguf",
    url: "https://huggingface.co/alrevuelta/gesshtor-recibos-v2/resolve/c2d0b5cbfcef902cd88e2d85272c53920a245a4a/qwen3-0.6b-recibos-v2-Q4_K_M.gguf",
    sha256: "511a7f00beefc37440d304b7c79df86d1f52a67f5fec34c97ceaa07b25e04385",
    bytes: 396_700_736,
};

/// La carpeta de la caché de gesshtor en este equipo (sin crearla).
pub fn carpeta() -> Option<PathBuf> {
    let var = |v: &str| std::env::var_os(v).filter(|s| !s.is_empty()).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Caches"))
    } else if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache")))
    };
    base.map(|b| b.join("gesshtor"))
}

/// La ruta del modelo, ya bajado: si no está (o está a medias), lo baja ahora. `progreso(bajado, total)` se llama
/// mientras tanto (solo si hay que bajarlo).
pub fn asegurar(m: &Modelo, progreso: impl FnMut(u64, u64)) -> Result<PathBuf, String> {
    let dir = carpeta().ok_or("no se sabe dónde guardar el modelo (falta la carpeta de usuario)")?;
    let ruta = dir.join(m.fichero);
    // Solo se guarda tras comprobar su huella: si está y mide lo que debe, es él.
    if std::fs::metadata(&ruta).is_ok_and(|x| x.len() == m.bytes) {
        return Ok(ruta);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: no se puede crear ({e})", dir.display()))?;
    borrar_a_medias(&dir, m);
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .user_agent("gesshtor")
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .build()
        .into();
    let host = m.url.split('/').nth(2).unwrap_or(m.url);
    let r = agente.get(m.url).call().map_err(|e| format!("no se puede bajar el modelo de {host} ({e}): ¿hay conexión a internet?"))?;
    let cuerpo = r.into_body().into_with_config().limit(m.bytes + 1).reader();
    guardar(cuerpo, &ruta, m, progreso)?;
    borrar_anteriores(&dir, m);
    Ok(ruta)
}

/// Borra los modelos de versiones anteriores de la app (`gesshtor-recibos-….gguf`): ya no se usan y ocupan cientos de
/// MB. Solo cuando el de ahora ya está en su sitio.
fn borrar_anteriores(dir: &Path, m: &Modelo) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n != m.fichero && n.starts_with("gesshtor-recibos-") && n.ends_with(".gguf") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Borra lo que quedó a medias de otras veces (si se cerró la app mientras se bajaba): los `….parcial-N` de este
/// modelo que llevan más de una hora sin tocarse (uno más nuevo puede ser el de otra app que lo está bajando ahora).
fn borrar_a_medias(dir: &Path, m: &Modelo) {
    let prefijo = format!("{}.parcial-", Path::new(m.fichero).file_stem().unwrap_or_default().to_string_lossy());
    let viejo = |e: &std::fs::DirEntry| e.metadata().and_then(|x| x.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(3600)));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(&prefijo) && viejo(&e) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Copia lo que llega a un fichero aparte mientras calcula su huella; solo si coincide (y el tamaño), lo pone en su
/// sitio. Si no, lo borra: nunca queda un modelo a medias o distinto con el nombre bueno.
fn guardar(mut origen: impl Read, ruta: &Path, m: &Modelo, mut progreso: impl FnMut(u64, u64)) -> Result<(), String> {
    // Con el número del proceso: dos a la vez no escriben en el mismo fichero.
    let parcial = ruta.with_extension(format!("parcial-{}", std::process::id()));
    let r = (|| {
        let mut f = std::fs::File::create(&parcial).map_err(|e| format!("{}: no se puede crear ({e})", parcial.display()))?;
        let (mut huella, mut bajado, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
        loop {
            let n = origen.read(&mut buf).map_err(|e| format!("la descarga del modelo se ha cortado ({e})"))?;
            if n == 0 {
                break;
            }
            huella.update(&buf[..n]);
            f.write_all(&buf[..n]).map_err(|e| format!("{}: no se puede escribir ({e})", parcial.display()))?;
            bajado += n as u64;
            progreso(bajado, m.bytes);
        }
        f.sync_all().map_err(|e| format!("{}: no se puede escribir ({e})", parcial.display()))?;
        let hex: String = huella.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if bajado != m.bytes || hex != m.sha256 {
            return Err(format!("el modelo bajado no es el esperado ({bajado} bytes, huella {hex}): no se guarda"));
        }
        std::fs::rename(&parcial, ruta).map_err(|e| format!("{}: no se puede guardar ({e})", ruta.display()))
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&parcial);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modelo_de(datos: &[u8]) -> Modelo {
        let hex: String = Sha256::digest(datos).iter().map(|b| format!("{b:02x}")).collect();
        Modelo { fichero: "m.gguf", url: "", sha256: Box::leak(hex.into_boxed_str()), bytes: datos.len() as u64 }
    }

    /// Con la huella buena se guarda (y se ve el progreso); con otra, no queda nada: ni el modelo ni el fichero a
    /// medias.
    #[test]
    fn solo_guarda_si_coincide_la_huella() {
        let dir = std::env::temp_dir().join(format!("gesshtor-descarga-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("m.gguf");
        let datos = vec![7u8; 200_000];
        let m = modelo_de(&datos);
        let mut visto = 0;
        guardar(&datos[..], &ruta, &m, |b, t| {
            assert_eq!(t, 200_000);
            visto = b;
        })
        .unwrap();
        assert_eq!((std::fs::read(&ruta).unwrap(), visto), (datos.clone(), 200_000));

        std::fs::remove_file(&ruta).unwrap();
        let mut otros = datos.clone();
        otros[100] = 8;
        let e = guardar(&otros[..], &ruta, &m, |_, _| {}).unwrap_err();
        assert!(e.contains("no es el esperado"), "{e}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir(&dir).unwrap();
    }

    /// Al estrenar un modelo se borra el anterior; el de ahora y lo que no es un modelo de la app, no.
    #[test]
    fn borra_los_anteriores() {
        let dir = std::env::temp_dir().join(format!("gesshtor-anteriores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in [MODELO.fichero, "gesshtor-recibos-otro.gguf", "mio.gguf", "gesshtor-recibos.txt"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        borrar_anteriores(&dir, &MODELO);
        let mut quedan: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        quedan.sort();
        assert_eq!(quedan, [MODELO.fichero, "gesshtor-recibos.txt", "mio.gguf"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn el_modelo_de_ahora() {
        assert_eq!((MODELO.sha256.len(), MODELO.url.ends_with(".gguf")), (64, true));
        assert!(carpeta().is_some_and(|c| c.ends_with("gesshtor")));
    }
}
