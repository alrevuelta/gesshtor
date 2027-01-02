//! Genera `crates/autonomo/tests/dorados.rs`: los datos de prueba de gesshtor construidos con la API del crate nuevo y, al
//! lado, lo que calculó gesshtor (`gesshtor-impuestos`) con tolerancia cero. Así el oráculo queda congelado en el crate
//! aunque el cálculo viejo se borre cuando gesshtor use el crate.
use autonomo_es as n;
use gesshtor_impuestos::dominio::{self, Datos};
use gesshtor_impuestos::hacienda::{irpf, modelo::Memo, modelo_130, modelo_303, modelo_390, Trimestral};
use std::fmt::Write;

fn cent(x: f64) -> i64 {
    (x.signum() * (x.abs() * 100.0 + 1e-7).round()) as i64
}

fn casillas(c: &dominio::Casillas) -> String {
    casillas_sin(c, &[])
}

fn casillas_sin(c: &dominio::Casillas, sin: &[u32]) -> String {
    let v: Vec<String> = c.iter().filter(|(k, x)| cent(**x) != 0 && !sin.contains(k)).map(|(k, x)| format!("({k}, {})", cent(*x))).collect();
    format!("&[{}]", v.join(", "))
}

fn op(o: n::Operacion) -> &'static str {
    match o {
        n::Operacion::Nacional => "Operacion::Nacional",
        n::Operacion::Ue => "Operacion::Ue",
        n::Operacion::Fuera => "Operacion::Fuera",
        n::Operacion::Exenta => "Operacion::Exenta",
        n::Operacion::SinClasificar => "Operacion::SinClasificar",
    }
}

fn origen(o: n::Origen) -> &'static str {
    match o {
        n::Origen::Espana => "Origen::Espana",
        n::Origen::Ue => "Origen::Ue",
        n::Origen::Fuera => "Origen::Fuera",
        n::Origen::Sin => "Origen::Sin",
    }
}

fn opt<T: std::fmt::Display>(x: Option<T>) -> String {
    x.map_or("None".into(), |v| format!("Some({v})"))
}

fn id_dieta(d: n::Dieta) -> &'static str {
    match d {
        n::Dieta::Es => "es",
        n::Dieta::EsP => "es_p",
        n::Dieta::Ex => "ex",
        n::Dieta::ExP => "ex_p",
    }
}

fn id_tabla(t: Option<n::Tabla>) -> &'static str {
    match t {
        None => "",
        Some(n::Tabla::Informatica) => "informatica",
        Some(n::Tabla::Mobiliario) => "mobiliario",
        Some(n::Tabla::Maquinaria) => "maquinaria",
        Some(n::Tabla::Transporte) => "transporte",
        Some(n::Tabla::Herramientas) => "herramientas",
    }
}

