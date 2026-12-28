//! gesshtor: tus impuestos en la terminal.
//!
//!     gesshtor --certificado RUTA [carpeta] [--sincronizar] [--todo]
//!     gesshtor json FICHERO.pdf [AAAA_PP_MMM] | gesshtor json tgss [carpeta | --certificado RUTA]
//!     gesshtor json texto RECIBO | gesshtor json gasto RECIBO [MODELO.gguf]
//!
//! Sin certificado no se abre: con él (un .p12 / .pfx) se sabe quién eres y se trae lo último de Hacienda y la
//! Seguridad Social (solo consulta). La carpeta es la de una persona (con datos.json) o una con varias personas en
//! subcarpetas: se abre la del NIF del certificado. `json`, para ver lo que entiende la app.
use gesshtor::red::certificado::{Certificado, CLAVE_EN_EL_ENTORNO};
use gesshtor::sincronizar;
use gesshtor::{clasificar, dominio::almacen, dominio::fmt, dominio::Datos, hacienda::lectura, tui};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const AYUDA: &str = "Uso: gesshtor --certificado RUTA [carpeta] [--sincronizar] [--todo]

  --certificado    Tu certificado digital (.p12 / .pfx): sin él no se abre. Pide la
                   contraseña (o la toma de $PANEL_CLAVE_CERTIFICADO) y trae lo último de
                   Hacienda y la Seguridad Social: solo consulta, nunca presenta nada.
  carpeta          Dónde están tus datos: la de una persona (con datos.json) o una con
                   varias en subcarpetas; se abre la del NIF del certificado (o se crea).
                   Por defecto: $PANEL_DATOS o ./mock.
  --sincronizar    Solo trae lo último y lo guarda, sin abrir la app (y dice qué ha traído).
  --todo           Vuelve a consultar todos los años, no solo los dos últimos.
  -V, --version    La versión y el commit del que sale este ejecutable.

Uso: gesshtor json FICHERO.pdf [AAAA_PP_MMM] | gesshtor json tgss [carpeta | --certificado RUTA]
     gesshtor json texto RECIBO | gesshtor json gasto RECIBO [MODELO.gguf]

  json FICHERO.pdf   Lo que lee la app de un PDF de Hacienda, en JSON: lo mismo que guardaría
                      en fuentes/. No guarda nada. De qué es lo dice su nombre, como en
                      justificantes/ (2025_1T_303_CSV.pdf); si se llama de otra forma, dilo
                      detrás: gesshtor json renta.pdf 2025_0A_100. Si no lo entiende, sale
                      con el código 2 y escribe aparte el informe del fallo, para copiarlo.
  json tgss [carpeta] Lo de la Seguridad Social guardado en la carpeta (fuentes/tgss.json), sin
                      certificado: lo que se trajo la última vez.
  json tgss --certificado RUTA
                      Lo trae ahora de la Seguridad Social con tu certificado (tus datos de
                      autónomo y tus nóminas de los últimos meses) y lo enseña, sin guardarlo.
  json texto RECIBO   El texto de un recibo, por filas, leído en este equipo, sin internet, y lo
                      que ha tardado (ms). De un PDF, el texto que lleva dentro (los escaneados,
                      solo una imagen, todavía no); de una foto o captura (JPG, PNG, GIF o
                      WebP), con OCR.
  json gasto RECIBO [MODELO.gguf]
                      Los datos de un recibo (tipo, número, fecha, proveedor, NIF, IVA,
                      total…), sacados de su texto en este equipo con el modelo ajustado, sin
                      mandar el recibo a ningún sitio. Si «aceptado» es false, hay que
                      revisarlo a mano («motivo» dice por qué). Y lo que ha tardado cada paso
                      (ms). El modelo (397 MB) se baja de Hugging Face la primera vez y se
                      guarda en la caché del equipo; o dile cuál usar.";

/// El aviso que se acepta antes de usar la app (la primera vez; ver `al_empezar`).
const AVISO: &str = "AVISO IMPORTANTE

