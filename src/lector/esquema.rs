//! Del JSON compacto del modelo al esquema v2, y filtro de revisión. Traducción línea a línea de:
//!   codigo/objetivo.py  -> num, fecha, nif, nif_pais, campos
//!   codigo/puntua.py    -> parsea, nif_valido, aceptado
//!   codigo/techo_ocr.py -> presente (¿está el dato en el texto leído?)
//! Solo depende de serde_json, regex y unicode-normalization: se puede copiar tal cual a otro proyecto.
//! La paridad con Python se comprueba con evaluacion/paridad_esquema.py.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Map, Value};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

macro_rules! re {
    ($s:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($s).unwrap())
    }};
}

// ---------------------------------------------------------------- utilidades (semántica de Python)

/// Verdad de Python: None, False, 0, "", [] y {} son falsos.
fn verdadero(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map_or(true, |x| x != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// str(x) de Python, aproximado para lo que no es texto (el modelo casi siempre da texto).
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => i.to_string(),
            (_, Some(u), _) => u.to_string(),
            (_, _, Some(f)) => format!("{f:?}"),
            _ => n.to_string(),
        },
        otro => otro.to_string(),
    }
}

/// `for x in (v or [])` de Python.
fn iterar(v: Option<&Value>) -> Vec<Value> {
    if !verdadero(v) {
        return vec![];
    }
    match v {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::String(s)) => s.chars().map(|c| Value::String(c.to_string())).collect(),
        Some(Value::Object(o)) => o.keys().map(|k| Value::String(k.clone())).collect(),
        _ => vec![],
    }
}

fn sin_tildes(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

fn ent(s: &str) -> Option<i64> {
    s.parse().ok()
}

// ---------------------------------------------------------------- números y fechas

/// '1.234,56 €' -> 1234.56 ; '21%' -> 21 ; '-12,30' -> -12.3 ; '$1,234.56' -> 1234.56. None si no hay número.
pub fn num(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(x) => num_txt(&py_str(x)),
    }
}

pub fn num_txt(s: &str) -> Option<f64> {
    let t = s.replace('\u{2212}', "-");
    let neg = re!(r"-\s*\d|\(\s*\d.*\)").is_match(&t) && !re!(r"\d-\d").is_match(&t);
    let t = re!(r"[^\d.,]").replace_all(&t, "").into_owned();
    if !re!(r"\d").is_match(&t) {
        return None;
    }
    let t = if t.contains(',') && t.contains('.') {
        if t.rfind(',') > t.rfind('.') {
            t.replace('.', "").replace(',', ".")
        } else {
            t.replace(',', "")
        }
    } else if t.contains(',') {
        let partes: Vec<&str> = t.split(',').collect();
        let largo = |s: &str| s.chars().count();
        if partes.len() == 2 && largo(partes[1]) != 3 {
            t.replace(',', ".")
        } else if partes.len() == 2 && largo(partes[1]) == 3 && largo(partes[0]) <= 3 && partes[0] != "0" {
            t.replace(',', "") // 1,234 -> miles (ambiguo; raro en recibos)
        } else if partes.len() == 2 {
            t.replace(',', ".")
        } else {
            t.replace(',', "")
        }
    } else if t.matches('.').count() > 1 {
        t.replace('.', "")
    } else {
        t
    };
    let v: f64 = t.parse().ok()?;
    Some(if neg { -v } else { v })
}

fn mes(w: &str) -> Option<i64> {
    Some(match w {
        // es
        "ene" | "enero" => 1, "feb" | "febrero" => 2, "mar" | "marzo" => 3, "abr" | "abril" => 4,
        "may" | "mayo" => 5, "jun" | "junio" => 6, "jul" | "julio" => 7, "ago" | "agosto" => 8,
        "sep" | "sept" | "septiembre" | "setiembre" => 9, "oct" | "octubre" => 10, "nov" | "noviembre" => 11,
        "dic" | "diciembre" => 12,
        // en
        "jan" | "january" => 1, "february" => 2, "march" => 3, "apr" | "april" => 4, "june" => 6, "july" => 7,
        "aug" | "august" => 8, "september" => 9, "october" => 10, "november" => 11, "dec" | "december" => 12,
        // fr
        "janv" | "janvier" => 1, "fevr" | "fevrier" => 2, "mars" => 3, "avr" | "avril" => 4, "mai" => 5,
        "juin" => 6, "juil" | "juillet" => 7, "aout" => 8, "septembre" => 9, "octobre" => 10, "novembre" => 11,
        "decembre" => 12,
        // it
        "gen" | "gennaio" => 1, "febbraio" => 2, "aprile" => 4, "maggio" | "mag" => 5, "giu" | "giugno" => 6,
        "lug" | "luglio" => 7, "set" | "settembre" => 9, "ott" | "ottobre" => 10, "dicembre" => 12,
        // pt
        "fev" | "fevereiro" => 2, "marco" => 3, "maio" => 5, "junho" => 6, "julho" => 7, "setembro" => 9,
        "out" | "outubro" => 10, "dez" | "dezembro" => 12, "janeiro" => 1, "novembro" => 11,
        // de
        "januar" => 1, "februar" => 2, "marz" => 3, "juni" => 6, "juli" => 7, "okt" | "oktober" => 10,
        "dezember" => 12,
        // ca
        "gener" => 1, "febrer" => 2, "marc" => 3, "maig" => 5, "juny" => 6, "juliol" => 7, "desembre" => 12,
        _ => return None,
    })
}