pub fn caso(o: &mut String, nombre: &str, d: &Datos, a: &n::Autonomo) {
    let f = nombre.replace('-', "_");
    writeln!(o, "\nfn {f}() -> Autonomo {{\n    let mut a = Autonomo::new();").unwrap();
    writeln!(o, "    a.vive_en({:?}).actividad({}, {});", a.comunidad(), opt(a.alta().map(|x| format!("fecha({:?})", x.to_string()))), opt(a.baja().map(|x| format!("fecha({:?})", x.to_string())))).unwrap();
    if !a.cambios_de_censo().is_empty() {
        let v: Vec<String> = a.cambios_de_censo().iter().map(|c| format!("CambioCenso {{ fecha: fecha({:?}), alta: {} }}", c.fecha.to_string(), c.alta)).collect();
        writeln!(o, "    a.censo(vec![{}]);", v.join(", ")).unwrap();
    }
    let op_ = a.opciones();
    writeln!(o, "    {{\n        let o = a.opciones_mut();").unwrap();
    writeln!(o, "        o.gdj = {};\n        o.gdj_en_130 = {};", op_.gdj, op_.gdj_en_130).unwrap();
    for (y, v) in &op_.rn_anterior {
        writeln!(o, "        o.rn_anterior.insert({y}, Eur::de_centimos({}));", v.centimos()).unwrap();
    }
    writeln!(o, "        o.m2_vivienda = {:?};\n        o.m2_despacho = {:?};\n        o.personas_salud = {};", op_.m2_vivienda, op_.m2_despacho, op_.personas_salud).unwrap();
    writeln!(o, "        o.compensar_inicial = Eur::de_centimos({});", op_.compensar_inicial.centimos()).unwrap();
    writeln!(o, "        o.exento_130 = Exento130::{:?};\n    }}", op_.exento_130).unwrap();
    for x in a.facturas() {
        let lineas: Vec<String> = x.lineas.iter().map(|l| format!("({}, {})", l.base.centimos(), l.iva.pct().centesimas())).collect();
        let mut extra = String::new();
        if x.numero != x.id {
            write!(extra, "numero: {:?}.into(), ", x.numero).unwrap();
        }
        if !x.cliente.nombre.is_empty() || !x.cliente.nif.is_empty() || x.cliente.pais.is_some() {
            write!(extra, "cliente: cliente({:?}, {:?}, {:?}), ", x.cliente.nombre, x.cliente.nif, x.cliente.pais.map_or(String::new(), |p| p.to_string())).unwrap();
        }
        if let Some(fo) = x.fecha_operacion {
            write!(extra, "fecha_operacion: Some(fecha({:?})), ", fo.to_string()).unwrap();
        }
        if let Some(r) = &x.rectifica {
            write!(extra, "rectifica: Some(Rectifica {{ numero: {:?}.into(), fecha: fecha({:?}) }}), ", r.numero, r.fecha.to_string()).unwrap();
        }
        writeln!(o, "    a.agrega_factura(Factura {{ {extra}..fct({:?}, {:?}, {}, {}, &[{}]) }});", x.id, x.fecha.to_string(), op(x.operacion), x.retencion.centesimas(), lineas.join(", ")).unwrap();
    }
    for g in a.gastos() {
        let mut extra = String::new();
        if !g.proveedor.is_empty() {
            write!(extra, "proveedor: {:?}.into(), ", g.proveedor).unwrap();
        }
        if !g.nif.is_empty() {
            write!(extra, "nif: {:?}.into(), ", g.nif).unwrap();
        }
        writeln!(
            o,
            "    a.agrega_gasto(Gasto {{ {extra}..gst({:?}, {:?}, {:?}, {}, {}, {}, {}, {}, {}, {}, {:?}, {:?}, {}, {}) }});",
            g.id,
            g.fecha.to_string(),
            g.categoria.id(),
            origen(g.origen),
            g.base.centimos(),
            g.iva.pct().centesimas(),
            opt(g.cuota.map(|c| c.centimos())),
            opt(g.p_iva.map(|p| p.centesimas())),
            opt(g.p_irpf.map(|p| p.centesimas())),
            g.p_manual,
            id_dieta(g.dieta),
            id_tabla(g.amort),
            g.iva_no_deducible,
            g.recibo
        )
        .unwrap();
    }
    for ((anio, modelo, periodo), p) in a.presentados() {
        let m = format!("Modelo::M{}", modelo.codigo());
        let q = periodo.map_or("None".to_string(), |q| format!("Some(Trimestre::T{})", q.numero()));
        let c = p.casillas.as_ref().map_or("None".to_string(), |c| format!("Some(casillas(&[{}]))", c.iter().map(|(k, v)| format!("({k}, {})", v.centimos())).collect::<Vec<_>>().join(", ")));
        let neg = p.negativo.map_or("None".to_string(), |x| format!("Some(Negativo::{x:?})"));
        writeln!(o, "    a.presentado({m}, {anio}, {q}, Presentado {{ casillas: {c}, negativo: {neg} }});").unwrap();
    }
    for (y, v) in a.rentas_presentadas() {
        writeln!(o, "    a.renta_presentada({y}, Eur::de_centimos({}));", v.centimos()).unwrap();
    }
    writeln!(o, "    a\n}}").unwrap();

    // Lo que calculó gesshtor.
    let mut e130 = String::new();
    let mut e303 = String::new();
    let mut e390 = String::new();
    let mut acum = String::new();
    for anio in 2020..=2027 {
        for q in 1..=4u32 {
            let c130 = modelo_130::calcular(d, anio, q, &mut Memo::default());
            let c303 = modelo_303::calcular(d, anio, q, &mut Memo::default());
            let a130 = modelo_130::acumulado(d, anio, q);
            if c130.values().any(|x| cent(*x) != 0) {
                writeln!(e130, "    ({anio}, {q}, {}),", casillas(&c130)).unwrap();
            }
            if c303.iter().any(|(k, x)| cent(*x) != 0 && ![2, 5, 8, 65].contains(k)) {
                writeln!(e303, "    ({anio}, {q}, {}),", casillas_sin(&c303, &[2, 5, 8, 65])).unwrap();
            }
            writeln!(acum, "    ({anio}, {q}, {}, {}, {}, {}, {}),", cent(a130.ingresos), cent(a130.retenciones), cent(a130.gastos), cent(a130.gdj), cent(a130.rn)).unwrap();
        }
        let c390 = modelo_390::calcular(d, anio, &mut Memo::default());
        if c390.casillas.values().any(|x| cent(*x) != 0) {
            writeln!(e390, "    ({anio}, {}, &{:?}, {}),", casillas(&c390.casillas), c390.sin_repartir, c390.completo).unwrap();
        }
    }
    let mut estado = String::new();
    let mut cuenta130 = String::new();
    let mut cuenta303 = String::new();
    for anio in 2020..=2027 {
        for q in 1..=4u32 {
            let x = modelo_130::exento(d, anio, q);
            writeln!(
                estado,
                "    Estado {{ anio: {anio}, q: {q}, obligado: {}, se_libra: {}, exento: {}, sugerido: {}, pct: {}, en_actividad: {}, devuelve: {} }},",
                modelo_130::obligado(d, anio, q),
                modelo_130::se_libra(d, anio, q),
                x.exento,
                x.sugerido.map_or(-1, |s| s as i8),
                cent(x.pct),
                modelo_303::en_actividad(d, anio, q),
                modelo_303::negativo(d, anio, q) == modelo_303::Negativo::Devolver
            )
            .unwrap();
            let c130 = Trimestral::M130.cuenta(d, anio, q, &mut Memo::default());
            if c130.values().any(|x| cent(*x) != 0) {
                writeln!(cuenta130, "    ({anio}, {q}, {}),", casillas(&c130)).unwrap();
            }
            let c303 = Trimestral::M303.cuenta(d, anio, q, &mut Memo::default());
            if c303.iter().any(|(k, x)| cent(*x) != 0 && ![2, 5, 8, 65].contains(k)) {
                writeln!(cuenta303, "    ({anio}, {q}, {}),", casillas_sin(&c303, &[2, 5, 8, 65])).unwrap();
            }
        }
    }
    let mut rn_anterior = String::new();
    let mut tercer = String::new();
    for anio in 2020..=2027 {
        writeln!(rn_anterior, "    ({anio}, {}),", opt(modelo_130::rn_anterior(d, anio).valor.map(cent))).unwrap();
        let (nc, np) = gesshtor::informe::autonomo::terceros_347(d, anio);
        let mascara = gesshtor::informe::autonomo::trimestres_349(d, anio).iter().fold(0u32, |m, q| m | 1 << (q - 1));
        writeln!(tercer, "    ({anio}, {nc}, {np}, {mascara}),").unwrap();
    }
    let mut irpf_act = String::new();
    for com in ["", irpf::COMUNIDADES[0].0, irpf::COMUNIDADES[7].0] {
        for anio in 2020..=2027 {
            let r = irpf::irpf_acumulado(d, anio, &format!("{anio}-12-31"));
            let (g, red, base, cu) = irpf::cuota_actividad_con(&irpf::reglas(anio, com), r.rn + r.gdj, d.fiscal.gdj);
            writeln!(irpf_act, "    ({com:?}, {anio}, {}, {}, {}, {}),", cent(g), cent(red), cent(base), cent(cu.total)).unwrap();
        }
    }
    let mut renta = String::new();
    for anio in 2020..=2027 {
        let r = irpf::irpf_acumulado(d, anio, &format!("{anio}-12-31"));
        writeln!(renta, "    ({anio}, {}, {}, {}, {}),", cent(r.ingresos), cent(r.gastos), cent(r.gdj), cent(r.rn)).unwrap();
    }
    let mut gastos = String::new();
    for g in d.gastos.iter().filter(|g| n::Fecha::parse(&g.fecha).is_some()) {
        let c = dominio::gasto::gasto_calc(g, d);
        writeln!(gastos, "    ({:?}, {}, {}, {}, {}, {}),", g.id, cent(c.cuota), cent(c.iva_ded), cent(c.coste), cent(c.pagado), c.repetido).unwrap();
    }
    let u = nombre.to_uppercase().replace('-', "_");
    writeln!(o, "\nconst {u}_130: Esperado = &[\n{e130}];").unwrap();
    writeln!(o, "const {u}_303: Esperado = &[\n{e303}];").unwrap();
    writeln!(o, "const {u}_390: Esperado390 = &[\n{e390}];").unwrap();
    writeln!(o, "const {u}_ACUMULADO_130: Acumulado130 = &[\n{acum}];").unwrap();
    writeln!(o, "const {u}_RENTA: EsperadoRenta = &[\n{renta}];").unwrap();
    writeln!(o, "const {u}_GASTOS: EsperadoGastos = &[\n{gastos}];").unwrap();
    writeln!(o, "const {u}_ESTADO: &[Estado] = &[\n{estado}];").unwrap();
    writeln!(o, "const {u}_CUENTA_130: Esperado = &[\n{cuenta130}];").unwrap();
    writeln!(o, "const {u}_CUENTA_303: Esperado = &[\n{cuenta303}];").unwrap();
    writeln!(o, "const {u}_RN_ANTERIOR: RnAnterior = &[\n{rn_anterior}];").unwrap();
    writeln!(o, "const {u}_347_349: Terceros = &[\n{tercer}];").unwrap();
    writeln!(o, "const {u}_IRPF: EsperadoIrpf = &[\n{irpf_act}];").unwrap();
    writeln!(o, "\n#[test]\nfn {f}_cuadra_con_gesshtor() {{\n    let esperado = Esperados {{ m130: {u}_130, m303: {u}_303, m390: {u}_390, acumulado: {u}_ACUMULADO_130, renta: {u}_RENTA, gastos: {u}_GASTOS, estado: {u}_ESTADO, cuenta130: {u}_CUENTA_130, cuenta303: {u}_CUENTA_303, rn_anterior: {u}_RN_ANTERIOR, terceros: {u}_347_349, irpf: {u}_IRPF }};\n    let mut a = {f}();\n    comprueba(&mut a, &esperado);\n}}").unwrap();
}

