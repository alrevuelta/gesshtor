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
use unicode_normalization::UnicodeNormalization;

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
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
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
    num_de(s, true)
}

/// Cifras árabes, devanagari y de ancho completo, y sus separadores, a los normales.
fn cifras(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '٠'..='٩' => (b'0' + (c as u32 - '٠' as u32) as u8) as char,
            '۰'..='۹' => (b'0' + (c as u32 - '۰' as u32) as u8) as char,
            '०'..='९' => (b'0' + (c as u32 - '०' as u32) as u8) as char,
            '０'..='９' => (b'0' + (c as u32 - '０' as u32) as u8) as char,
            '٫' | '．' => '.',
            '٬' | '،' | '，' => ',',
            '−' | '–' | '－' => '-',
            _ => c,
        })
        .collect()
}

/// dinero: un solo separador con exactamente 3 cifras detrás son miles («12.500 €»); si no (porcentajes, tipos de
/// cambio), es decimal («8.875 %»).
pub fn num_de(s: &str, dinero: bool) -> Option<f64> {
    let t = cifras(s);
    let t = re!(r"(\d)\s*\([^()]*\d.*$").replace(&t, "$1").into_owned(); // «USD 4,630.00 (approx. EUR 4,000)»: el primero
    let neg = re!(r"-\s*[^\d\s]{0,4}\s*\d|\(\s*[^\d\s]{0,4}\s*\d.*\)|\d\s*-\s*$").is_match(&t) && !re!(r"\d-\d").is_match(&t);
    let t = re!(r"(\d)-(\d\d)([^\d]*)$").replace(&t, "$1.$2$3").into_owned(); // «46-20»: el OCR leyó el punto como guion
    let t = re!(r"[^\d.,]").replace_all(&t, "").into_owned();
    let t = t.trim_matches(|c| c == '.' || c == ',').to_string();
    if !re!(r"\d").is_match(&t) {
        return None;
    }
    let t = if t.contains(',') && t.contains('.') {
        if t.rfind(',') > t.rfind('.') {
            t.replace('.', "").replace(',', ".")
        } else {
            t.replace(',', "")
        }
    } else {
        let sep = if t.contains(',') { ',' } else { '.' };
        let partes: Vec<&str> = t.split(sep).collect();
        if let [a, b] = partes[..] {
            let miles = dinero && b.len() == 3 && (1..=3).contains(&a.len()) && !a.trim_matches('0').is_empty();
            if miles { format!("{a}{b}") } else { format!("{a}.{b}") }
        } else if let [medio @ .., b] = &partes[..] {
            // «1,234,50»: el OCR leyó igual los miles y los decimales
            let decimales = b.len() == 2 && medio.len() > 1 && medio[1..].iter().all(|p| p.len() == 3);
            if decimales { format!("{}.{b}", medio.concat()) } else { partes.concat() }
        } else {
            partes.concat()
        }
    };
    let v: f64 = t.parse().ok()?;
    Some(if neg { -v } else { v })
}

fn pct(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::String(s)) => num_de(s, false),
        otro => num(otro),
    }
}