gesshtor es un proyecto personal y gratuito, sin relación con la Agencia Tributaria ni con la
Seguridad Social. Lo que muestra y calcula es orientativo, puede tener errores y no es
asesoramiento fiscal, laboral ni legal. Se ofrece tal cual, sin garantía de ningún tipo: sus
autores no responden de ningún daño, sanción, recargo o perjuicio que se derive de su uso.
Comprueba siempre los datos oficiales antes de presentar o pagar nada. Lo usas bajo tu
exclusiva responsabilidad.";

/// Lo que se pregunta si tienes Claude Code (una vez; ver `al_empezar`).
const PREGUNTA_CLAUDE: &str = "Tienes Claude Code. ¿Quieres usarlo para que la app lea los documentos que arrastres
(nóminas, facturas, tiques)? Cada uno se manda a Anthropic para entenderlo; si no, no se
manda nada. (s/N): ";

/// Lo que se recuerda en la carpeta de datos, en `gesshtor.json`: cuándo se aceptó el aviso y si se quiere usar
/// Claude Code.
#[derive(serde::Serialize, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
struct Preferencias {
    /// Cuándo se aceptó el aviso («2026-12-02»); vacío, aún no.
    aviso: String,
    /// Con Claude Code: si se quiere que lea lo que arrastras (None: aún no se ha preguntado).
    #[serde(skip_serializing_if = "Option::is_none")]
    claude: Option<bool>,
}

const PREFERENCIAS: &str = "gesshtor.json";

impl Preferencias {
    fn de(dir: &Path) -> Preferencias {
        std::fs::read_to_string(dir.join(PREFERENCIAS)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn guardar(&self, dir: &Path) {
        let r = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(PREFERENCIAS), serde_json::to_string_pretty(self).unwrap_or_default()));
        if let Err(e) = r {
            eprintln!("No se ha podido guardar {}: {e}", dir.join(PREFERENCIAS).display());
        }
    }
}

/// «s», «sí», «si», «y», «yes» (en mayúsculas o no) es que sí; lo demás, también vacío, que no.
fn es_si(t: &str) -> bool {
    matches!(t.trim().to_lowercase().as_str(), "s" | "si" | "sí" | "y" | "yes")
}

fn preguntar(texto: &str) -> bool {
    eprint!("{texto}");
    let _ = std::io::stderr().flush();
    let mut l = String::new();
    std::io::stdin().read_line(&mut l).is_ok() && es_si(&l)
}

/// Antes de pedir la contraseña: el aviso (la primera vez, para aceptarlo; sin terminal, solo se enseña) y, si
/// tienes Claude Code y no lo has dicho ya (ni con `PANEL_CLASIFICAR`), si quieres usarlo (`con_ventana`: solo si se
/// abre la app, que es donde se arrastra). Lo elegido se recuerda en la carpeta de datos.
fn al_empezar(dir: &Path, con_ventana: bool) {
    let mut p = Preferencias::de(dir);
    let interactivo = std::io::stdin().is_terminal();
    if p.aviso.is_empty() {
        eprintln!("\n{AVISO}\n");
        if interactivo {
            if !preguntar("¿Lo aceptas? Escribe «s» y pulsa Enter: ") {
                salir_con("Sin aceptar el aviso, la app no se abre.");
            }
            p.aviso = fmt::hoy();
            p.guardar(dir);
        }
    }
    if con_ventana && interactivo && p.claude.is_none() && std::env::var_os(clasificar::VARIABLE).is_none() && clasificar::claude_instalado() {
        eprintln!();
        p.claude = Some(preguntar(PREGUNTA_CLAUDE));
        p.guardar(dir);
    }
    if let Some(si) = p.claude {
        clasificar::elegir_claude(si);
    }
}

struct Opciones {
    dir: PathBuf,
    certificado: Option<PathBuf>,
    sincronizar: bool,
    todo: bool,
}

fn opciones() -> Result<Opciones, String> {
    let mut o = Opciones { dir: PathBuf::new(), certificado: None, sincronizar: false, todo: false };
    let mut dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" | "--ayuda" => {
                println!("{AYUDA}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("gesshtor {}", gesshtor::VERSION);
                std::process::exit(0);
            }
            "--certificado" | "-c" => o.certificado = Some(PathBuf::from(args.next().ok_or("Falta la ruta del certificado tras --certificado.")?)),
            "--sincronizar" => o.sincronizar = true,
            "--todo" => o.todo = true,
            x if x.starts_with('-') => return Err(format!("No conozco la opción {x}.\n\n{AYUDA}")),
            x => dir = Some(PathBuf::from(x)),
        }
    }
    o.dir = dir.or_else(|| std::env::var_os("PANEL_DATOS").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("mock"));
    if o.certificado.is_none() {
        return Err(format!("Hace falta tu certificado digital: gesshtor --certificado <tu .p12>.\n\n{AYUDA}"));
    }
    Ok(o)
}