pub const CABECERA: &str = r#"//! Lo que calculó gesshtor (`gesshtor-impuestos`, antes de que usara este crate) con sus datos de prueba (`pruebas/a-de-todo`,
//! `b-hacienda` y `c-sin-gdj`, y una variante «mezcla» de cada uno con clientes y proveedores identificados, de la UE y de
//! fuera, con retenciones y con algunos sin identificar), congelado: los mismos datos contados con la API de este crate y, al
//! lado, lo que dio gesshtor, con tolerancia cero (céntimo a céntimo).
//!
//! GENERADO por el comparador (un proyecto aparte que depende de los dos crates y los compara; ver `DISENO.md`): no se edita a
//! mano. De los 303 solo se comparan las casillas distintas de 0 y sin los tipos 02, 05, 08 y el 65, que son constantes.
use autonomo_es::categorias::{Categoria, Dieta, LineaRenta, Origen, Tabla};
use autonomo_es::eur::Pct;
use autonomo_es::hechos::Rectifica;
use autonomo_es::iva::Iva;
use autonomo_es::*;

fn fecha(s: &str) -> Fecha {
    Fecha::parse(s).unwrap()
}

fn cliente(nombre: &str, nif: &str, pais: &str) -> Cliente {
    Cliente { nombre: nombre.into(), nif: nif.into(), pais: Pais::new(pais) }
}