fn anio(s: &str) -> Option<i64> {
    let a = ent(s)?;
    Some(if a < 100 { a + 2000 } else { a })
}

fn iso(y: i64, mo: i64, d: i64) -> Option<String> {
    if !((1..=12).contains(&mo) && (1..=31).contains(&d) && (1990..=2100).contains(&y)) {
        return None;
    }
    Some(format!("{y:04}-{mo:02}-{d:02}"))
}

/// Texto de fecha impreso -> 'AAAA-MM-DD'. mes_primero: formato EE. UU. (MM/DD/AAAA) cuando es ambiguo.
pub fn fecha(v: Option<&Value>, mes_primero: bool) -> Option<String> {
    let s = match v {
        None | Some(Value::Null) => return None,
        Some(x) => py_str(x),
    };
    let t = sin_tildes(&s).to_lowercase();
    let t = t.trim();
    if let Some(m) = re!(r"(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})").captures(t) {
        return iso(ent(&m[1])?, ent(&m[2])?, ent(&m[3])?);
    }
    if let Some(m) = re!(r"(\d{1,2})\s*[-/.]\s*(\d{1,2})\s*[-/.]\s*(\d{2,4})").captures(t) {
        let (a, b, y) = (ent(&m[1])?, ent(&m[2])?, anio(&m[3])?);
        let (d, mo) = if a > 12 || (b <= 12 && !mes_primero) { (a, b) } else { (b, a) };
        return iso(y, mo, d);
    }
    let m = re!(r"[a-z]+").find_iter(t).find_map(|w| mes(w.as_str()))?;
    let nums: Vec<&str> = re!(r"\d+").find_iter(t).map(|x| x.as_str()).collect();
    let anios: Vec<&&str> = nums.iter().filter(|n| n.chars().count() == 4).collect();
    let dias: Vec<&&str> = nums.iter().filter(|n| n.chars().count() <= 2).collect();
    if !anios.is_empty() && !dias.is_empty() {
        return iso(ent(anios[0])?, m, ent(dias[0])?);
    }
    if dias.len() >= 2 {
        return iso(anio(dias[1])?, m, ent(dias[0])?); // 13-FEB-23
    }
    None
}

/// Quita separadores; quita el prefijo ES de un NIF español; deja el prefijo de un IVA extranjero.
pub fn nif(v: Option<&Value>) -> Option<String> {
    let s = match v {
        None | Some(Value::Null) => return None,
        Some(x) => py_str(x),
    };
    let t = re!(r"[\s.\-/]").replace_all(&s, "").to_uppercase();
    if t.starts_with("ES") && re!(r"\AES([A-Z]\d{7}[A-Z0-9]|\d{8}[A-Z]|[XYZ]\d{7}[A-Z])\z").is_match(&t) {
        return Some(t[2..].to_string());
    }
    Some(t)
}

/// Un IVA extranjero impreso sin prefijo se guarda con el prefijo del país (convención de la verdad).
pub fn nif_pais(t: Option<String>, pais: Option<&Value>) -> Option<String> {
    if let (Some(x), Some(Value::String(p))) = (&t, pais) {
        if !x.is_empty() && !p.is_empty() && p != "ES" && re!(r"\A\d[\dA-Z]*\z").is_match(x) {
            return Some(format!("{}{x}", if p == "GR" { "EL" } else { p }));
        }
    }
    t
}

/// `", ".join(v) if isinstance(v, list) else v`
fn une(v: Option<&Value>) -> Value {
    match v {
        Some(Value::Array(a)) => Value::String(a.iter().map(py_str).collect::<Vec<_>>().join(", ")),
        Some(x) => x.clone(),
        None => Value::Null,
    }
}

