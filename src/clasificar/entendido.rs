//! Lo que saca el modelo de un recibo no es de fiar: se comprueba (fechas que existen y no son futuras, importes que
//! cuadran, tipos de IVA y de retención que existen) y, si algo falla, no se apunta nada y se dice por qué. Si está
//! bien, se pasa a lo que ya tiene la app: un `Gasto` por cada tipo de IVA (con sus categorías y lo deducible por
//! defecto de `dominio::gasto`) o, si el recibo lo emitiste tú (el NIF de quien lo emite es el tuyo), una `Factura`
//! emitida. Lo que la app no sabe apuntar (rectificativas, DUA, recargo de equivalencia…) se dice, para hacerlo a mano.
//!
//! Lo fiscal lo decide la app, no el modelo, con lo que se ve en el documento:
//! - Qué IVA es (art. 90.Uno y 91 de la Ley 37/1992, del IVA, LIVA): el general del 21 %; el 10 % (transporte de
//!   viajeros, hostelería y restaurantes: art. 91.Uno.2, 1.º y 2.º); el 4 % (libros y periódicos: art. 91.Dos.1.2.º);
//!   y sin IVA, lo exento (sanidad, enseñanza, seguros, operaciones financieras: art. 20.Uno, 2.º, 3.º, 9.º, 16.º y
//!   18.º) y lo no sujeto. Con varios tipos, un gasto por tipo: el 390 los separa.
//! - De dónde viene un gasto (`Gasto::origen`): con IVA español, «es»; sin IVA, de una empresa de otro país de la UE,
//!   «ue» (adquisición intracomunitaria, art. 13 y 85 LIVA, o servicio con inversión del sujeto pasivo); de fuera de
//!   la UE, «extra» (servicios de una empresa no establecida: art. 69.Uno.1.º y 84.Uno.2.º a) LIVA). En esos dos, el
//!   IVA lo autoliquidas tú (al tipo de la categoría). Con IVA de otro país, no se deduce aquí: cuenta entero.
//! - Si su IVA se deduce: hace falta la factura (art. 97.Uno.1.º LIVA) con tu NIF y tu domicilio y la cuota aparte
//!   (art. 6.1 y 7.2 del Reglamento de facturación, RD 1619/2012). Un tique sin tu NIF o con el IVA incluido sin
//!   desglosar: `iva_no_ded`. Lo demás (restaurantes, art. 96.Uno.6.º LIVA; el 50 % de los vehículos, art.
//!   95.Tres.2.ª) ya lo hacen las categorías con su % deducible por defecto.
//! - Una factura emitida: con IVA, «nacional»; sin IVA, a una empresa de la UE, «ue»; a un cliente de fuera, «extra»;
//!   a alguien de España sin IVA, «exenta». El país del cliente sale de su NIF o, si es de fuera de la UE, de su
//!   dirección; si no se sabe y no lleva IVA, no se sabe qué operación es y no se apunta. La retención de IRPF, la que diga: el 15 % o el 7 % los primeros años (art. 101.5.a) de la Ley 35/2006 y
//!   art. 95.1 del RD 439/2007).
//! - En otra moneda: se pide el importe en euros antes de guardar. Para el IVA cuenta el cambio vendedor del Banco
//!   de España del día del devengo (art. 79.Once LIVA); lo que cobra el banco se le parece, y se puede afinar después.
use crate::dominio::fmt::{self, r2};
use crate::dominio::gasto::{cat_de, CATS};
use crate::dominio::{uid, Cliente, Datos, Factura, Gasto, Linea, Num, PRIMER_ANIO};
use crate::hacienda::modelo_303::TipoIva;
use serde_json::Value;

/// Un documento entendido y comprobado, listo para apuntar.
#[derive(Debug, Clone)]
pub struct Entendido {
    pub apunte: Apunte,
    /// Qué es: «factura» o «tique».
    pub que: String,
    /// Si no está en euros: (moneda, total en esa moneda). Antes de guardarlo hay que poner los euros (`en_euros`).
    pub moneda: Option<(String, f64)>,
    /// Lo que conviene saber (que el IVA no se deduce, que la factura queda en borrador…).
    pub avisos: Vec<String>,
}

/// Un gasto o una factura emitida, como los guarda la app. (Hay pocos a la vez: no hace falta meterlos en una caja
/// para que ocupen menos.)
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Apunte {
    /// Un gasto por cada tipo de IVA del documento (casi siempre, uno), todos del mismo documento: se guardan juntos.
    Gasto(Vec<Gasto>),
    Ingreso(Factura),
}

/* ================= lo que saca el modelo ================= */