/// Una factura con lo mínimo: id, fecha, operación, retención en centésimas de %, y líneas (base en céntimos, IVA en centésimas de %).
fn fct(id: &str, f: &str, operacion: Operacion, retencion: u32, lineas: &[(i64, u32)]) -> Factura {
    Factura {
        id: id.into(),
        numero: id.into(),
        fecha: fecha(f),
        fecha_operacion: None,
        cliente: Cliente::default(),
        operacion,
        lineas: lineas.iter().map(|&(b, i)| Linea { concepto: String::new(), base: Eur::de_centimos(b), iva: Iva::de_pct(Pct::de_centesimas(i)) }).collect(),
        retencion: Pct::de_centesimas(retencion),
        rectifica: None,
    }
}

/// Un gasto con todo lo que cuenta: id, fecha, categoría, origen, base y IVA (céntimos y centésimas de %), cuota, % de IVA y de
/// IRPF deducibles, si el % es manual, dieta, tabla de amortización, IVA no deducible y si es un recibo de la Seguridad Social.
#[allow(clippy::too_many_arguments)]
fn gst(id: &str, f: &str, categoria: &str, origen: Origen, base: i64, iva: u32, cuota: Option<i64>, p_iva: Option<u32>, p_irpf: Option<u32>, p_manual: bool, dieta: &str, amort: &str, iva_no_deducible: bool, recibo: bool) -> Gasto {
    Gasto {
        id: id.into(),
        proveedor: String::new(),
        nif: String::new(),
        concepto: String::new(),
        categoria: Categoria::de_id(categoria),
        origen,
        base: Eur::de_centimos(base),
        iva: Iva::de_pct(Pct::de_centesimas(iva)),
        cuota: cuota.map(Eur::de_centimos),
        p_iva: p_iva.map(Pct::de_centesimas),
        p_irpf: p_irpf.map(Pct::de_centesimas),
        p_manual,
        dieta: Dieta::de_clave(dieta).unwrap_or_default(),
        amort: Tabla::de_clave(amort),
        fecha: fecha(f),
        iva_no_deducible,
        recibo,
    }
}