/// Salida del modelo (objeto con claves cortas) -> campos del esquema v2.
pub fn campos(o: &Map<String, Value>) -> Value {
    let g = |k: &str| o.get(k);
    let crudo = |k: &str| o.get(k).cloned().unwrap_or(Value::Null);
    let mp = false; // en el generador todas las fechas numéricas van con el día primero
    let es = Value::String("ES".into());

    // (tipo, base, cuota)
    let ivas: Vec<(Option<f64>, Option<f64>, Option<f64>)> = iterar(g("iva"))
        .iter()
        .map(|ln| match ln {
            Value::Array(a) => (num(a.get(1)), num(a.get(0)), num(a.get(2))),
            _ => (None, None, None),
        })
        .collect();
    let recargo: Vec<Value> = iterar(g("re"))
        .iter()
        .filter_map(|r| match r {
            Value::Array(a) if a.len() == 2 => Some(json!({"tipo": num(a.get(0)), "cuota": num(a.get(1))})),
            _ => None,
        })
        .collect();
    let retencion = match g("ret") {
        Some(Value::Array(a)) if a.len() == 2 => json!({"tipo": num(a.get(0)), "importe": num(a.get(1))}),
        _ => Value::Null,
    };
    let pais = if o.contains_key("pp") { g("pp") } else { Some(&es) };
    let f = fecha(g("f"), mp);
    let mut fo = fecha(g("fo"), mp);
    if fo.is_some() && fo == f {
        fo = None; // la fecha de operación solo se consigna si es distinta de la de expedición
    }

    let mut c = Map::new();
    c.insert("tipo".into(), crudo("t"));
    c.insert("numero".into(), crudo("n"));
    c.insert("fecha".into(), json!(f));
    c.insert("fecha_operacion".into(), json!(fo));
    c.insert("rectifica_a".into(), crudo("ra"));
    c.insert("proveedor".into(), crudo("p"));
    c.insert("proveedor_nif".into(), json!(nif_pais(nif(g("pn")), pais)));
    c.insert("proveedor_pais".into(), pais.cloned().unwrap_or(Value::Null));
    c.insert("cliente_nombre".into(), crudo("cn"));
    c.insert("cliente_nif".into(), json!(nif(g("cnif"))));
    c.insert("cliente_domicilio".into(), une(g("cd")));
    c.insert("moneda".into(), if o.contains_key("m") { crudo("m") } else { json!("EUR") });
    c.insert(
        "iva".into(),
        Value::Array(ivas.iter().map(|(t, b, q)| json!({"tipo": t, "base": b, "cuota": q})).collect()),
    );
    c.insert(
        "iva_desglosado".into(),
        if o.contains_key("d") { crudo("d") } else { json!(ivas.iter().any(|x| x.2.is_some())) },
    );
    c.insert(
        "iva_pais".into(),
        if o.contains_key("ip") {
            crudo("ip")
        } else if ivas.is_empty() {
            Value::Null
        } else {
            json!("ES")
        },
    );
    c.insert("recargo".into(), Value::Array(recargo));
    c.insert("retencion".into(), retencion);
    c.insert("total".into(), json!(num(g("tot"))));
    c.insert("tipo_cambio".into(), json!(num(g("tc"))));
    c.insert("exencion".into(), crudo("ex"));
    c.insert("inversion_sujeto_pasivo".into(), json!(verdadero(g("isp"))));
    c.insert("criterio_caja".into(), json!(verdadero(g("cc"))));
    c.insert("regimen_especial".into(), crudo("reg"));
    c.insert("numero_dua".into(), crudo("dua"));
    c.insert("concepto".into(), crudo("con"));
    c.insert("categoria".into(), crudo("cat"));
    c.insert("medio_pago".into(), crudo("mp"));
    c.insert("fecha_pago".into(), json!(fecha(g("fp"), mp)));
    c.insert("localidad".into(), crudo("loc"));
    c.insert("direccion_suministro".into(), une(g("ds")));
    Value::Object(c)
}

// ---------------------------------------------------------------- filtro de revisión

/// Texto del modelo -> objeto JSON (también si trae algo antes o después de las llaves).
pub fn parsea(s: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(s) {
        Ok(Value::Object(m)) => Some(m),
        Ok(_) => None,
        Err(_) => {
            let (i, j) = (s.find('{')?, s.rfind('}')?);
            if j < i {
                return None;
            }
            match serde_json::from_str::<Value>(&s[i..=j]) {
                Ok(Value::Object(m)) => Some(m),
                _ => None,
            }
        }
    }
}