fn mes(w: &str) -> Option<i64> {
    let w = w.trim_end_matches('.');
    let m = match w {
        "ene" | "enero" | "jan" | "january" | "janv" | "janvier" | "gen" | "gennaio" | "janeiro" | "januar" | "gener" | "xaneiro" | "xan" | "januari" | "stycznia" | "ianuarie" | "يناير" | "जनवरी" => 1,
        "feb" | "febrero" | "february" | "fevr" | "fevrier" | "febbraio" | "fev" | "fevereiro" | "februar" | "febrer" | "febreiro" | "februari" | "lutego" | "februarie" | "فبراير" | "फरवरी" | "फ़रवरी" => 2,
        "mar" | "marzo" | "march" | "mars" | "marco" | "marz" | "marc" | "marzal" | "maart" | "mrt" | "marca" | "martie" | "مارس" | "मार्च" => 3,
        "abr" | "abril" | "apr" | "april" | "avr" | "avril" | "aprile" | "kwietnia" | "aprilie" | "أبريل" | "ابريل" | "إبريل" | "अप्रैल" => 4,
        "may" | "mayo" | "mai" | "maggio" | "mag" | "maio" | "maig" | "mei" | "maj" | "maja" | "مايو" | "ماي" | "मई" => 5,
        "jun" | "junio" | "june" | "juin" | "giu" | "giugno" | "junho" | "juni" | "juny" | "xuno" | "xun" | "czerwca" | "iunie" | "يونيو" | "जून" => 6,
        "jul" | "julio" | "july" | "juil" | "juillet" | "lug" | "luglio" | "julho" | "juli" | "juliol" | "xullo" | "xul" | "lipca" | "iulie" | "يوليو" | "يوليوز" | "जुलाई" => 7,
        "ago" | "agosto" | "agost" | "aug" | "august" | "aout" | "augustus" | "augusti" | "sierpnia" | "أغسطس" | "اغسطس" | "غشت" | "अगस्त" => 8,
        "sep" | "sept" | "septiembre" | "setiembre" | "september" | "septembre" | "set" | "settembre" | "setembro" | "setembre" | "wrzesnia" | "septembrie" | "سبتمبر" | "شتنبر" | "सितंबर" | "सितम्बर" => 9,
        "oct" | "octubre" | "october" | "octobre" | "ott" | "ottobre" | "out" | "outubro" | "okt" | "oktober" | "pazdziernika" | "octombrie" | "أكتوبر" | "اكتوبر" | "अक्टूबर" | "अक्तूबर" => 10,
        "nov" | "noviembre" | "november" | "novembre" | "novembro" | "listopada" | "noiembrie" | "نوفمبر" | "نونبر" | "नवंबर" | "नवम्बर" => 11,
        "dic" | "diciembre" | "dec" | "december" | "decembre" | "dicembre" | "dez" | "dezembro" | "dezember" | "desembre" | "decembro" | "grudnia" | "decembrie" | "ديسمبر" | "دجنبر" | "दिसंबर" | "दिसम्बर" => 12,
        _ => 0,
    };
    if m > 0 {
        return Some(m);
    }
    // euskera: el mes lleva terminaciones («martxoaren 5a»)
    const EU: &[(&str, i64)] = &[
        ("urtarril", 1),
        ("otsail", 2),
        ("martxo", 3),
        ("apiril", 4),
        ("maiatz", 5),
        ("ekain", 6),
        ("uztail", 7),
        ("abuztu", 8),
        ("irail", 9),
        ("urria", 10),
        ("urriko", 10),
        ("azaro", 11),
        ("abendu", 12),
    ];
    EU.iter().find(|(k, _)| w.starts_with(k)).map(|x| x.1)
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

/// Fecha impresa -> 'AAAA-MM-DD'; si es imposible, se prueba deshaciendo el 0 leído como 8 u «0» por «o».
pub fn fecha(v: Option<&Value>, mes_primero: bool) -> Option<String> {
    if let Some(f) = fecha_tal_cual(v, mes_primero) {
        return Some(f);
    }
    let mut t = sin_tildes(&cifras(v?.as_str()?)).to_lowercase();
    for (a, b) in [("0ct", "oct"), ("ag0", "ago"), ("n0v", "nov"), ("0tt", "ott"), ("0kt", "okt"), ("0ut", "out"), ("ag0st0", "agosto")] {
        t = t.replace(a, b);
    }
    // el 0 con raya se lee 8: solo se toca lo que no puede ser una fecha (mes o día 81-89, día 38, año 28xx)
    let t = re!(r"[0-9]+").replace_all(&t, |m: &regex::Captures| {
        let n = &m[0];
        match n.len() {
            2 if n.starts_with('8') && !n.ends_with('0') => format!("0{}", &n[1..]),
            2 if n == "38" => "30".into(),
            4 if n.starts_with("28") => format!("20{}", &n[2..]),
            _ => n.to_string(),
        }
    });
    fecha_tal_cual(Some(&json!(t)), mes_primero)
        .or_else(|| fecha_tal_cual(Some(&json!(re!(r"([-/.])18([-/.])").replace_all(&t, "${1}10${2}"))), mes_primero))
}

/// Texto de fecha impreso -> 'AAAA-MM-DD'. mes_primero: formato EE. UU. (MM/DD/AAAA) cuando es ambiguo.
fn fecha_tal_cual(v: Option<&Value>, mes_primero: bool) -> Option<String> {
    let s = match v {
        None | Some(Value::Null) => return None,
        Some(x) => py_str(x),
    };
    let t = sin_tildes(&cifras(&s)).to_lowercase();
    let t = t.trim();
    if let Some(m) = re!(r"(\d{2,4})\s*年\s*(\d{1,2})\s*月\s*(\d{1,2})").captures(t) {
        let y = ent(&m[1])?;
        let y = if y > 1900 { y } else if y > 99 { y + 1911 } else { y + 2000 }; // 民國113年 = 2024
        return iso(y, ent(&m[2])?, ent(&m[3])?);
    }
    if let Some(m) = re!(r"(\d{4})\s*[-/.]\s*(\d{1,2})\s*[-/.]\s*(\d{1,2})").captures(t) {
        return iso(ent(&m[1])?, ent(&m[2])?, ent(&m[3])?);
    }
    if let Some(m) = re!(r"(\d{1,2})\s*[-/.]\s*(\d{1,2})\s*[-/.]\s*(\d{2,4})").captures(t) {
        let (a, b, y) = (ent(&m[1])?, ent(&m[2])?, anio(&m[3])?);
        let (d, mo) = if a > 12 || (b <= 12 && !mes_primero) { (a, b) } else { (b, a) };
        return iso(y, mo, d);
    }
    let m = re!(r"[\s\d.,;:/()'’\-]+").split(t).find_map(mes)?;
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
    let t = re!(r"\A(NIF|CIF|DNI|NIE):?").replace(&t, "").into_owned();
    if let Some(m) = re!(r"\A(?:ES)?([A-Z]\d{7}[A-Z0-9]|\d{8}[A-Z]|[XYZ]\d{7}[A-Z])(TEL|TLF|TFNO|TFN|TF|FAX)").captures(&t) {
        return Some(m[1].to_string()); // pegado al teléfono
    }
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
    let mp = g("pp").and_then(Value::as_str) == Some("US"); // 03/04/2025 en EE. UU. es 4 de marzo
    let es = Value::String("ES".into());

    // (tipo, base, cuota)
    let ivas: Vec<(Option<f64>, Option<f64>, Option<f64>)> = iterar(g("iva"))
        .iter()
        .map(|ln| match ln {
            Value::Array(a) => (pct(a.get(1)), num(a.get(0)), num(a.get(2))),
            _ => (None, None, None),
        })
        .collect();
    let recargo: Vec<Value> = iterar(g("re"))
        .iter()
        .filter_map(|r| match r {
            Value::Array(a) if a.len() == 2 => Some(json!({"tipo": pct(a.get(0)), "cuota": num(a.get(1))})),
            _ => None,
        })
        .collect();
    let retencion = match g("ret") {
        Some(Value::Array(a)) if a.len() == 2 => json!({"tipo": pct(a.get(0)), "importe": num(a.get(1))}),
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
    // nueve cifras sin letra que empiezan por 6-9 no son un NIF español: es un teléfono mal copiado
    let pn = nif_pais(nif(g("pn")), pais);
    let tel = pais == Some(&es) && pn.as_deref().is_some_and(|x| re!(r"\A[6-9][0-9]{8}\z").is_match(x));
    c.insert("proveedor_nif".into(), json!(pn.filter(|_| !tel)));
    c.insert("proveedor_pais".into(), pais.cloned().unwrap_or(Value::Null));
    c.insert("cliente_nombre".into(), crudo("cn"));
    c.insert("cliente_nif".into(), json!(nif(g("cnif"))));
    c.insert("cliente_domicilio".into(), une(g("cd")));
    c.insert(
        "cliente_pais".into(),
        if !verdadero(g("cn")) { Value::Null } else if o.contains_key("cp") { crudo("cp") } else { json!("ES") },
    );
    c.insert("moneda".into(), if o.contains_key("m") { crudo("m") } else { json!("EUR") });
    c.insert(
        "impuesto".into(),
        if ivas.is_empty() { Value::Null } else if o.contains_key("imp") { crudo("imp") } else { json!("IVA") },
    );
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
    c.insert("tipo_cambio".into(), json!(pct(g("tc"))));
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

/// Primera letra que debe tener el NIF español de quien se llama así (S.L. B, S.A. A, C.B. E, S.Coop. F).
fn letra(nombre: Option<&Value>) -> Option<char> {
    let n = nombre.and_then(Value::as_str)?.trim().to_uppercase();
    if re!(r"\bS\.?\s?L\.?\s?(U|L|P|N\.?E)?\.?$").is_match(&n) {
        Some('B')
    } else if re!(r"\bS\.?\s?A\.?\s?U?\.?$").is_match(&n) {
        Some('A')
    } else if re!(r"\bC\.?\s?B\.?$").is_match(&n) {
        Some('E')
    } else if re!(r"\bS\.?\s?COOP\.?$").is_match(&n) {
        Some('F')
    } else {
        None
    }
}

/// NIF del emisor y del cliente cambiados entre sí: se nota por la letra de la forma jurídica.
fn descruza(c: &mut Value) {
    let es = |k: &str| {
        let t = c.get(k).and_then(Value::as_str)?;
        re!(r"\A(?:[A-Z][0-9]{7}[A-Z0-9]|[0-9]{8}[A-Z])\z").is_match(t).then(|| t.to_string())
    };
    let (Some(a), Some(b)) = (es("proveedor_nif"), es("cliente_nif")) else { return };
    let (x, y) = (letra(c.get("proveedor")), letra(c.get("cliente_nombre")));
    let vale = |n: &str, l: Option<char>| l.is_none() || n.chars().next() == l;
    if (!vale(&a, x) || !vale(&b, y)) && vale(&b, x) && vale(&a, y) {
        c["proveedor_nif"] = json!(b);
        c["cliente_nif"] = json!(a);
    }
}

/// Una retención del 15, 7, 2 o 1 % es de IRPF (RD 439/2007, art. 95): quien factura es una persona. Si el modelo pone
/// de emisor a una S.L. o S.A. y de cliente a la persona, están cambiados.
fn retenido(c: &mut Value) {
    let nif = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (a, b) = (nif("proveedor_nif"), nif("cliente_nif"));
    let irpf = c["retencion"]["tipo"].as_f64().is_some_and(|t| [15.0, 7.0, 2.0, 1.0].contains(&t));
    if irpf && re!(r"\A[AB][0-9]{8}\z").is_match(&a) && re!(r"\A(?:[0-9]{8}[A-Z]|[XYZ][0-9]{7}[A-Z])\z").is_match(&b) {
        c["proveedor_nif"] = json!(b);
        c["cliente_nif"] = json!(a);
        let (p, n) = (c["proveedor"].take(), c["cliente_nombre"].take());
        c["proveedor"] = n;
        c["cliente_nombre"] = p;
        c["cliente_domicilio"] = Value::Null;
    }
}

/// Una moneda que solo acompaña a importes cero («0,00 US$») no es la del documento si otra acompaña a los demás.
fn moneda_cero(c: &mut Value, texto: &str) {
    let iso = |s: &str| match s {
        "€" | "EUR" => "EUR",
        "£" | "GBP" => "GBP",
        _ => "USD",
    };
    let (mut con, mut cero) = (Vec::new(), Vec::new());
    let mut apunta = |importe: &str, m: &str| {
        let v = if importe.contains(|d: char| ('1'..='9').contains(&d)) { &mut con } else { &mut cero };
        if !v.contains(&iso(m)) {
            v.push(iso(m));
        }
    };
    for m in re!(r"([0-9][0-9.,]*) ?(€|EUR|US\$|USD|£|GBP)").captures_iter(texto) {
        apunta(&m[1], &m[2]);
    }
    for m in re!(r"(€|EUR|US\$|USD|£|GBP) ?([0-9][0-9.,]*)").captures_iter(texto) {
        apunta(&m[2], &m[1]);
    }
    let Some(actual) = c.get("moneda").and_then(Value::as_str) else { return };
    if con.len() == 1 && cero.contains(&actual) && !con.contains(&actual) {
        c["moneda"] = json!(con[0]);
    }
}

/// Total sin decimales («170») cuando el mismo importe sale al menos dos veces con ellos («1.70») y nunca «170.00» ni «2.100»;
/// los porcentajes («21,00 %») no cuentan.
fn punto_perdido(c: &mut Value, texto: &str) {
    let Some(v) = c.get("total").and_then(Value::as_f64).filter(|v| v.abs() >= 100.0 && v.fract() == 0.0) else { return };
    let t = cifras(texto);
    let importes: Vec<(String, bool)> = re!(r"([0-9][0-9.,]*[.,][0-9]+) {0,3}(%?)")
        .captures_iter(&t)
        .map(|m| (m[1].to_string(), !m[2].is_empty()))
        .collect();
    let n: Vec<f64> = importes
        .iter()
        .filter(|(m, pct)| !pct && m.rsplit(['.', ',']).next().is_some_and(|d| d.len() == 2))
        .filter_map(|(m, _)| num_txt(m))
        .collect();
    let impreso = importes.iter().any(|(m, _)| num_txt(m) == Some(v.abs()));
    let menor = |v: f64| v / 100.0;
    if !impreso && n.iter().filter(|x| **x == menor(v.abs())).count() >= 2 {
        c["total"] = json!(menor(v));
    }
}

/// Cuadra el impuesto con lo impreso: si falta la base (o no sale la cuenta) y en el texto hay UN solo importe que da
/// esa cuota con ese tipo, es la base; igual con el tipo, entre los porcentajes impresos. Nunca inventa un número.
pub fn completa(c: &mut Value, texto: &str) {
    descruza(c);
    retenido(c);
    moneda_cero(c, texto);
    punto_perdido(c, texto);
    let es = c["proveedor_pais"] == "ES";
    let gasto = matches!(c["tipo"].as_str(), Some("tique" | "factura" | "rectificativa"));
    if es && gasto && !verdadero(c.get("iva")) && !verdadero(c.get("exencion")) && !verdadero(c.get("inversion_sujeto_pasivo")) {
        let mut m = re!(r"(?i)i\.?v\.?a\.?(?: ([a-z]+)\.?)? incl").captures_iter(texto);
        if m.any(|m| m.get(1).map_or(true, |x| x.as_str().to_lowercase() != "no")) {
            c["iva"] = json!([{"tipo": null, "base": null, "cuota": null}]);
            c["impuesto"] = json!("IVA");
            c["iva_pais"] = json!("ES");
        }
    }
    let espanol = es && c["impuesto"] == "IVA";
    let t = cifras(texto);
    let unico = |v: Vec<f64>| (!v.is_empty() && v.iter().all(|x| *x == v[0])).then(|| v[0]);
    let Some(ivas) = c.get_mut("iva").and_then(Value::as_array_mut) else { return };
    for ln in ivas {
        let x = |k: &str| ln.get(k).and_then(Value::as_f64);
        let (b, mut ti, q) = (x("base"), x("tipo"), x("cuota"));
        let Some(q) = q.filter(|q| *q != 0.0) else { continue };
        if let (true, Some(b), Some(r)) = (espanol, b, ti.filter(|t| *t != 0.0)) {
            if b.abs() >= 1.0 && (b * r / 100.0 - q).abs() > 0.02 + 0.0005 * b.abs() {
                // «18 %» que es 10 %: manda la cuenta
                let v: Vec<f64> = [4.0, 10.0, 21.0].into_iter().filter(|n| (b.abs() * n / 100.0 - q.abs()).abs() < 0.0051).collect();
                if v.len() == 1 {
                    ti = Some(v[0]);
                    ln["tipo"] = json!(v[0]);
                }
            }
        }
        match (b, ti) {
            (b, Some(ti)) if ti != 0.0 && b.map_or(true, |b| (b * ti / 100.0 - q).abs() > 0.02 + 0.0005 * b.abs()) => {
                let v = re!(r"\d[\d.,]*\d|\d").find_iter(&t).filter_map(|m| num_txt(m.as_str()));
                if let Some(n) = unico(v.filter(|n| (n * ti / 100.0 - q.abs()).abs() < 0.0051).collect()) {
                    ln["base"] = json!(if q < 0.0 { -n } else { n });
                }
            }
            (Some(b), None) if b != 0.0 => {
                let v = re!(r"(\d+(?:[.,]\d+)?)\s*%").captures_iter(&t).filter_map(|m| num_de(&m[1], false));
                if let Some(n) = unico(v.filter(|n| (b.abs() * n / 100.0 - q.abs()).abs() < 0.0051).collect()) {
                    ln["tipo"] = json!(n);
                }
            }
            _ => {}
        }
    }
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
    n.contains(&norm(valor)) || (clave == "proveedor" && en_varias_lineas(&norm(valor), texto))
}

/// ¿El nombre está partido en dos o tres líneas, con otra columna por medio? («ACME ASESORES,   Cliente» y debajo
/// «S.L.   OTRA, S.A.»). Cada trozo tiene que estar en una columna, en orden y en líneas seguidas.
fn en_varias_lineas(nombre: &str, texto: &str) -> bool {
    let filas: Vec<Vec<String>> = texto.lines().map(|l| l.split("   ").map(norm).filter(|c| !c.is_empty()).collect()).collect();
    // Lo que queda del nombre tiene que empezar en la fila `i`.
    fn sigue(resto: &str, filas: &[Vec<String>], i: usize, quedan: usize) -> bool {
        filas.get(i).is_some_and(|f| {
            f.iter().any(|c| {
                c.starts_with(resto) || (quedan > 0 && resto.strip_prefix(c.as_str()).is_some_and(|r| sigue(r, filas, i + 1, quedan - 1)))
            })
        })
    }
    // El primer trozo puede ir detrás de un rótulo («Emisor: ACME ASESORES,»); de menos de 4 letras no vale.
    nombre.char_indices().skip(4).any(|(k, _)| {
        filas.iter().enumerate().any(|(i, f)| f.iter().any(|c| c.ends_with(&nombre[..k])) && sigue(&nombre[k..], &filas, i + 1, 1))
    })
}

/// Filtro de revisión: (true, "ok") si el resultado pasa todas las comprobaciones baratas; si no, (false, motivo).
/// `o`: salida del modelo ya parseada; `c`: sus campos v2; `texto`: el texto que recibió el modelo.
pub fn aceptado(o: Option<&Map<String, Value>>, c: &Value, texto: &str) -> (bool, String) {
    let o = match o {
        None => return (false, "json".into()),
        Some(o) => o,
    };
    if matches!(o.get("t").and_then(Value::as_str), Some("otro" | "no_vale" | "recibo")) {
        return (false, "no_es_factura".into());
    }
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
    let mut c = o.as_ref().map(campos).unwrap_or_else(|| Value::Object(Map::new()));
    completa(&mut c, texto);
    let (ok, motivo) = aceptado(o.as_ref(), &c, texto);
    json!({"campos": c, "aceptado": ok, "motivo": motivo})
}