/// Unas casillas como (número, céntimos).
fn casillas(v: &[(u32, i64)]) -> Casillas {
    v.iter().map(|&(k, x)| (k, Eur::de_centimos(x))).collect()
}

fn no_cero(c: &Casillas) -> Vec<(u32, i64)> {
    c.iter().filter(|(_, v)| !v.es_cero()).map(|(k, v)| (k, v.centimos())).collect()
}

/// Casillas como (número, céntimos).
type Cas = &'static [(u32, i64)];
/// Las casillas de cada (año, trimestre).
type Esperado = &'static [(i32, u32, Cas)];
/// (año, casillas, casillas sin repartir, completo).
type Esperado390 = &'static [(i32, Cas, &'static [u32], bool)];
/// (año, trimestre, ingresos, retenciones, gastos, difícil justificación, rendimiento) acumulados para el 130.
type Acumulado130 = &'static [(i32, u32, i64, i64, i64, i64, i64)];
/// (año, ingresos, gastos, difícil justificación, rendimiento) de la Renta.
type EsperadoRenta = &'static [(i32, i64, i64, i64, i64)];
/// (id, cuota, IVA deducible, coste, pagado, repetido) de cada gasto.
type EsperadoGastos = &'static [(&'static str, i64, i64, i64, i64, bool)];
/// (año, rendimiento del año anterior o `None` si no se sabe).
type RnAnterior = &'static [(i32, Option<i64>)];
/// (año, clientes y proveedores del 347, trimestres del 349 como bits: 1 = 1T, 2 = 2T, 4 = 3T, 8 = 4T).
type Terceros = &'static [(i32, usize, usize, u32)];