/// Letra o dígito de control de DNI, NIE y CIF. Lo extranjero o de otro formato no se comprueba.
pub fn nif_valido(s: Option<&str>) -> bool {
    let s = match s {
        None => return true,
        Some(x) if x.is_empty() => return true,
        Some(x) => x.to_uppercase(),
    };
    let b = s.as_bytes();
    const L: &[u8] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    if re!(r"\A[0-9]{8}[A-Z]\z").is_match(&s) {
        return L[(s[..8].parse::<u64>().unwrap() % 23) as usize] == b[8];
    }
    if re!(r"\A[XYZ][0-9]{7}[A-Z]\z").is_match(&s) {
        let n = format!("{}{}", "XYZ".find(&s[..1]).unwrap(), &s[1..8]);
        return L[(n.parse::<u64>().unwrap() % 23) as usize] == b[8];
    }
    if re!(r"\A[ABCDEFGHJKLMNPQRSUVW][0-9]{7}[0-9A-J]\z").is_match(&s) {
        let d: Vec<u32> = s[1..8].bytes().map(|x| (x - b'0') as u32).collect();
        let par = d[1] + d[3] + d[5];
        let imp: u32 = [0, 2, 4, 6].iter().map(|&i| (2 * d[i]) / 10 + (2 * d[i]) % 10).sum();
        let c = ((10 - (par + imp) % 10) % 10) as usize;
        return b[8] == b'0' + c as u8 || b[8] == b"JABCDEFGHI"[c];
    }
    true
}

const IMPORTES: [&str; 6] = ["base", "iva_cuota", "total", "retencion_cuota", "recargo_cuota", "tipo_cambio"];

/// Sin tildes ni espacios y en mayúsculas.
fn norm(s: &str) -> String {
    re!(r"\s+").replace_all(&sin_tildes(s), "").to_uppercase()
}

fn clave4(v: f64) -> i64 {
    (v.abs() * 10000.0).round() as i64
}

/// Todos los importes que aparecen en el texto.
fn numeros(texto: &str) -> HashSet<i64> {
    re!(r"-?\d{1,3}(?:[.,\s]\d{3})*(?:[.,]\d{1,4})|-?\d+(?:[.,]\d{1,4})?")
        .find_iter(texto)
        .filter_map(|m| num_txt(&m.as_str().replace(' ', "")))
        .map(clave4)
        .collect()
}

/// ¿Aparece el dato en el texto leído? Importes por valor; textos sin tildes ni espacios.
fn presente(clave: &str, valor: &str, texto: &str, n: &str, nums: &mut Option<HashSet<i64>>) -> bool {
    let base = clave.split('@').next().unwrap_or(clave);
    if IMPORTES.contains(&base) {
        if let Some(v) = num_txt(valor) {
            let conjunto = nums.get_or_insert_with(|| numeros(texto));
            return conjunto.contains(&clave4(v)) || n.contains(&norm(valor));
        }
    }
    n.contains(&norm(valor))
}

/// Filtro de revisión: (true, "ok") si el resultado pasa todas las comprobaciones baratas; si no, (false, motivo).
/// `o`: salida del modelo ya parseada; `c`: sus campos v2; `texto`: el texto que recibió el modelo.
pub fn aceptado(o: Option<&Map<String, Value>>, c: &Value, texto: &str) -> (bool, String) {
    let o = match o {
        None => return (false, "json".into()),
        Some(o) => o,
    };
    if !verdadero(c.get("proveedor")) || !verdadero(c.get("fecha")) || c.get("total").map_or(true, Value::is_null) {
        return (false, "faltan".into());
    }
    let n = norm(texto);
    let mut nums = None;
    for (k, clave) in [("p", "proveedor"), ("pn", "proveedor_nif"), ("n", "numero"), ("tot", "total"),
                       ("f", "fecha"), ("cnif", "cliente_nif")] {
        if let Some(Value::String(v)) = o.get(k) {
            if !v.is_empty() && !presente(clave, v, texto, &n, &mut nums) {
                return (false, format!("no_en_ocr:{k}"));
            }
        }
    }
    if !nif_valido(c.get("proveedor_nif").and_then(Value::as_str))
        || !nif_valido(c.get("cliente_nif").and_then(Value::as_str))
    {
        return (false, "nif".into());
    }
    if let Some(Value::Array(ivas)) = c.get("iva") {
        for ln in ivas {
            let x = |k: &str| ln.get(k).and_then(Value::as_f64);
            if let (Some(b), Some(t), Some(q)) = (x("base"), x("tipo"), x("cuota")) {
                if (b * t / 100.0 - q).abs() > 0.02 + 0.0005 * b.abs() {
                    return (false, "cuentas_iva".into());
                }
            }
        }
    }
    (true, "ok".into())
}

/// Todo junto: texto del modelo + texto leído -> objeto con los campos v2, si se acepta y por qué.
pub fn procesa(salida_modelo: &str, texto: &str) -> Value {
    let o = parsea(salida_modelo);
    let c = o.as_ref().map(campos).unwrap_or_else(|| Value::Object(Map::new()));
    let (ok, motivo) = aceptado(o.as_ref(), &c, texto);
    json!({"campos": c, "aceptado": ok, "motivo": motivo})
}