/// Abre el certificado: la contraseña de $PANEL_CLAVE_CERTIFICADO (que se quita del entorno nada más leerla: así no
/// la hereda ningún programa que lance la app) o, si no, se pregunta (sin que se vea), hasta tres veces.
fn abrir_certificado(ruta: &Path) -> Result<Certificado, String> {
    if let Some(clave) = std::env::var_os(CLAVE_EN_EL_ENTORNO) {
        // SAFETY: se llama al empezar, antes de que la app arranque ningún otro hilo.
        unsafe { std::env::remove_var(CLAVE_EN_EL_ENTORNO) };
        return Certificado::abrir(ruta, &clave.to_string_lossy());
    }
    let mut ultimo = String::new();
    for _ in 0..3 {
        let clave = rpassword::prompt_password(format!("Contraseña de {}: ", ruta.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
            .map_err(|e| format!("No se puede leer la contraseña: {e}"))?;
        match Certificado::abrir(ruta, &clave) {
            Ok(c) => return Ok(c),
            Err(e) if e.contains("contraseña") => {
                eprintln!("{e}");
                ultimo = e;
            }
            Err(e) => return Err(e),
        }
    }
    Err(ultimo)
}

fn salir_con(e: &str) -> ! {
    eprintln!("{e}");
    std::process::exit(1);
}

/// La ruta del modelo que lee los recibos: si aún no está en el equipo, lo baja ahora (la primera vez), contando por
/// la salida de errores cuánto lleva (la salida es para el JSON).
fn modelo_bajado() -> Result<PathBuf, String> {
    use gesshtor::lector::descarga::{asegurar, MODELO};
    let terminal = std::io::stderr().is_terminal();
    let mut ultimo = None;
    let ruta = asegurar(&MODELO, |bajado, total| {
        let pc = bajado * 100 / total.max(1);
        if ultimo.is_none() {
            eprintln!("Bajando el modelo que lee los recibos ({} MB, solo esta vez)…", (total + 500_000) / 1_000_000);
        }
        if terminal && ultimo != Some(pc) {
            eprint!("\r  {pc} %");
        }
        ultimo = Some(pc);
    })
    .map_err(|e| format!("{e}."))?;
    if ultimo.is_some() {
        eprintln!("{}Guardado en {}.", if terminal { "\r" } else { "" }, ruta.display());
    }
    Ok(ruta)
}

/// `gesshtor json …`: el JSON de lo que lee la app de un PDF (sin guardarlo), el de la Seguridad Social (el guardado
/// o, con el certificado, el de ahora), el texto de un recibo o sus datos con el modelo, para ver qué entiende. Sin
/// certificado no sale a la red, salvo para bajar el modelo la primera vez. ¿Ha salido bien? (un PDF que no se
/// entiende, no)
fn json(args: &[String]) -> Result<bool, String> {
    let mut salida = std::io::stdout();
    match args {
        [t, c, ruta] if t == "tgss" && c == "--certificado" => {
            let cert = abrir_certificado(Path::new(ruta))?;
            let nombres = [cert.nombre_completo(), cert.saludo()];
            let nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
            let informe = |e: gesshtor::dominio::fallo::Error| gesshtor::dominio::fallo::informes([&e], &nombres);
            eprintln!("Trayendo lo de la Seguridad Social con el certificado de {}…", cert.saludo());
            let ss = gesshtor::tgss::SeguridadSocial::entrar(&cert).map_err(informe)?;
            let (mut t, fallo) = ss.autonomo().map_err(informe)?;
            if let Some(e) = fallo {
                eprintln!("{}", informe(e));
            }
            let meses = gesshtor::tgss::meses_a_consultar(&Datos::default(), &gesshtor::tgss::ahora());
            let (m, _) = ss.nominas(&meses).map_err(informe)?;
            t.nomina.meses = m;
            writeln!(salida, "{}", serde_json::to_string_pretty(&t).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            Ok(true)
        }
        [t, resto @ ..] if t == "tgss" && resto.len() <= 1 => {
            let dir = resto.first().map(PathBuf::from).or_else(|| std::env::var_os("PANEL_DATOS").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("mock"));
            let personas = almacen::perfiles(&dir);
            let [p] = personas.as_slice() else {
                let cuales: Vec<String> = personas.iter().map(|p| p.display().to_string()).collect();
                return Err(match cuales.is_empty() {
                    true => format!("En {} no hay datos de nadie (datos.json).", dir.display()),
                    false => format!("En {} hay varias personas; di la carpeta de una: {}", dir.display(), cuales.join(", ")),
                });
            };
            let ruta = almacen::ruta_fuentes(p).join("tgss.json");
            let txt = std::fs::read_to_string(&ruta).map_err(|_| format!("No hay {}: se crea al traer lo de la Seguridad Social con tu certificado (o al abrir con la app una carpeta de antes).", ruta.display()))?;
            writeln!(salida, "{}", txt.trim_end()).map_err(|e| e.to_string())?;
            Ok(true)
        }
        [t, recibo] if t == "texto" => {
            let bytes = std::fs::read(recibo).map_err(|e| format!("{recibo}: no se puede leer ({e})."))?;
            let t0 = std::time::Instant::now();
            let texto = gesshtor::ocr::texto(&bytes).map_err(|e| format!("{recibo}: {e}."))?;
            let j = serde_json::json!({ "texto": texto, "ms": t0.elapsed().as_millis() as u64 });
            writeln!(salida, "{}", serde_json::to_string_pretty(&j).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            Ok(true)
        }
        [g, recibo, modelo @ ..] if g == "gasto" && modelo.len() <= 1 => {
            let bytes = std::fs::read(recibo).map_err(|e| format!("{recibo}: no se puede leer ({e})."))?;
            let modelo = match modelo.first() {
                Some(m) => PathBuf::from(m),
                None => modelo_bajado()?,
            };
            let ms = |t: std::time::Instant| t.elapsed().as_millis() as u64;
            let t = std::time::Instant::now();
            let texto = gesshtor::ocr::texto(&bytes).map_err(|e| format!("{recibo}: {e}."))?;
            let (ms_texto, t) = (ms(t), std::time::Instant::now());
            let lector = gesshtor::lector::Lector::cargar(&modelo).map_err(|e| format!("{e}."))?;
            let (ms_cargar, t) = (ms(t), std::time::Instant::now());
            let mut j = lector.datos(&texto).map_err(|e| format!("{recibo}: {e}."))?;
            j["ms"] = serde_json::json!({ "texto": ms_texto, "cargar_modelo": ms_cargar, "modelo": ms(t) });
            writeln!(salida, "{}", serde_json::to_string_pretty(&j).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            Ok(true)
        }
        [pdf, como @ ..] if pdf.to_lowercase().ends_with(".pdf") && como.len() <= 1 => {
            let f = lectura::leer_fichero(Path::new(pdf), como.first().map(String::as_str))?;
            writeln!(salida, "{}", serde_json::to_string_pretty(&f).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            // Si no se entiende, el informe para copiar, aparte (en la salida de errores), con los nombres de la persona
            // tapados si el PDF está en su carpeta (en justificantes/).
            if let Some(e) = &f.error {
                let carpeta = Path::new(pdf).parent().filter(|p| p.ends_with("justificantes")).and_then(Path::parent);
                let perfil = carpeta.and_then(|c| almacen::cargar(c).ok()).map(|d| d.perfil).unwrap_or_default();
                let nombres = [perfil.nombre.as_str(), perfil.nombre_pila.as_str(), perfil.apellidos.as_str()];
                eprintln!("{}", gesshtor::dominio::fallo::informes([e], &nombres));
            }
            Ok(f.error.is_none())
        }
        _ => Err(format!("¿De qué quieres el JSON?\n\n{AYUDA}")),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "json") {
        let bien = json(&args[1..]).unwrap_or_else(|e| salir_con(&e));
        std::process::exit(if bien { 0 } else { 2 });
    }
    let o = opciones().unwrap_or_else(|e| salir_con(&e));
    al_empezar(&o.dir, !o.sincronizar);
    let ruta = o.certificado.as_ref().expect("comprobado en opciones()");
    let cert = abrir_certificado(ruta).unwrap_or_else(|e| salir_con(&e));
    let dir = sincronizar::carpeta_de(&o.dir, &cert).unwrap_or_else(|e| salir_con(&e));
    let mut ctx = tui::Ctx::abrir(&dir).unwrap_or_else(|e| salir_con(&format!("No puedo abrir {}: {e}", dir.display())));
    if cert.dias_para_caducar() < 0 {
        eprintln!("Ojo: tu certificado caducó el {}. Hacienda y la Seguridad Social no lo aceptarán.", cert.caduca);
    }
    if sincronizar::perfil_desde(&mut ctx.datos, &cert) {
        ctx.guardar();
    }
    if o.sincronizar {
        sin_ventana(&mut ctx, &cert, o.todo);
        return;
    }
    let mut app = tui::App::new(ctx);
    app.leer_en_segundo_plano();
    app.ctx.certificado = Some(Arc::new(cert));
    app.sincronizar(o.todo);
    let terminal = ratatui::init();
    let r = tui::ejecutar(terminal, app);
    ratatui::restore();
    if let Err(e) = r {
        salir_con(&e.to_string());
    }
}

/// `--sincronizar`: trae lo último, lo guarda y lee los PDF nuevos, diciendo por dónde va (sin datos personales).
fn sin_ventana(ctx: &mut tui::Ctx, cert: &Certificado, todo: bool) {
    eprintln!("Trayendo lo último con el certificado de {} (caduca el {})…", cert.saludo(), cert.caduca);
    // Por dónde va, siempre en la misma línea (cortada al ancho de la terminal).
    let ancho = ratatui::crossterm::terminal::size().map_or(100, |(w, _)| usize::from(w)).saturating_sub(3);
    let mut r = sincronizar::sincronizar(&ctx.dir, &ctx.datos, cert, todo, &mut |p| eprint!("\r\x1b[2K  {}", p.chars().take(ancho).collect::<String>()));
    eprintln!();
    sincronizar::aplicar(&ctx.dir, &mut ctx.datos, &mut r);
    if !ctx.guardar() {
        salir_con("No se ha podido guardar datos.json.");
    }
    let l = lectura::leer_todo(&ctx.dir, &mut |h, t| eprint!("\r  Leyendo los PDF: {h} de {t}   "));
    eprintln!();
    eprintln!("Hecho: {}. PDF leídos: {} Rentas y {} declaraciones.", r.resumen(), l.rentas.len(), l.formularios.len());
    for e in &r.errores {
        eprintln!("  No se ha podido: {e}");
    }
    if !r.errores.is_empty() {
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que cuenta como «sí» (y vacío, que no) y lo que se recuerda: se guarda y se vuelve a leer igual; sin el
    /// fichero, nada aceptado ni elegido.
    #[test]
    fn preferencias_y_respuestas() {
        assert!(es_si("s\n") && es_si(" Sí ") && es_si("YES") && !es_si("") && !es_si("n") && !es_si("no"));
        let dir = std::env::temp_dir().join(format!("gesshtor-pref-{}", gesshtor::dominio::uid()));
        assert_eq!(Preferencias::de(&dir), Preferencias::default());
        let p = Preferencias { aviso: "2026-12-02".into(), claude: Some(false) };
        p.guardar(&dir);
        assert_eq!(Preferencias::de(&dir), p);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// La contraseña de `$PANEL_CLAVE_CERTIFICADO` se quita del entorno de la app nada más usarla (aunque el
    /// certificado no se abra): así no la hereda ningún programa que lance la app.
    #[test]
    fn la_clave_no_se_queda_en_el_entorno() {
        const CLAVE: &str = gesshtor::red::certificado::CLAVE_EN_EL_ENTORNO;
        // SAFETY: es la única prueba de este ejecutable que toca el entorno.
        unsafe { std::env::set_var(CLAVE, "inventada") };
        assert!(abrir_certificado(Path::new("no-existe-gesshtor.p12")).is_err());
        assert!(std::env::var_os(CLAVE).is_none());
    }
}