/// (comunidad, año, difícil justificación, reducción, base liquidable, cuota total) del IRPF de la actividad del año.
type EsperadoIrpf = &'static [(&'static str, i32, i64, i64, i64, i64)];

/// Lo que dio gesshtor en un trimestre además de las casillas.
struct Estado {
    anio: i32,
    q: u32,
    obligado: bool,
    se_libra: bool,
    exento: bool,
    /// -1 si gesshtor no sugiere nada; 0 o 1 si sugiere que no / que sí.
    sugerido: i8,
    /// El % de lo que pasa de las retenciones, en centésimas.
    pct: i64,
    en_actividad: bool,
    /// Si el resultado negativo del 303 se devuelve (si no, se compensa).
    devuelve: bool,
}

struct Esperados {
    m130: Esperado,
    m303: Esperado,
    m390: Esperado390,
    acumulado: Acumulado130,
    renta: EsperadoRenta,
    gastos: EsperadoGastos,
    estado: &'static [Estado],
    cuenta130: Esperado,
    cuenta303: Esperado,
    rn_anterior: RnAnterior,
    terceros: Terceros,
    irpf: EsperadoIrpf,
}

fn sin_tipos(c: &Casillas) -> Vec<(u32, i64)> {
    no_cero(c).into_iter().filter(|(k, _)| ![2, 5, 8, 65].contains(k)).collect()
}