/// Un campo de texto de lo que ha sacado el modelo (vacío si no está).
fn texto(c: &Value, k: &str) -> String {
    match &c[k] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// Un importe de lo que ha sacado el modelo (None si no está).
fn numero(v: &Value, k: &str) -> Option<f64> {
    v[k].as_f64()
}

/// El impuesto de Canarias (IGIC) o el de Ceuta y Melilla (IPSI), si es el que lleva: allí no se aplica el IVA (art. 3
/// LIVA).
fn no_es_iva(c: &Value) -> Option<&str> {
    c["impuesto"].as_str().filter(|x| ["IGIC", "IPSI"].contains(x))
}

/// Una línea de IVA del documento: su tipo, su base y su cuota, lo que se vea.
#[derive(Debug, Clone, Copy)]
struct Iva {
    tipo: Option<f64>,
    base: Option<f64>,
    cuota: Option<f64>,
}

impl Iva {
    /// ¿Lleva IVA? (un tipo o una cuota de más de 0)
    fn con_iva(&self) -> bool {
        self.tipo.is_some_and(|t| t > 0.0) || self.cuota.is_some_and(|q| q > 0.0)
    }
}

/// Las líneas de IVA, con los importes comprobados.
fn ivas(c: &Value) -> Result<Vec<Iva>, String> {
    let mut v = Vec::new();
    for x in c["iva"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let opcion = |k: &str, que: &str| numero(x, k).map(|n| importe(n, que)).transpose();
        v.push(Iva { tipo: opcion("tipo", "El tipo de IVA")?, base: opcion("base", "La base")?, cuota: opcion("cuota", "El IVA")? });
    }
    Ok(v)
}

/// La retención de IRPF del documento: (tipo, importe); sin retención, ceros.
fn retencion(c: &Value) -> Result<(f64, f64), String> {
    let r = &c["retencion"];
    Ok((importe(numero(r, "tipo").unwrap_or(0.0), "La retención")?, importe(numero(r, "importe").unwrap_or(0.0), "La retención")?))
}

/// Lo que dice el filtro del lector (`motivo`), en palabras.
fn motivo_en_llano(m: &str) -> String {
    match m {
        "nif" => "un NIF no es válido".into(),
        "cuentas_iva" => "las cuentas del IVA no cuadran".into(),
        m => match m.strip_prefix("no_en_ocr:") {
            Some(k) => {
                let que = match k {
                    "p" => "el proveedor",
                    "pn" => "su NIF",
                    "n" => "el número",
                    "tot" => "el total",
                    "f" => "la fecha",
                    "cnif" => "el NIF del cliente",
                    _ => "un dato",
                };
                format!("{que} no sale tal cual en el documento")
            }
            None => m.to_string(),
        },
    }
}

/// Lo que ha sacado el modelo de un recibo (lo de `lector::Lector::datos`: `campos`, `aceptado` y `motivo`),
/// comprobado y pasado a lo que guarda la app. `nif` es el tuyo: si es el de quien emite el documento, es una
/// factura tuya (un ingreso); si no, un gasto. `hoy`, la fecha de hoy.
pub fn de_recibo(v: &Value, nif: &str, hoy: &str) -> Result<Entendido, String> {
    let motivo = v["motivo"].as_str().unwrap_or("json");
    let c = &v["campos"];
    match motivo {
        "json" => return Err("El modelo no ha sabido leerlo: no se apunta.".into()),
        "no_es_factura" => return Err("No es una factura ni un tique: no se apunta.".into()),
        "faltan" => return Err("No parece un recibo: no se ve quién lo emite, la fecha o el total.".into()),
        _ => {}
    }
    let que = match texto(c, "tipo").as_str() {
        "rectificativa" => return Err("Es una factura rectificativa: apúntala a mano.".into()),
        "dua" => return Err("Es un DUA (lo de una importación): apúntalo a mano.".into()),
        t @ ("factura" | "tique") => t.to_string(),
        _ => "documento".to_string(),
    };
    if c["recargo"].as_array().is_some_and(|a| !a.is_empty()) {
        return Err("Lleva recargo de equivalencia: apúntalo a mano.".into());
    }
    let emitida = es_mio(&texto(c, "proveedor_nif"), nif);
    let mut e = if emitida { ingreso(c, hoy)? } else { gasto(c, nif, hoy)? };
    e.que = que;
    if motivo != "ok" {
        e.avisos.insert(0, format!("Revísalo bien: {}.", motivo_en_llano(motivo)));
    }
    Ok(e)
}

/* ================= comprobaciones ================= */

/// Dos importes son el mismo si no se diferencian en más de 5 céntimos (lo que se va al redondear línea a línea).
fn cuadra(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.05
}

/// Un importe que puede ser: sin decimales raros ni negativo ni enorme.
fn importe(x: f64, que: &str) -> Result<f64, String> {
    if !x.is_finite() || !(0.0..1e7).contains(&x) {
        return Err(format!("{que} no puede ser {x}: no se apunta."));
    }
    Ok(r2(x))
}

/// Una fecha «AAAA-MM-DD» que existe, no es futura y es de 2020 en adelante.
fn fecha(s: &str, hoy: &str) -> Result<String, String> {
    let s = s.trim();
    if s.len() != 10 || fmt::fecha(s).is_none() {
        return Err(format!("La fecha «{s}» no es una fecha: no se apunta."));
    }
    if s > hoy {
        return Err(format!("La fecha ({}) es futura: no se apunta.", fmt::fecha_corta(s)));
    }
    if fmt::anio_de(s) < PRIMER_ANIO {
        return Err(format!("Es de {}: la app empieza en {PRIMER_ANIO}.", fmt::anio_de(s)));
    }
    Ok(s.to_string())
}

/// Un texto de una línea, sin espacios de más y no más largo de `n` (si se corta, con «…»).
fn limpio(s: &str, n: usize) -> String {
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= n {
        return t;
    }
    t.chars().take(n - 1).collect::<String>().trim_end().to_string() + "…"
}

/// Un NIF sin espacios, guiones ni puntos, en mayúsculas y sin el «ES» delante de los números de IVA españoles.
fn nif_limpio(s: &str) -> String {
    let n: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).flat_map(|c| c.to_uppercase()).collect();
    match n.strip_prefix("ES") {
        Some(r) if r.len() == 9 => r.to_string(),
        _ => n,
    }
}

/// ¿Es tu NIF? A veces el modelo le pone delante un país que no es («PT12345678Z»): si lo demás es el tuyo, también.
fn es_mio(suyo: &str, mio: &str) -> bool {
    let (s, m) = (nif_limpio(suyo), nif_limpio(mio));
    !m.is_empty() && (s == m || (nif_espanol(&m) && s.len() == 11 && s.ends_with(&m) && s.as_bytes()[..2].iter().all(u8::is_ascii_uppercase)))
}

/// ¿Tiene la forma de un NIF español (DNI, NIE o el de una empresa)? Solo la forma: la letra no se mira.
fn nif_espanol(n: &str) -> bool {
    let b = n.as_bytes();
    let digitos = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    b.len() == 9
        && ((digitos(0..8) && b[8].is_ascii_alphabetic())
            || (b"XYZ".contains(&b[0]) && digitos(1..8) && b[8].is_ascii_alphabetic())
            || (b"ABCDEFGHJKLMNPQRSUVW".contains(&b[0]) && digitos(1..8) && b[8].is_ascii_alphanumeric()))
}

/// El país de un NIF: «ES» si es español; el de su prefijo, si es un número de IVA de otro país de la UE; si no,
/// vacío (no se sabe).
fn pais_de_nif(s: &str) -> String {
    let n = nif_limpio(s);
    if nif_espanol(&n) {
        return "ES".into();
    }
    match n.get(..2) {
        Some("GR") if n.len() > 4 => "EL".into(),
        Some(p) if UE.contains(&p) && n.len() > 4 => p.into(),
        _ => String::new(),
    }
}

/// Un país en dos letras mayúsculas («GR» es «EL» para el IVA); vacío si no lo es.
fn pais(s: &str) -> String {
    let p = s.trim().to_uppercase();
    if p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()) { p } else { String::new() }
}

/// Los países de la UE (para el IVA, Grecia es «EL»).
const UE: [&str; 28] = ["AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "EL", "GR", "ES", "FI", "FR", "HR", "HU", "IE", "IT", "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK"];

/// Una moneda en tres letras mayúsculas («€» y vacío son euros).
fn moneda(s: &str) -> Result<String, String> {
    let m = s.trim().to_uppercase();
    match m.as_str() {
        "" | "€" | "EUR" | "EURO" | "EUROS" => Ok("EUR".into()),
        "$" | "US$" | "USD" => Ok("USD".into()),
        x if x.len() == 3 && x.chars().all(|c| c.is_ascii_alphabetic()) => Ok(m),
        x => Err(format!("No sé qué moneda es «{x}»: no se apunta.")),
    }
}

/// Un tipo de IVA español de hoy (4, 10 o 21 %: los del 303, `modelo_303::TipoIva`; el 0 % es sin IVA).
fn tipo_iva(t: f64) -> Result<f64, String> {
    match TipoIva::de(t) {
        Some(TipoIva::Superreducido | TipoIva::Reducido | TipoIva::General) => Ok(t),
        _ if (t - 5.0).abs() < 0.01 => Err("Un IVA del 5 % (solo lo hubo hasta 2024) no lo calcula la app en el 303: no se apunta.".into()),
        _ => Err(format!("Un IVA del {} no existe en España: no se apunta.", fmt::pct(t))),
    }
}

/// Cuándo hubo un IVA del 5 %: la luz, del 1-7-2022 (Real Decreto-ley 11/2022, art. 18, BOE-A-2022-10557) al
/// 31-12-2023; el gas, las briquetas, los pellets y la leña, del 1-10-2022 (Real Decreto-ley 17/2022,
/// BOE-A-2022-15354) al 31-12-2023; y los aceites de semillas y las pastas, del 1-1-2023 (Real Decreto-ley 20/2022,
/// art. 72, BOE-A-2022-22685) al 30-9-2024 (Real Decreto-ley 4/2024, art. 1, BOE-A-2024-12944). Un gasto de entonces
/// puede llevarlo (en el 303 va con los demás: lo deducible no se separa por tipos).
const CINCO_POR_CIENTO: (&str, &str) = ("2022-07-01", "2024-09-30");

/// El tipo de IVA español de un gasto: uno de hoy o, si es de entonces, el 5 % (`CINCO_POR_CIENTO`).
fn tipo_iva_gasto(t: f64, fecha: &str) -> Result<f64, String> {
    let (desde, hasta) = CINCO_POR_CIENTO;
    if (t - 5.0).abs() < 0.01 && (desde..=hasta).contains(&fecha) {
        return Ok(5.0);
    }
    if (t - 5.0).abs() < 0.01 {
        return Err(format!("Un IVA del 5 % solo lo hubo del {} al {} (la luz, el gas, algunos alimentos), y este gasto es del {}: no se apunta.", fmt::fecha_corta(desde), fmt::fecha_corta(hasta), fmt::fecha_corta(fecha)));
    }
    tipo_iva(t)
}

/// Lo que lleva IVA a un tipo: (tipo, base, cuota).
type Parte = (f64, f64, f64);

/// Lo que lleva IVA, por tipos (`Parte`), con las líneas del mismo tipo juntas; y la base de lo que va sin
/// IVA (líneas sin tipo o al 0 %). La cuota que no se ve sale de base × tipo (la calcula la app); la base que no se
/// ve, solo si hay una línea con IVA: el total más la retención, menos su cuota y lo que va sin IVA. Si falta algo
/// más, no se sabe.
fn por_tipos(ivas: &[Iva], total: f64, ret: f64) -> Result<(Vec<Parte>, f64), String> {
    let sin_iva = r2(ivas.iter().filter(|x| !x.con_iva()).map(|x| x.base.unwrap_or(0.0)).sum());
    let con_iva: Vec<&Iva> = ivas.iter().filter(|x| x.con_iva()).collect();
    let mut partes: Vec<Parte> = Vec::new();
    for x in &con_iva {
        let Some(tipo) = x.tipo else { return Err("Hay una cuota de IVA sin su tipo: apúntalo a mano.".into()) };
        let base = match (x.base, x.cuota) {
            (Some(b), _) => b,
            (None, Some(q)) if con_iva.len() == 1 => r2(total + ret - q - sin_iva),
            _ => return Err("No se ven las bases de cada tipo de IVA: apúntalo a mano.".into()),
        };
        let cuota = x.cuota.unwrap_or_else(|| r2(base * tipo / 100.0));
        match partes.iter_mut().find(|p| (p.0 - tipo).abs() < 0.01) {
            Some(p) => (p.1, p.2) = (r2(p.1 + base), r2(p.2 + cuota)),
            None => partes.push((tipo, base, cuota)),
        }
    }
    Ok((partes, sin_iva))
}

/* ================= gasto ================= */

/// Un gasto. Con el IVA aparte, base + IVA (− la retención, si la hay) tiene que dar el total, y va un gasto por
/// tipo; si el total es otro, no se sabe qué es lo de más o de menos (una tasa sin IVA, otro tipo que no se ha leído)
/// y no se apunta. Con el IVA incluido, la base sale del total; sin IVA, lo que cuenta es lo pagado (con las tasas
/// que no son IVA, como las de un aeropuerto).
fn gasto(c: &Value, nif: &str, hoy: &str) -> Result<Entendido, String> {
    let fecha = fecha(&texto(c, "fecha"), hoy)?;
    let moneda = moneda(&texto(c, "moneda"))?;
    let total = importe(numero(c, "total").unwrap_or(0.0), "El total")?;
    if total <= fmt::DIF {
        return Err("El gasto sale a 0: no se apunta.".into());
    }
    let ivas = ivas(c)?;
    let (ret_tipo, ret) = retencion(c)?;
    let mut avisos = Vec::new();
    let cat = match CATS.iter().find(|x| x.id == texto(c, "categoria")) {
        Some(x) => x,
        None => {
            avisos.push("No se sabe de qué categoría es: queda en «Otros». Revísala.".into());
            cat_de("otros")
        }
    };
    let proveedor_pais = pais(&texto(c, "proveedor_pais"));
    if c["inversion_sujeto_pasivo"] == Value::Bool(true) && proveedor_pais == "ES" {
        return Err("Lleva inversión del sujeto pasivo de una empresa de España: apúntalo a mano.".into());
    }
    let con_iva = ivas.iter().any(Iva::con_iva);
    let desglosado = c["iva_desglosado"] == Value::Bool(true);
    let iva_pais = match pais(&texto(c, "iva_pais")) {
        p if p.is_empty() => proveedor_pais.clone(),
        p => p,
    };
    let modelo = Gasto {
        proveedor: limpio(&texto(c, "proveedor"), 80),
        nif: nif_limpio(&texto(c, "proveedor_nif")),
        concepto: limpio(&texto(c, "concepto"), 80),
        categoria: cat.id.into(),
        fecha,
        num_factura: limpio(&texto(c, "numero"), 40),
        ..Default::default()
    };
    if modelo.proveedor.is_empty() {
        return Err("No se ve quién es el proveedor: no se apunta.".into());
    }
    let uno = |origen: &str, base: f64, tipo: f64| Gasto { id: uid(), origen: origen.into(), base: Num::de(base), iva_tipo: Num::de(tipo), ..modelo.clone() };
    let mut gastos = Vec::new();
    if let (true, Some(imp)) = (con_iva, no_es_iva(c)) {
        // IGIC o IPSI: no son el IVA, así que no se deducen en el 303; todo es gasto.
        gastos.push(uno("sin", r2(total + ret), 0.0));
        avisos.push(format!("Lleva {imp}, no IVA: no se deduce en tu 303; cuenta entero como gasto."));
    } else if con_iva && iva_pais == "ES" && desglosado {
        // IVA español aparte: un gasto por tipo (el 390 los separa) y, si hay, otro con lo que va sin IVA.
        let (partes, sin_iva) = por_tipos(&ivas, total, ret)?;
        let (base, cuota) = (partes.iter().map(|p| p.1).sum::<f64>() + sin_iva, partes.iter().map(|p| p.2).sum::<f64>());
        if !cuadra(base + cuota - ret, total) && !cuadra(base + cuota, total) {
            return Err(format!(
                "No cuadra: base {} más IVA {} no da el total {} (puede llevar algo sin IVA, como la tasa de Tráfico de una ITV, o un tipo de IVA que no se ha leído). Apúntalo a mano.",
                num(base),
                num(cuota),
                num(total)
            ));
        }
        let cliente = texto(c, "cliente_nif");
        let mio = !cliente.is_empty() && (nif.is_empty() || es_mio(&cliente, nif));
        for (tipo, base, cuota) in partes {
            let tipo = tipo_iva_gasto(tipo, &modelo.fecha)?;
            if cuota > r2(base * 0.21) + 0.05 {
                return Err("No cuadra: el IVA es más del 21 % de la base. No se apunta.".into());
            }
            let mut g = uno("es", base, tipo);
            // La cuota, solo si no es la de base × tipo (si no, la calcula la app y sigue a la base si se cambia).
            g.cuota = if (r2(base * tipo / 100.0) - cuota).abs() < fmt::DIF { Num(None) } else { Num::de(cuota) };
            g.iva_no_ded = !mio;
            gastos.push(g);
        }
        if sin_iva > fmt::DIF {
            gastos.push(uno("sin", sin_iva, 0.0));
        }
        if !mio {
            avisos.push("Su IVA no se deduce: la factura no va a tu nombre con tu NIF (art. 97 LIVA). Cuenta entero en el IRPF.".into());
        }
        if gastos.len() > 1 {
            avisos.push(format!("Lleva varios tipos de IVA: van {} gastos, uno por tipo, del mismo documento.", gastos.len()));
            if cat.especial == "dietas" {
                avisos.push("El límite de las dietas es por día, y aquí van varios gastos del mismo: revísalo.".into());
            }
        }
    } else if con_iva && iva_pais == "ES" {
        // IVA español incluido, sin la cuota aparte: no se deduce, y la base sale del total (al tipo de la línea
        // con más base; da igual cuál: todo cuenta en el IRPF).
        let tipo = ivas.iter().filter_map(|x| x.tipo.filter(|t| *t > 0.0).map(|t| (t, x.base.unwrap_or(0.0)))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let Some(tipo) = tipo else { return Err("Hay una cuota de IVA sin su tipo: apúntalo a mano.".into()) };
        let tipo = tipo_iva_gasto(tipo, &modelo.fecha)?;
        let mut g = uno("es", r2((total + ret) / (1.0 + tipo / 100.0)), tipo);
        g.iva_no_ded = true;
        gastos.push(g);
        avisos.push("Su IVA no se deduce: viene incluido, sin la cuota aparte (art. 7.2 del Reglamento de facturación). Cuenta entero en el IRPF.".into());
    } else if con_iva {
        // IVA de otro país: no se deduce en tu 303, así que todo es gasto.
        gastos.push(uno("sin", total, 0.0));
        avisos.push(format!("Lleva IVA de otro país ({}): no se deduce en tu 303; cuenta entero como gasto.", if iva_pais.is_empty() { "?" } else { &iva_pais }));
    } else {
        let ue = UE.contains(&proveedor_pais.as_str()) && proveedor_pais != "ES";
        let fuera = !proveedor_pais.is_empty() && !UE.contains(&proveedor_pais.as_str());
        if cat.origen == "sin" || !(ue || fuera) {
            gastos.push(uno("sin", r2(total + ret), 0.0));
            if proveedor_pais.is_empty() {
                avisos.push("No se ve de qué país es el proveedor: queda «sin IVA». Revísalo.".into());
            }
        } else {
            // Inversión del sujeto pasivo: el IVA lo pones tú (y te lo deduces), al tipo de la categoría.
            gastos.push(uno(if ue { "ue" } else { "extra" }, total, if cat.iva > 0.0 { cat.iva } else { 21.0 }));
            avisos.push(format!("Sin IVA de una empresa {}: lo autoliquidas tú en el 303 (inversión del sujeto pasivo).", if ue { "de la UE" } else { "de fuera de la UE" }));
        }
    }
    if ret > fmt::DIF {
        avisos.push(format!("Lleva una retención del {} ({}): esa parte no se la pagas a quien te factura; la ingresas tú en Hacienda (modelo 111). La app no hace el 111.", fmt::pct(ret_tipo), num(ret)));
    }
    if c["criterio_caja"] == Value::Bool(true) {
        avisos.push("Es de criterio de caja: su IVA se deduce cuando la pagas, no en su fecha (art. 163 terdecies LIVA). Revisa la fecha.".into());
    }
    let original = (moneda != "EUR").then_some((moneda, total));
    Ok(Entendido { apunte: Apunte::Gasto(gastos), que: String::new(), moneda: original, avisos })
}

/* ================= ingreso ================= */

/// Una factura que emitiste tú (para traer las de otro programa): cada tipo de IVA, una línea; base × tipo tiene que
/// dar su cuota, la retención tiene que ser de las que hay y base + IVA − retención tiene que dar el total (o base +
/// IVA, si el total no resta la retención).
fn ingreso(c: &Value, hoy: &str) -> Result<Entendido, String> {
    let fecha = fecha(&texto(c, "fecha"), hoy)?;
    let moneda = moneda(&texto(c, "moneda"))?;
    let total = importe(numero(c, "total").unwrap_or(0.0), "El total")?;
    let (ret_tipo, ret) = retencion(c)?;
    let ivas = ivas(c)?;
    if let (true, Some(imp)) = (ivas.iter().any(Iva::con_iva), no_es_iva(c)) {
        return Err(format!("Es una factura tuya con {imp}, que la app no lleva: apúntala a mano."));
    }
    let (partes, sin_iva) = por_tipos(&ivas, total, ret)?;
    // Sin líneas de IVA: todo es base (el total más la retención).
    let sin_iva = if partes.is_empty() && sin_iva <= fmt::DIF { r2(total + ret) } else { sin_iva };
    let mut lineas: Vec<(f64, f64)> = Vec::new();
    for (tipo, base, cuota) in &partes {
        let tipo = tipo_iva(*tipo)?;
        if !cuadra(r2(base * tipo / 100.0), *cuota) {
            return Err(format!("No cuadra: el {} de {} no es {}. No se apunta.", fmt::pct(tipo), num(*base), num(*cuota)));
        }
        lineas.push((tipo, *base));
    }
    if sin_iva > fmt::DIF {
        lineas.push((0.0, sin_iva));
    }
    let base = r2(lineas.iter().map(|l| l.1).sum());
    let cuota = r2(partes.iter().map(|p| p.2).sum());
    if base <= fmt::DIF {
        return Err("El ingreso sale a 0: no se apunta.".into());
    }
    if ![0.0, 7.0, 15.0].iter().any(|x| (x - ret_tipo).abs() < 0.01) {
        return Err(format!("Una retención del {} no es la de un profesional (15 % o 7 %): no se apunta.", fmt::pct(ret_tipo)));
    }
    if !cuadra(r2(base * ret_tipo / 100.0), ret) {
        return Err(format!("No cuadra: el {} de {} no es {}. No se apunta.", fmt::pct(ret_tipo), num(base), num(ret)));
    }
    if !cuadra(base + cuota - ret, total) && !cuadra(base + cuota, total) {
        return Err(format!("No cuadra: base {} más IVA {} menos retención {} no da el total {}. No se apunta.", num(base), num(cuota), num(ret), num(total)));
    }
    let cliente_nif = nif_limpio(&texto(c, "cliente_nif"));
    // El país lo dice su NIF; si no, el que ha leído el modelo en su dirección, pero solo si es de fuera de la UE: «ES» es
    // lo que pone cuando no ve ninguno, y a una empresa de la UE sin su número de IVA no se sabe si va sin IVA.
    let mut cliente_pais = pais_de_nif(&cliente_nif);
    let leido = pais(&texto(c, "cliente_pais"));
    if cliente_pais.is_empty() && !leido.is_empty() && leido != "ES" && !UE.contains(&leido.as_str()) {
        cliente_pais = leido;
    }
    let mut avisos = Vec::new();
    let operacion = if cuota > fmt::DIF {
        "nacional"
    } else if cliente_pais == "ES" {
        avisos.push("Sin IVA a un cliente de España: queda como exenta. Revisa el motivo en la factura.".into());
        "exenta"
    } else if UE.contains(&cliente_pais.as_str()) {
        "ue"
    } else if !cliente_pais.is_empty() {
        avisos.push(format!("Sin IVA a un cliente de fuera de la UE ({cliente_pais}). Revisa el país y la operación en la factura."));
        "extra"
    } else {
        return Err("Va sin IVA y no se sabe de qué país es el cliente (ni por su NIF ni por su dirección): no se sabe qué operación es. Apúntala a mano en Facturas.".into());
    };
    let cliente = Cliente { nombre: limpio(&texto(c, "cliente_nombre"), 80), nif: cliente_nif, pais: cliente_pais, operacion: operacion.into(), ..Default::default() };
    if cliente.nombre.is_empty() {
        return Err("No se ve quién es el cliente: no se apunta.".into());
    }
    // Tuya y con número: ya está emitida. Sin número, en borrador: al emitirla le da número tu serie.
    let numero = limpio(&texto(c, "numero"), 40);
    let emitida = !numero.is_empty();
    if !emitida {
        avisos.push("No se ve su número: queda en borrador; revísala en Facturas y emítela con E (le da número de tu serie).".into());
    }
    let concepto = limpio(&texto(c, "concepto"), 120);
    let ahora = fmt::ahora();
    let f = Factura {
        id: uid(),
        estado: if emitida { "emitida" } else { "borrador" }.into(),
        numero: if emitida { numero } else { String::new() },
        fecha,
        operacion: operacion.into(),
        cliente,
        lineas: lineas.into_iter().map(|(tipo, base)| Linea { concepto: concepto.clone(), cantidad: Num::de(1.0), precio: Num::de(base), iva: Num::de(tipo) }).collect(),
        retencion: Num::de(ret_tipo),
        creada: ahora.clone(),
        emitida: emitida.then_some(ahora),
        ..Default::default()
    };
    let original = (moneda != "EUR").then_some((moneda, total));
    Ok(Entendido { apunte: Apunte::Ingreso(f), que: String::new(), moneda: original, avisos })
}

/// «1.234,50» (sin «€»: puede ser otra moneda).
fn num(x: f64) -> String {
    fmt::num(x)
}

/* ================= en euros, repetidos y guardar ================= */

impl Entendido {
    /// Pasa a euros un documento en otra moneda con lo que te costó (o te pagaron) en euros: todo en proporción (lo
    /// que se va al redondear, en el último).
    pub fn en_euros(&mut self, euros: f64) -> Result<(), String> {
        let Some((m, total)) = self.moneda.clone() else { return Ok(()) };
        if !euros.is_finite() || euros <= fmt::DIF || euros > 1e7 {
            return Err("Escribe cuántos euros fueron.".into());
        }
        let k = euros / total;
        match &mut self.apunte {
            Apunte::Gasto(gs) => {
                let mut resto = r2(euros);
                let n = gs.len();
                for (i, g) in gs.iter_mut().enumerate() {
                    let ultimo = i + 1 == n;
                    let cuota = g.cuota.0.unwrap_or(r2(g.base.v() * g.iva_tipo.v() / 100.0));
                    let base = if ultimo && g.origen != "es" { resto } else { r2(g.base.v() * k) };
                    g.base = Num::de(base);
                    resto = r2(resto - base);
                    if g.origen == "es" {
                        let cuota = if ultimo { resto } else { r2(cuota * k) };
                        g.cuota = Num::de(cuota);
                        resto = r2(resto - cuota);
                    }
                    g.notas = limpio(&format!("{} En {m}: {}.", g.notas, num(total)), 200);
                }
            }
            Apunte::Ingreso(f) => {
                for l in &mut f.lineas {
                    l.precio = Num::de(r2(l.precio.v() * k));
                }
                f.notas = limpio(&format!("{} En {m}: {}.", f.notas, num(total)), 200);
            }
        }
        self.moneda = None;
        Ok(())
    }
}

/// ¿Ya tienes apuntado algo igual? (aunque sea de otro fichero): dice cuál.
pub fn repetido(d: &Datos, e: &Entendido) -> Option<String> {
    let igual = |a: &str, b: &str| !a.trim().is_empty() && a.trim().to_lowercase() == b.trim().to_lowercase();
    match &e.apunte {
        Apunte::Gasto(gs) => gs.iter().find_map(|g| {
            d.gastos
                .iter()
                .filter(|x| !x.es_recibo())
                .find(|x| (igual(&x.num_factura, &g.num_factura) && (igual(&x.proveedor, &g.proveedor) || igual(&x.nif, &g.nif))) || (x.fecha == g.fecha && igual(&x.proveedor, &g.proveedor) && cuadra(x.base.v(), g.base.v())))
                .map(|x| format!("Ya tienes este gasto ({}, {}).", x.proveedor, fmt::fecha_corta(&x.fecha)))
        }),
        Apunte::Ingreso(f) => {
            let base = |x: &Factura| x.lineas.iter().map(|l| l.cantidad.v() * l.precio.v()).sum::<f64>();
            d.facturas
                .iter()
                // El mismo número, del mismo año: hay series que empiezan de nuevo cada año («001» en 2023 y en 2024).
                .find(|x| (f.emitida() && x.emitida() && x.numero == f.numero && fmt::anio_de(&x.fecha) == fmt::anio_de(&f.fecha)) || (x.fecha == f.fecha && igual(&x.cliente.nombre, &f.cliente.nombre) && cuadra(base(x), base(f))))
                .map(|x| format!("Ya tienes esta factura ({}, {}).", x.cliente.nombre, fmt::fecha_corta(&x.fecha)))
        }
    }
}

/// Mete lo entendido en los datos, con su documento (el nombre en `documentos/`), y dice dónde ha ido. Una factura
/// usa tu cliente si ya lo tienes (por NIF o nombre); si ya está emitida, el cliente nuevo queda en tus clientes.
pub fn guardar(d: &mut Datos, e: Entendido, doc: String) -> &'static str {
    match e.apunte {
        Apunte::Gasto(gs) => {
            d.gastos.extend(gs.into_iter().map(|g| Gasto { doc: doc.clone(), ..g }));
            "Autónomo › Gastos"
        }
        Apunte::Ingreso(mut f) => {
            f.doc = doc;
            let c = &f.cliente;
            let tuyo = d.clientes.iter().find(|x| (!c.nif.is_empty() && nif_limpio(&x.nif) == c.nif) || igual_nombre(&x.nombre, &c.nombre));
            match tuyo {
                Some(x) => f.cliente = Cliente { operacion: f.operacion.clone(), ..x.clone() },
                None => {
                    f.cliente.id = uid();
                    if f.emitida() {
                        d.clientes.push(f.cliente.clone());
                    }
                }
            }
            d.facturas.push(f);
            "Autónomo › Facturas"
        }
    }
}

fn igual_nombre(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// La categoría de un gasto, para enseñarla.
pub fn categoria(g: &Gasto) -> &'static str {
    cat_de(&g.categoria).label
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HOY: &str = "2026-11-20";
    const YO: &str = "12345678Z";

    /// Lo que saca el lector: los campos, aceptados por su filtro.
    fn leido(campos: Value) -> Value {
        json!({"campos": campos, "aceptado": true, "motivo": "ok"})
    }
    fn g(c: Value) -> Result<Entendido, String> {
        de_recibo(&leido(c), YO, HOY)
    }
    fn gastos_de(e: &Entendido) -> &[Gasto] {
        match &e.apunte {
            Apunte::Gasto(g) => g,
            x => panic!("{x:?}"),
        }
    }
    fn gasto_de(e: &Entendido) -> &Gasto {
        let g = gastos_de(e);
        assert_eq!(g.len(), 1, "{g:?}");
        &g[0]
    }
    fn factura_de(e: &Entendido) -> &Factura {
        match &e.apunte {
            Apunte::Ingreso(f) => f,
            x => panic!("{x:?}"),
        }
    }

    /// Un gasto inventado, con IVA español aparte y a tu nombre, como lo saca el modelo; cada prueba cambia lo suyo.
    fn tique() -> Value {
        json!({"tipo": "factura", "numero": "A-17", "fecha": "2026-10-02", "fecha_operacion": null, "rectifica_a": null,
               "proveedor": "Papelería Inventada SL", "proveedor_nif": "B00000000", "proveedor_pais": "ES",
               "cliente_nombre": null, "cliente_nif": "12345678Z", "cliente_domicilio": null, "moneda": "EUR",
               "iva": [{"tipo": 21.0, "base": 100.0, "cuota": 21.0}], "iva_desglosado": true, "iva_pais": "ES",
               "recargo": [], "retencion": null, "total": 121.0, "tipo_cambio": null, "exencion": null,
               "inversion_sujeto_pasivo": false, "criterio_caja": false, "regimen_especial": null, "numero_dua": null,
               "concepto": "Folios", "categoria": "material", "medio_pago": "tarjeta", "fecha_pago": null})
    }
    fn con(mut v: Value, cambios: Value) -> Value {
        for (k, x) in cambios.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    /// Con IVA español aparte y a tu nombre: se deduce. Sin tu NIF o con el IVA incluido: no, y la base sale del total.
    #[test]
    fn gasto_con_iva_espanol() {
        let e = g(tique()).unwrap();
        let x = gasto_de(&e);
        assert_eq!((x.origen.as_str(), x.base.v(), x.iva_tipo.v(), x.iva_no_ded, x.categoria.as_str()), ("es", 100.0, 21.0, false, "material"));
        assert!(x.cuota.vacio() && e.avisos.is_empty() && e.moneda.is_none());
        assert_eq!((e.que.as_str(), x.num_factura.as_str(), x.nif.as_str()), ("factura", "A-17", "B00000000"));
        let e = g(con(tique(), json!({"cliente_nif": null}))).unwrap();
        assert!(gasto_de(&e).iva_no_ded && e.avisos[0].contains("tu NIF"));
        // Un taxi: «IVA incluido 10 %», sin cuota ni base.
        let e = g(con(tique(), json!({"tipo": "tique", "categoria": "viajes", "cliente_nif": null, "iva": [{"tipo": 10.0, "base": null, "cuota": null}], "iva_desglosado": false, "total": 42.0}))).unwrap();
        let x = gasto_de(&e);
        assert_eq!((x.base.v(), x.iva_tipo.v(), x.iva_no_ded), (38.18, 10.0, true));
        assert!(x.cuota.vacio(), "3,82 € es el 10 % de 38,18 €: la calcula la app");
        assert!(e.avisos[0].contains("incluido"));
        // Con la cuota y sin la base: la base, del total.
        let e = g(con(tique(), json!({"iva": [{"tipo": 21.0, "base": null, "cuota": 21.0}]}))).unwrap();
        assert_eq!(gasto_de(&e).base.v(), 100.0);
        // Con la base y sin la cuota: la calcula la app.
        let e = g(con(tique(), json!({"iva": [{"tipo": 21.0, "base": 100.0, "cuota": null}]}))).unwrap();
        assert!(gasto_de(&e).cuota.vacio());
        // Una categoría que no es de la app: a «Otros», y se dice.
        let e = g(con(tique(), json!({"categoria": "caprichos"}))).unwrap();
        assert_eq!(gasto_de(&e).categoria, "otros");
        assert!(e.avisos[0].contains("Otros"));
    }

    /// Varios tipos de IVA: un gasto por tipo (las líneas del mismo tipo, juntas) y otro con lo que va sin IVA; todos
    /// se guardan a la vez y, ya guardados, el mismo documento es repetido.
    #[test]
    fn varios_tipos_de_iva() {
        let lineas = json!([{"tipo": 21.0, "base": 100.0, "cuota": 21.0}, {"tipo": 10.0, "base": 50.0, "cuota": 5.0},
                            {"tipo": 21.0, "base": 10.0, "cuota": 2.1}, {"tipo": null, "base": 3.0, "cuota": null}]);
        let e = g(con(tique(), json!({"iva": lineas, "total": 191.1}))).unwrap();
        let v: Vec<_> = gastos_de(&e).iter().map(|x| (x.origen.as_str(), x.base.v(), x.iva_tipo.v(), x.cuota.0)).collect();
        assert_eq!(v, [("es", 110.0, 21.0, None), ("es", 50.0, 10.0, None), ("sin", 3.0, 0.0, None)]);
        assert!(e.avisos.iter().any(|a| a.contains("3 gastos")));
        let ids: std::collections::HashSet<_> = gastos_de(&e).iter().map(|x| x.id.clone()).collect();
        assert_eq!(ids.len(), 3);
        let mut d = Datos::default();
        guardar(&mut d, e.clone(), "t-abc.pdf".into());
        assert_eq!(d.gastos.len(), 3);
        assert!(d.gastos.iter().all(|x| x.doc == "t-abc.pdf" && x.num_factura == "A-17"));
        assert!(repetido(&d, &e).is_some());
        // Una comida con dos tipos: el límite de las dietas es por día.
        let e = g(con(tique(), json!({"categoria": "dietas", "iva": [{"tipo": 10.0, "base": 20.0, "cuota": 2.0}, {"tipo": 21.0, "base": 10.0, "cuota": 2.1}], "total": 34.1}))).unwrap();
        assert!(e.avisos.iter().any(|a| a.contains("por día")));
        // Varias bases sin ver: no se sabe.
        let r = g(con(tique(), json!({"iva": [{"tipo": 21.0, "base": null, "cuota": 21.0}, {"tipo": 10.0, "base": null, "cuota": 5.0}], "total": 176.0})));
        assert!(r.unwrap_err().contains("bases"));
    }

    /// Con retención (la factura de una gestoría): base + IVA − retención da el total, y se dice lo del 111.
    #[test]
    fn gasto_con_retencion() {
        let e = g(con(tique(), json!({"categoria": "profesionales", "retencion": {"tipo": 15.0, "importe": 15.0}, "total": 106.0}))).unwrap();
        let x = gasto_de(&e);
        assert_eq!((x.base.v(), x.iva_tipo.v(), x.iva_no_ded), (100.0, 21.0, false));
        assert!(e.avisos.iter().any(|a| a.contains("111")));
        // Con el total sin restar la retención: también cuadra (la retención no es nada sin IVA).
        let e = g(con(tique(), json!({"categoria": "profesionales", "retencion": {"tipo": 15.0, "importe": 15.0}, "total": 121.0}))).unwrap();
        assert_eq!(gasto_de(&e).base.v(), 100.0);
    }

    /// De fuera: sin IVA de la UE o de fuera, lo autoliquidas tú al tipo de la categoría; con IVA de otro país, todo
    /// es gasto; y un seguro sin IVA es «sin IVA» venga de donde venga.
    #[test]
    fn gasto_de_fuera() {
        let sin_iva = json!({"iva": [], "iva_pais": null, "iva_desglosado": false, "total": 40.0, "categoria": "software"});
        let e = g(con(con(tique(), sin_iva.clone()), json!({"proveedor_pais": "US", "moneda": "USD"}))).unwrap();
        let x = gasto_de(&e);
        assert_eq!((x.origen.as_str(), x.base.v(), x.iva_tipo.v()), ("extra", 40.0, 21.0));
        assert_eq!(e.moneda, Some(("USD".into(), 40.0)));
        let e = g(con(con(tique(), sin_iva.clone()), json!({"proveedor_pais": "IE"}))).unwrap();
        assert_eq!(gasto_de(&e).origen, "ue");
        let e = g(con(con(tique(), sin_iva.clone()), json!({"proveedor_pais": "IE", "categoria": "seguros", "tipo": "tique"}))).unwrap();
        assert_eq!((gasto_de(&e).origen.as_str(), e.que.as_str()), ("sin", "tique"));
        // Sin IVA y de España (un seguro, un banco), o con tasas que no son IVA: cuenta lo pagado.
        let e = g(con(con(tique(), sin_iva), json!({"total": 33.5}))).unwrap();
        assert_eq!((gasto_de(&e).origen.as_str(), gasto_de(&e).base.v()), ("sin", 33.5));
        // Con el IVA de otro país.
        let e = g(con(tique(), json!({"proveedor_pais": "DE", "iva_pais": "DE", "iva": [{"tipo": 19.0, "base": 100.0, "cuota": 19.0}], "total": 119.0}))).unwrap();
        assert_eq!((gasto_de(&e).origen.as_str(), gasto_de(&e).base.v()), ("sin", 119.0));
        // Con el IGIC de Canarias: no es IVA, cuenta lo pagado. En una factura tuya, a mano.
        let igic = json!({"impuesto": "IGIC", "iva": [{"tipo": 7.0, "base": 100.0, "cuota": 7.0}], "total": 107.0});
        let e = g(con(tique(), igic.clone())).unwrap();
        assert_eq!((gasto_de(&e).origen.as_str(), gasto_de(&e).base.v()), ("sin", 107.0));
        assert!(e.avisos[0].contains("IGIC"));
        assert!(g(con(factura(), igic)).unwrap_err().contains("IGIC"));
        // Una empresa de fuera que cobra IVA español sin tu NIF: IVA español, no deducible.
        let e = g(con(tique(), json!({"proveedor_pais": "US", "cliente_nif": null, "moneda": "USD"}))).unwrap();
        assert_eq!((gasto_de(&e).origen.as_str(), gasto_de(&e).iva_no_ded), ("es", true));
    }

    /// Lo que no se apunta: lo que no cuadra, lo que no es un recibo y lo que la app no sabe apuntar.
    #[test]
    fn lo_que_no_se_apunta() {
        let malos = [
            (json!({"total": 125.0}), "no da el total"),
            (json!({"fecha": "2026-02-30"}), "no es una fecha"),
            (json!({"fecha": null}), "no es una fecha"),
            (json!({"fecha": "2027-01-01"}), "futura"),
            (json!({"fecha": "2019-12-31"}), "2020"),
            (json!({"iva": [{"tipo": 19.0, "base": 100.0, "cuota": 19.0}], "total": 119.0}), "no existe en España"),
            (json!({"iva": [{"tipo": 21.0, "base": -100.0, "cuota": -21.0}], "total": -121.0}), "no puede ser"),
            (json!({"total": 0.0, "iva": []}), "0"),
            (json!({"moneda": "dólares"}), "moneda"),
            (json!({"proveedor": " "}), "proveedor"),
            (json!({"iva": [{"tipo": 21.0, "base": 100.0, "cuota": 40.0}], "total": 140.0}), "21 %"),
            (json!({"iva": [{"tipo": null, "base": 100.0, "cuota": 21.0}]}), "sin su tipo"),
            (json!({"tipo": "rectificativa"}), "rectificativa"),
            (json!({"tipo": "dua"}), "DUA"),
            (json!({"recargo": [{"tipo": 5.2, "cuota": 5.2}]}), "recargo"),
            (json!({"inversion_sujeto_pasivo": true}), "inversión del sujeto pasivo"),
        ];
        for (cambio, error) in malos {
            let r = g(con(tique(), cambio.clone()));
            assert!(r.as_ref().is_err_and(|e| e.contains(error)), "{cambio}: {r:?}");
        }
        let r = de_recibo(&json!({"campos": con(tique(), json!({"tipo": "otro"})), "aceptado": false, "motivo": "no_es_factura"}), YO, HOY);
        assert!(r.unwrap_err().contains("No es una factura ni un tique"));
        // Lo que dice el filtro del lector: sin proveedor, fecha o total no es un recibo; si no ha sabido leerlo, nada;
        // y lo dudoso entra, pero avisando.
        let r = de_recibo(&json!({"campos": tique(), "aceptado": false, "motivo": "faltan"}), YO, HOY);
        assert!(r.unwrap_err().contains("No parece un recibo"));
        assert!(de_recibo(&json!({"campos": {}, "aceptado": false, "motivo": "json"}), YO, HOY).unwrap_err().contains("no ha sabido"));
        let e = de_recibo(&json!({"campos": tique(), "aceptado": false, "motivo": "no_en_ocr:tot"}), YO, HOY).unwrap();
        assert!(e.avisos[0].contains("Revísalo bien") && e.avisos[0].contains("el total"), "{:?}", e.avisos);
    }

    /// El 5 %: solo del 1-7-2022 al 30-9-2024 (la luz, el gas, algunos alimentos), y solo en un gasto: hoy no existe y
    /// el 303 no lo calcula.
    #[test]
    fn el_cinco_por_ciento_solo_cuando_existio() {
        let cinco = json!({"iva": [{"tipo": 5.0, "base": 100.0, "cuota": 5.0}], "total": 105.0});
        let e = g(con(con(tique(), cinco.clone()), json!({"fecha": "2023-02-01"}))).unwrap();
        assert_eq!(gasto_de(&e).iva_tipo.v(), 5.0);
        for fecha in ["2022-06-30", "2024-10-01", "2026-10-02"] {
            let r = g(con(con(tique(), cinco.clone()), json!({"fecha": fecha})));
            assert!(r.as_ref().is_err_and(|e| e.contains("5 %")), "{fecha}: {r:?}");
        }
        let r = g(con(factura(), json!({"fecha": "2023-02-01", "iva": [{"tipo": 5.0, "base": 1000.0, "cuota": 50.0}], "total": 900.0})));
        assert!(r.as_ref().is_err_and(|e| e.contains("5 %")), "{r:?}");
    }

    /// Una factura tuya (su emisor eres tú), como la saca el modelo.
    fn factura() -> Value {
        con(
            tique(),
            json!({"numero": "2026-007", "fecha": "2026-10-05", "proveedor": "Yo Mismo", "proveedor_nif": "12345678-Z",
                   "cliente_nombre": "Cliente Inventado SL", "cliente_nif": "B11111111", "concepto": "Desarrollo web",
                   "iva": [{"tipo": 21.0, "base": 1000.0, "cuota": 210.0}], "retencion": {"tipo": 15.0, "importe": 150.0}, "total": 1060.0}),
        )
    }

    /// Tu factura con número: emitida, con su número, IVA y retención. Con tu NIF vacío (sin perfil), un gasto. Sin
    /// número, en borrador. Sin IVA, el país del cliente sale de su NIF; si no se sabe, no se apunta.
    #[test]
    fn ingresos() {
        let e = g(factura()).unwrap();
        let f = factura_de(&e);
        assert_eq!((f.estado.as_str(), f.numero.as_str(), f.operacion.as_str(), f.retencion.v(), f.cliente.pais.as_str()), ("emitida", "2026-007", "nacional", 15.0, "ES"));
        let t = crate::dominio::factura::totales_factura(f);
        assert_eq!((t.base, t.cuota, t.retencion, t.total), (1000.0, 210.0, 150.0, 1060.0));
        assert!(f.cobrada.is_none());
        // Sin tu NIF no se sabe si es tuya: es un gasto (como cualquier factura que recibes).
        assert!(matches!(de_recibo(&leido(factura()), "", HOY).unwrap().apunte, Apunte::Gasto(_)));
        // Total sin restar la retención: también vale.
        assert!(g(con(factura(), json!({"total": 1210.0}))).is_ok());
        // Sin número: borrador.
        let e = g(con(factura(), json!({"numero": null}))).unwrap();
        assert_eq!(factura_de(&e).estado, "borrador");
        assert!(e.avisos.iter().any(|a| a.contains("borrador")));
        // Dos tipos de IVA: dos líneas.
        let e = g(con(factura(), json!({"iva": [{"tipo": 21.0, "base": 1000.0, "cuota": 210.0}, {"tipo": 10.0, "base": 100.0, "cuota": 10.0}], "retencion": null, "total": 1320.0}))).unwrap();
        assert_eq!(factura_de(&e).lineas.len(), 2);
        // Sin IVA a una empresa de la UE (su NIF lo dice), en dólares.
        let sin_iva = json!({"iva": [], "retencion": null, "total": 1000.0, "cliente_nif": "FR12345678901", "moneda": "USD"});
        let e = g(con(factura(), sin_iva.clone())).unwrap();
        let f = factura_de(&e);
        assert_eq!((f.operacion.as_str(), f.cliente.pais.as_str()), ("ue", "FR"));
        assert_eq!(crate::dominio::factura::totales_factura(f).base, 1000.0);
        assert_eq!(e.moneda, Some(("USD".into(), 1000.0)));
        // Sin IVA a un cliente de España: exenta, y se dice. Sin saber de dónde es: no se apunta.
        let e = g(con(con(factura(), sin_iva.clone()), json!({"cliente_nif": "B11111111"}))).unwrap();
        assert_eq!(factura_de(&e).operacion, "exenta");
        for leido in ["ES", "DE"] {
            let r = g(con(con(factura(), sin_iva.clone()), json!({"cliente_nif": "123-456-789", "cliente_pais": leido})));
            assert!(r.unwrap_err().contains("no se sabe qué operación"), "{leido}");
        }
        // De fuera de la UE, por su dirección: «fuera de la UE», y se dice.
        let e = g(con(con(factura(), sin_iva), json!({"cliente_nif": null, "cliente_pais": "US"}))).unwrap();
        let f = factura_de(&e);
        assert_eq!((f.operacion.as_str(), f.cliente.pais.as_str(), f.lineas.len()), ("extra", "US", 1));
        assert!(e.avisos.iter().any(|a| a.contains("fuera de la UE (US)")), "{:?}", e.avisos);
        // Tu NIF con un país delante que no es: sigue siendo tuya.
        assert!(matches!(g(con(factura(), json!({"proveedor_nif": "PT12345678Z"}))).unwrap().apunte, Apunte::Ingreso(_)));
        for (cambio, error) in [
            (json!({"iva": [{"tipo": 21.0, "base": 1000.0, "cuota": 100.0}], "total": 950.0}), "no es"),
            (json!({"retencion": {"tipo": 19.0, "importe": 190.0}, "total": 1020.0}), "profesional"),
            (json!({"retencion": {"tipo": 15.0, "importe": 100.0}, "total": 1110.0}), "no es"),
            (json!({"total": 999.0}), "no da el total"),
            (json!({"cliente_nombre": ""}), "cliente"),
        ] {
            let r = g(con(factura(), cambio.clone()));
            assert!(r.as_ref().is_err_and(|e| e.contains(error)), "{cambio}: {r:?}");
        }
    }

    #[test]
    fn el_pais_de_un_nif() {
        assert_eq!(pais_de_nif("B11111111"), "ES");
        assert_eq!(pais_de_nif("ES-12345678Z"), "ES");
        assert_eq!(pais_de_nif("X1234567L"), "ES");
        assert_eq!(pais_de_nif("FR12345678901"), "FR");
        assert_eq!(pais_de_nif("EL123456789"), "EL");
        assert_eq!(pais_de_nif("GR123456789"), "EL");
        assert_eq!(pais_de_nif("123-456-789"), "");
        assert_eq!(pais_de_nif("US"), "");
        assert_eq!(pais_de_nif(""), "");
    }

    /// En dólares: con los euros de verdad, todo en proporción; sin ellos, no se puede guardar.
    #[test]
    fn otra_moneda() {
        let mut e = g(con(tique(), json!({"proveedor_pais": "US", "moneda": "USD", "iva": [{"tipo": 21.0, "base": 20.0, "cuota": 4.2}], "total": 24.2}))).unwrap();
        assert!(e.en_euros(0.0).is_err());
        e.en_euros(20.7).unwrap();
        let x = gasto_de(&e);
        assert_eq!((x.base.v(), x.cuota.0), (17.11, Some(3.59)));
        assert!(x.notas.contains("USD") && e.moneda.is_none());
        // Dos tipos: cada uno en proporción y lo del redondeo, en el último; suman los euros.
        let mut e = g(con(tique(), json!({"moneda": "USD", "iva": [{"tipo": 21.0, "base": 10.0, "cuota": 2.1}, {"tipo": 10.0, "base": 10.0, "cuota": 1.0}], "total": 23.1}))).unwrap();
        e.en_euros(20.0).unwrap();
        let suma: f64 = gastos_de(&e).iter().map(|x| x.base.v() + x.cuota.0.unwrap()).sum();
        assert!((suma - 20.0).abs() < 0.001, "{suma}");
        let mut e = g(con(factura(), json!({"moneda": "USD", "cliente_nif": "FR12345678901", "iva": [], "retencion": null, "total": 1000.0}))).unwrap();
        e.en_euros(900.0).unwrap();
        assert_eq!(crate::dominio::factura::totales_factura(factura_de(&e)).total, 900.0);
    }

    /// Guardar: cada cosa a su sitio, con su documento; lo repetido se reconoce; el cliente que ya tienes se usa.
    #[test]
    fn a_su_sitio_y_sin_repetir() {
        let mut d = Datos::default();
        d.clientes.push(Cliente { id: "c1".into(), nombre: "Cliente Inventado SL".into(), nif: "B-11111111".into(), pais: "ES".into(), email: "a@b.es".into(), ..Default::default() });
        let gasto = g(tique()).unwrap();
        assert!(repetido(&d, &gasto).is_none());
        assert_eq!(guardar(&mut d, gasto.clone(), "tique-abc.pdf".into()), "Autónomo › Gastos");
        assert_eq!(d.gastos[0].doc, "tique-abc.pdf");
        assert!(repetido(&d, &gasto).unwrap().contains("Ya tienes este gasto"));
        // Otro tique del mismo proveedor y día, con otro importe y sin número: no es el mismo.
        assert!(repetido(&d, &g(con(tique(), json!({"numero": null, "iva": [{"tipo": 21.0, "base": 50.0, "cuota": 10.5}], "total": 60.5}))).unwrap()).is_none());
        let fac = g(factura()).unwrap();
        assert_eq!(guardar(&mut d, fac.clone(), String::new()), "Autónomo › Facturas");
        assert_eq!((d.facturas[0].cliente.id.as_str(), d.facturas[0].cliente.email.as_str()), ("c1", "a@b.es"));
        assert_eq!(d.clientes.len(), 1);
        assert!(repetido(&d, &fac).is_some());
        // El mismo número de otro año (una serie que empieza cada año) no es la misma; del mismo año, sí.
        let el_dia = |fecha: &str| g(con(factura(), json!({"fecha": fecha}))).unwrap();
        assert!(repetido(&d, &el_dia("2025-10-05")).is_none());
        assert!(repetido(&d, &el_dia("2026-03-01")).is_some());
    }
}