fn comprueba(a: &mut Autonomo, e: &Esperados) {
    for anio in 2020..=2027 {
        for q in Trimestre::TODOS {
            let n = q.numero();
            let dado = |e: Esperado| e.iter().find(|x| (x.0, x.1) == (anio, n)).map_or(vec![], |x| x.2.to_vec());
            assert_eq!(no_cero(&a.modelo_130(anio, q)), dado(e.m130), "130 {anio} {q}");
            assert_eq!(sin_tipos(&a.modelo_303(anio, q)), dado(e.m303), "303 {anio} {q}");
            assert_eq!(no_cero(&a.que_cuenta(Modelo::M130, anio, q)), dado(e.cuenta130), "130 que cuenta {anio} {q}");
            assert_eq!(sin_tipos(&a.que_cuenta(Modelo::M303, anio, q)), dado(e.cuenta303), "303 que cuenta {anio} {q}");
            let x = a.acumulado_130(anio, q);
            let acum = e.acumulado.iter().find(|x| (x.0, x.1) == (anio, n)).unwrap();
            assert_eq!((x.ingresos.centimos(), x.retenciones.centimos(), x.gastos.centimos(), x.gdj.centimos(), x.rn.centimos()), (acum.2, acum.3, acum.4, acum.5, acum.6), "acumulado {anio} {q}");
            let s = e.estado.iter().find(|x| (x.anio, x.q) == (anio, n)).unwrap();
            let exento = a.exento_130(anio, Some(q));
            assert_eq!((a.obligado_130(anio, q), a.se_libra_130(anio, Some(q))), (s.obligado, s.se_libra), "obligado y se libra {anio} {q}");
            assert_eq!((exento.exento, exento.sugerido.map_or(-1, |s| s as i8), exento.pct.centesimas() as i64), (s.exento, s.sugerido, s.pct), "exento {anio} {q}");
            assert_eq!((a.en_actividad(anio, q), a.negativo_303(anio, q) == Negativo::Devolver), (s.en_actividad, s.devuelve), "actividad y negativo {anio} {q}");
        }
        let m = a.modelo_390(anio);
        let (cas, sin_repartir, completo) = e.m390.iter().find(|x| x.0 == anio).map_or((&[][..], &[][..], true), |x| (x.1, x.2, x.3));
        if !(cas.is_empty() && m.casillas.iter().all(|(_, v)| v.es_cero())) {
            assert_eq!(no_cero(&m.casillas), cas.to_vec(), "390 {anio}");
            assert_eq!((m.sin_repartir.as_slice(), m.completo), (sin_repartir, completo), "390 {anio}");
        }
        let r = a.acumulado(anio, Fecha::ymd(anio, 12, 31));
        let renta = e.renta.iter().find(|x| x.0 == anio).unwrap();
        assert_eq!((r.ingresos.centimos(), r.gastos.centimos(), r.gdj.centimos(), r.rn.centimos()), (renta.1, renta.2, renta.3, renta.4), "Renta {anio}");
        // La actividad de la Renta: las líneas suman el total de gastos (la 222 lleva la difícil justificación), y ingresos menos
        // gastos es el neto; todo cuadra con lo acumulado y con el IRPF de la actividad.
        let ra = a.renta_actividad(anio);
        let lineas: Eur = LineaRenta::TODAS.iter().map(|l| ra.v(l.casilla().parse().unwrap())).sum();
        assert_eq!(lineas, ra.v(223), "suma de las líneas de la Renta {anio}");
        assert_eq!(ra.v(180) - ra.v(223), ra.v(224), "neto de la Renta {anio}");
        assert_eq!((ra.v(180), ra.v(223), ra.v(224)), (r.ingresos, r.gastos, r.rn), "Renta contra acumulado {anio}");
        assert_eq!(a.irpf_actividad(anio).gdj, r.gdj, "difícil justificación del IRPF {anio}");
        let rn = e.rn_anterior.iter().find(|x| x.0 == anio).unwrap();
        assert_eq!(a.rn_anterior(anio).valor.map(|x| x.centimos()), rn.1, "rendimiento anterior {anio}");
        let t = e.terceros.iter().find(|x| x.0 == anio).unwrap();
        let (m347, trimestres) = (a.modelo_347(anio), a.trimestres_349(anio));
        assert_eq!((m347.clientes.len(), m347.proveedores.len(), trimestres.iter().fold(0, |m, q| m | 1 << (q.numero() - 1))), (t.1, t.2, t.3), "347 y 349 {anio}");
        assert_eq!(Trimestre::TODOS.iter().filter(|q| a.modelo_349(anio, **q).toca()).collect::<Vec<_>>(), trimestres.iter().collect::<Vec<_>>(), "349 por trimestres {anio}");
    }
    for &(comunidad, anio, gdj, reduccion, base, total) in e.irpf {
        a.vive_en(comunidad);
        let x = a.irpf_actividad(anio);
        assert_eq!((x.gdj.centimos(), x.reduccion.centimos(), x.base.centimos(), x.total.centimos()), (gdj, reduccion, base, total), "IRPF de la actividad {comunidad:?} {anio}");
    }
    a.vive_en("");
    for &(id, cuota, iva_ded, coste, pagado, repetido) in e.gastos {
        let g = a.gastos().iter().find(|g| g.id == id).unwrap_or_else(|| panic!("falta el gasto {id}"));
        let c = a.calcula_gasto(g);
        assert_eq!((c.cuota.centimos(), c.iva_ded.centimos(), c.coste.centimos(), c.pagado.centimos(), c.repetido), (cuota, iva_ded, coste, pagado, repetido), "gasto {id}");
    }
}
"#;
