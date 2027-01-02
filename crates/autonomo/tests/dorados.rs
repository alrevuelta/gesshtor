//! Lo que calculó gesshtor (`gesshtor-impuestos`, antes de que usara este crate) con sus datos de prueba (`pruebas/a-de-todo`,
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

fn a_de_todo() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(Some(fecha("2023-03-01")), None);
    {
        let o = a.opciones_mut();
        o.gdj = true;
        o.gdj_en_130 = false;
        o.rn_anterior.insert(2025, Eur::de_centimos(950050));
        o.m2_vivienda = 90.0;
        o.m2_despacho = 12.0;
        o.personas_salud = 2;
        o.compensar_inicial = Eur::de_centimos(15000);
        o.exento_130 = Exento130::Auto;
    }
    a.agrega_factura(Factura { numero: "2023-001".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f1", "2023-02-10", Operacion::Nacional, 1500, &[(200000, 2100), (30000, 1000), (5000, 400)]) });
    a.agrega_factura(Factura { numero: "2023-002".into(), cliente: cliente("Cliente ue", "", "IE"), ..fct("f2", "2023-03-20", Operacion::Ue, 0, &[(400000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-003".into(), cliente: cliente("Cliente extra", "", "US"), ..fct("f3", "2023-05-05", Operacion::Fuera, 0, &[(250055, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-004".into(), cliente: cliente("Cliente exenta", "", "ES"), ..fct("f4", "2023-06-30", Operacion::Exenta, 0, &[(80000, 0)]) });
    a.agrega_factura(Factura { numero: "2023-005".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f5", "2023-08-10", Operacion::Nacional, 700, &[(120033, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-006".into(), cliente: cliente("Cliente nacional", "", "ES"), fecha_operacion: Some(fecha("2023-09-28")), ..fct("f6", "2023-11-15", Operacion::Nacional, 1500, &[(60000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-009".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f9", "2024-01-15", Operacion::Nacional, 1500, &[(100001, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-010".into(), cliente: cliente("Cliente nacional", "", "ES"), rectifica: Some(Rectifica { numero: "2023-006".into(), fecha: fecha("2023-11-15") }), ..fct("f10", "2024-02-10", Operacion::Nacional, 0, &[(-60000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-011".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f11", "2024-04-20", Operacion::Nacional, 0, &[(50000, 1000), (20000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-012".into(), cliente: cliente("Cliente nacional", "", "ES"), rectifica: Some(Rectifica { numero: "2024-011".into(), fecha: fecha("2024-04-20") }), ..fct("f12", "2024-05-10", Operacion::Nacional, 0, &[(-90000, 1000)]) });
    a.agrega_factura(Factura { numero: "2024-013".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f13", "2024-07-01", Operacion::Nacional, 0, &[(10000, 0), (10000, 500)]) });
    a.agrega_factura(Factura { numero: "2024-014".into(), cliente: cliente("Cliente ue", "", "IE"), ..fct("f14", "2024-10-10", Operacion::Ue, 0, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-015".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f15", "2024-12-31", Operacion::Nacional, 1500, &[(300000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-016".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f16", "2025-03-31", Operacion::Nacional, 1500, &[(150000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-017".into(), cliente: cliente("Cliente extra", "", "US"), ..fct("f17", "2025-06-15", Operacion::Fuera, 0, &[(10000, 0)]) });
    a.agrega_factura(Factura { numero: "2025-018".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f18", "2025-10-01", Operacion::Nacional, 1500, &[(500000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-019".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f19", "2026-01-20", Operacion::Nacional, 1500, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-020".into(), cliente: cliente("Cliente exenta", "", "ES"), ..fct("f20", "2026-04-10", Operacion::Exenta, 0, &[(30000, 0)]) });
    a.agrega_factura(Factura { numero: "2026-021".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f21", "2026-09-30", Operacion::Nacional, 0, &[(70000, 400)]) });
    a.agrega_factura(Factura { numero: "2026-022".into(), cliente: cliente("Cliente nacional", "", "ES"), rectifica: Some(Rectifica { numero: "2026-003".into(), fecha: fecha("2026-09-30") }), ..fct("f22", "2026-11-11", Operacion::Nacional, 0, &[(-70000, 400)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g23", "2023-02-15", "software", Origen::Espana, 10000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g24", "2023-02-20", "software", Origen::Ue, 5000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g25", "2023-03-01", "software", Origen::Fuera, 8000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g26", "2023-03-05", "banco", Origen::Sin, 1200, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g27", "2023-04-10", "equipo", Origen::Espana, 120000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g28", "2023-05-10", "equipo", Origen::Espana, 350000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g29", "2023-06-01", "vivienda", Origen::Espana, 12000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g30", "2023-06-02", "vivienda", Origen::Espana, 10000, 2100, None, Some(5000), Some(5000), true, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g31", "2023-06-15", "equipo", Origen::Espana, 25000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g32", "2023-07-07", "dietas", Origen::Espana, 6000, 1000, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g33", "2023-07-08", "dietas", Origen::Espana, 10000, 1000, None, None, None, false, "ex_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g34", "2023-07-09", "dietas", Origen::Espana, 2000, 1000, None, Some(10000), None, false, "es_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g35", "2023-08-01", "salud", Origen::Sin, 70000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g36", "2023-09-01", "salud", Origen::Sin, 60000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g37", "2023-09-10", "vehiculo", Origen::Espana, 5000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g38", "2023-10-10", "software", Origen::Espana, 3000, 2100, None, None, None, false, "es", "", true, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g39", "2023-10-11", "ss", Origen::Sin, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g40", "2023-11-01", "formacion", Origen::Espana, 4000, 400, Some(160), None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g41", "2023-11-02", "viajes", Origen::Espana, 20000, 1000, Some(0), None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g42", "2023-12-01", "mobiliario", Origen::Espana, 40000, 2100, None, None, None, false, "es", "maquinaria", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g43", "2023-12-05", "otros", Origen::Espana, 2500, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g46", "2023-12-20", "equipo", Origen::Ue, 400000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g47", "2023-12-21", "mobiliario", Origen::Fuera, 310000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g48", "2023-12-22", "alquiler", Origen::Espana, 50000, 2100, None, Some(10000), Some(10000), false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g49", "2024-02-29", "reparaciones", Origen::Espana, 8000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g50", "2024-03-01", "profesionales", Origen::Espana, 30000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g51", "2024-05-01", "seguros", Origen::Sin, 20000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g52", "2024-06-01", "equipo", Origen::Espana, 200000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g53", "2024-09-10", "tributos", Origen::Sin, 15000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g54", "2024-11-11", "mobiliario", Origen::Espana, 500000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g55", "2025-07-15", "equipo", Origen::Espana, 600000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g56", "2025-08-01", "compras", Origen::Espana, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g57", "2025-08-02", "intereses", Origen::Sin, 9000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g58", "2025-12-01", "suministros", Origen::Espana, 10000, 2100, None, Some(5000), Some(5000), false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g59", "2026-02-01", "software", Origen::Espana, 10000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g60", "2026-05-01", "material", Origen::Espana, 300000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g61", "2026-08-01", "publicidad", Origen::Ue, 40000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g62", "2026-12-01", "equipo", Origen::Espana, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a
}

const A_DE_TODO_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(1, 635000), (2, 24200), (3, 610800), (4, 122160), (6, 35250), (7, 86910), (12, 86910), (13, 10000), (14, 76910), (17, 76910), (19, 76910)]),
    (2023, 2, &[(1, 965055), (2, 74653), (3, 890402), (4, 178080), (5, 86910), (6, 35250), (7, 55920), (12, 55920), (13, 10000), (14, 45920), (17, 45920), (19, 45920)]),
    (2023, 3, &[(1, 1145088), (2, 219256), (3, 925832), (4, 185166), (5, 142830), (6, 52652), (7, -10316), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(1, 1145088), (2, 364949), (3, 780139), (4, 156028), (5, 142830), (6, 52652), (7, -39454), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(1, 40001), (2, 103322), (3, -63321), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(1, 20001), (2, 192915), (3, -172914), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(1, 40001), (2, 287059), (3, -247058), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(1, 540001), (2, 373191), (3, 166810), (4, 33362), (6, 60000), (7, -26638), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(1, 150000), (2, 89754), (3, 60246), (4, 12049), (6, 22500), (7, -10451), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 2, &[(1, 160000), (2, 180505), (3, -20505), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 3, &[(1, 160000), (2, 414588), (3, -254588), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 4, &[(1, 660000), (2, 550658), (3, 109342), (4, 21868), (6, 97500), (7, -75632), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2026, 1, &[(1, 200000), (2, 138220), (3, 61780), (4, 12356), (6, 30000), (7, -17644), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 230000), (2, 567864), (3, -337864), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(1, 300000), (2, 738930), (3, -438930), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 230000), (2, 872208), (3, -642208), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 125989), (3, -125989), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 231648), (3, -231648), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 338467), (3, -338467), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 425585), (3, -425585), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const A_DE_TODO_303: Esperado = &[
    (2020, 1, &[(87, 15000), (110, 15000)]),
    (2020, 2, &[(87, 15000), (110, 15000)]),
    (2020, 3, &[(87, 15000), (110, 15000)]),
    (2020, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2021, 1, &[(87, 15000), (110, 15000)]),
    (2021, 2, &[(87, 15000), (110, 15000)]),
    (2021, 3, &[(87, 15000), (110, 15000)]),
    (2021, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2022, 1, &[(87, 15000), (110, 15000)]),
    (2022, 2, &[(87, 15000), (110, 15000)]),
    (2022, 3, &[(87, 15000), (110, 15000)]),
    (2022, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2023, 1, &[(1, 5000), (3, 200), (4, 30000), (6, 3000), (7, 200000), (9, 42000), (10, 5000), (11, 1050), (12, 8000), (13, 1680), (27, 47930), (28, 18000), (29, 3780), (36, 5000), (37, 1050), (45, 4830), (46, 43100), (59, 400000), (64, 43100), (66, 43100), (69, 28100), (71, 28100), (78, 15000), (110, 15000)]),
    (2023, 2, &[(28, 167000), (29, 31601), (30, 350000), (31, 73500), (45, 105101), (46, -105101), (64, -105101), (66, -105101), (69, -105101), (71, -105101), (120, 250055)]),
    (2023, 3, &[(7, 180033), (9, 37807), (27, 37807), (28, 7000), (29, 725), (45, 725), (46, 37082), (64, 37082), (66, 37082), (78, 37082), (87, 68019), (110, 105101)]),
    (2023, 4, &[(10, 400000), (11, 84000), (12, 310000), (13, 65100), (27, 149100), (28, 96500), (29, 19585), (30, 310000), (31, 65100), (38, 400000), (39, 84000), (45, 168685), (46, -19585), (64, -19585), (66, -19585), (69, -87604), (71, -87604), (78, 68019), (110, 68019)]),
    (2024, 1, &[(7, 100001), (9, 21000), (14, -60000), (15, -12600), (27, 8400), (28, 38000), (29, 7980), (45, 7980), (46, 420), (64, 420), (66, 420), (69, 420), (71, 420)]),
    (2024, 2, &[(7, 20000), (9, 4200), (14, -40000), (15, -4000), (27, 200), (28, 200000), (29, 42000), (45, 42000), (46, -41800), (64, -41800), (66, -41800), (69, -41800), (71, -41800)]),
    (2024, 3, &[(87, 41800), (110, 41800), (150, 10000)]),
    (2024, 4, &[(7, 300000), (9, 63000), (27, 63000), (30, 500000), (31, 105000), (45, 105000), (46, -42000), (59, 200000), (64, -42000), (66, -42000), (69, -83800), (71, -83800), (78, 41800), (110, 41800)]),
    (2025, 1, &[(7, 150000), (9, 31500), (27, 31500), (46, 31500), (64, 31500), (66, 31500), (69, 31500), (71, 31500)]),
    (2025, 2, &[(120, 10000)]),
    (2025, 3, &[(28, 100000), (29, 21000), (30, 600000), (31, 126000), (45, 147000), (46, -147000), (64, -147000), (66, -147000), (69, -147000), (71, -147000)]),
    (2025, 4, &[(7, 500000), (9, 105000), (27, 105000), (28, 10000), (29, 1050), (45, 1050), (46, 103950), (64, 103950), (66, 103950), (69, -43050), (71, -43050), (78, 147000), (110, 147000)]),
    (2026, 1, &[(7, 200000), (9, 42000), (27, 42000), (28, 10000), (29, 2100), (45, 2100), (46, 39900), (64, 39900), (66, 39900), (69, 39900), (71, 39900)]),
    (2026, 2, &[(28, 300000), (29, 63000), (45, 63000), (46, -63000), (64, -63000), (66, -63000), (69, -63000), (71, -63000)]),
    (2026, 3, &[(1, 70000), (3, 2800), (10, 40000), (11, 8400), (27, 11200), (36, 40000), (37, 8400), (45, 8400), (46, 2800), (64, 2800), (66, 2800), (78, 2800), (87, 60200), (110, 63000)]),
    (2026, 4, &[(14, -70000), (15, -2800), (27, -2800), (28, 100000), (29, 21000), (45, 21000), (46, -23800), (64, -23800), (66, -23800), (69, -84000), (71, -84000), (78, 60200), (110, 60200)]),
];
const A_DE_TODO_390: Esperado390 = &[
    (2020, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2021, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2022, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2023, &[(1, 5000), (2, 200), (3, 30000), (4, 3000), (5, 380033), (6, 79807), (25, 400000), (26, 84000), (27, 318000), (28, 66780), (33, 1138033), (34, 234837), (47, 234837), (48, 288500), (49, 55691), (50, 660000), (51, 138600), (58, 400000), (59, 84000), (64, 279341), (65, -44504), (84, -44504), (85, 15000), (86, -59504), (95, 28100), (98, 87604), (99, 415033), (103, 400000), (105, 80000), (108, 1145088), (110, 250055), (190, 4000), (191, 160), (551, 5000), (552, 1050), (597, 5000), (598, 1050), (603, 2000), (604, 200), (605, 282500), (606, 55331), (613, 660000), (614, 138600), (633, 400000), (634, 84000), (637, 5000), (638, 1050)], &[], true),
    (2024, &[(5, 420001), (6, 88200), (29, -100000), (30, -16600), (33, 330001), (34, 71600), (47, 71600), (48, 238000), (49, 49980), (50, 500000), (51, 105000), (64, 154980), (65, -83380), (84, -83380), (86, -83380), (95, 420), (98, 83800), (99, 430001), (103, 200000), (108, 630001), (605, 238000), (606, 49980), (613, 500000), (614, 105000), (700, 10000)], &[], true),
    (2025, &[(5, 650000), (6, 136500), (33, 650000), (34, 136500), (47, 136500), (48, 110000), (49, 22050), (50, 600000), (51, 126000), (64, 148050), (65, -11550), (84, -11550), (86, -11550), (95, 31500), (98, 43050), (99, 650000), (108, 660000), (110, 10000), (605, 110000), (606, 22050), (613, 600000), (614, 126000)], &[], true),
    (2026, &[(1, 70000), (2, 2800), (5, 200000), (6, 42000), (29, -70000), (30, -2800), (33, 240000), (34, 50400), (47, 50400), (48, 410000), (49, 86100), (64, 94500), (65, -44100), (84, -44100), (86, -44100), (95, 39900), (98, 84000), (99, 270000), (105, 30000), (108, 300000), (551, 40000), (552, 8400), (597, 40000), (598, 8400), (605, 410000), (606, 86100), (637, 40000), (638, 8400)], &[], true),
];
const A_DE_TODO_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 0, 0, 0),
    (2021, 2, 0, 0, 0, 0, 0),
    (2021, 3, 0, 0, 0, 0, 0),
    (2021, 4, 0, 0, 0, 0, 0),
    (2022, 1, 0, 0, 0, 0, 0),
    (2022, 2, 0, 0, 0, 0, 0),
    (2022, 3, 0, 0, 0, 0, 0),
    (2022, 4, 0, 0, 0, 0, 0),
    (2023, 1, 635000, 35250, 66956, 42756, 568044),
    (2023, 2, 965055, 35250, 136981, 62328, 828074),
    (2023, 3, 1145088, 52652, 284064, 64808, 861024),
    (2023, 4, 1145088, 52652, 419559, 54610, 725529),
    (2024, 1, 40001, 15000, 103322, 0, -63321),
    (2024, 2, 20001, 15000, 192915, 0, -172914),
    (2024, 3, 40001, 15000, 287059, 0, -247058),
    (2024, 4, 540001, 60000, 381532, 8341, 158469),
    (2025, 1, 150000, 22500, 92766, 3012, 57234),
    (2025, 2, 160000, 22500, 180505, 0, -20505),
    (2025, 3, 160000, 22500, 414588, 0, -254588),
    (2025, 4, 660000, 97500, 556125, 5467, 103875),
    (2026, 1, 200000, 30000, 141309, 3089, 58691),
    (2026, 2, 230000, 30000, 567864, 0, -337864),
    (2026, 3, 300000, 30000, 738930, 0, -438930),
    (2026, 4, 230000, 30000, 872208, 0, -642208),
    (2027, 1, 0, 0, 125989, 0, -125989),
    (2027, 2, 0, 0, 231648, 0, -231648),
    (2027, 3, 0, 0, 338467, 0, -338467),
    (2027, 4, 0, 0, 425585, 0, -425585),
];
const A_DE_TODO_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 0, 0, 0),
    (2022, 0, 0, 0, 0),
    (2023, 1145088, 419559, 54610, 725529),
    (2024, 540001, 381532, 8341, 158469),
    (2025, 660000, 556125, 5467, 103875),
    (2026, 230000, 872208, 0, -642208),
    (2027, 0, 425585, 0, -425585),
];
const A_DE_TODO_GASTOS: EsperadoGastos = &[
    ("g23", 2100, 2100, 10000, 12100, false),
    ("g24", 1050, 1050, 5000, 5000, false),
    ("g25", 1680, 1680, 8000, 8000, false),
    ("g26", 0, 0, 1200, 1200, false),
    ("g27", 25200, 25200, 120000, 145200, false),
    ("g28", 73500, 73500, 350000, 423500, false),
    ("g29", 2520, 101, 480, 14520, false),
    ("g30", 2100, 1050, 5000, 12100, false),
    ("g31", 5250, 5250, 25000, 30250, false),
    ("g32", 600, 0, 2667, 6600, false),
    ("g33", 1000, 0, 9135, 11000, false),
    ("g34", 200, 200, 2000, 2200, false),
    ("g35", 0, 0, 70000, 70000, false),
    ("g36", 0, 0, 60000, 60000, false),
    ("g37", 1050, 525, 0, 6050, false),
    ("g38", 630, 0, 3630, 3630, false),
    ("g39", 0, 0, 30000, 30000, false),
    ("g40", 160, 160, 4000, 4160, false),
    ("g41", 0, 0, 20000, 20000, false),
    ("g42", 8400, 8400, 40000, 48400, false),
    ("g43", 525, 525, 2500, 3025, false),
    ("g46", 84000, 84000, 400000, 400000, false),
    ("g47", 65100, 65100, 310000, 310000, false),
    ("g48", 10500, 10500, 50000, 60500, false),
    ("g49", 1680, 1680, 8000, 9680, false),
    ("g50", 6300, 6300, 30000, 36300, false),
    ("g51", 0, 0, 20000, 20000, false),
    ("g52", 42000, 42000, 200000, 242000, false),
    ("g53", 0, 0, 15000, 15000, false),
    ("g54", 105000, 105000, 500000, 605000, false),
    ("g55", 126000, 126000, 600000, 726000, false),
    ("g56", 21000, 21000, 100000, 121000, false),
    ("g57", 0, 0, 9000, 9000, false),
    ("g58", 2100, 1050, 5000, 12100, false),
    ("g59", 2100, 2100, 10000, 12100, false),
    ("g60", 63000, 63000, 300000, 363000, false),
    ("g61", 8400, 8400, 40000, 40000, false),
    ("g62", 21000, 21000, 100000, 121000, false),
];
const A_DE_TODO_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3701, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3624, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3624, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3624, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3624, en_actividad: true, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: true },
];
const A_DE_TODO_CUENTA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(1, 635000), (2, 24200), (3, 610800), (4, 122160), (6, 35250), (7, 86910), (12, 86910), (13, 10000), (14, 76910), (17, 76910), (19, 76910)]),
    (2023, 2, &[(1, 965055), (2, 74653), (3, 890402), (4, 178080), (5, 86910), (6, 35250), (7, 55920), (12, 55920), (13, 10000), (14, 45920), (17, 45920), (19, 45920)]),
    (2023, 3, &[(1, 1145088), (2, 219256), (3, 925832), (4, 185166), (5, 142830), (6, 52652), (7, -10316), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(1, 1145088), (2, 364949), (3, 780139), (4, 156028), (5, 142830), (6, 52652), (7, -39454), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(1, 40001), (2, 103322), (3, -63321), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(1, 20001), (2, 192915), (3, -172914), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(1, 40001), (2, 287059), (3, -247058), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(1, 540001), (2, 373191), (3, 166810), (4, 33362), (6, 60000), (7, -26638), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(1, 150000), (2, 89754), (3, 60246), (4, 12049), (6, 22500), (7, -10451), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 2, &[(1, 160000), (2, 180505), (3, -20505), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 3, &[(1, 160000), (2, 414588), (3, -254588), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 4, &[(1, 660000), (2, 550658), (3, 109342), (4, 21868), (6, 97500), (7, -75632), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2026, 1, &[(1, 200000), (2, 138220), (3, 61780), (4, 12356), (6, 30000), (7, -17644), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 230000), (2, 567864), (3, -337864), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(1, 300000), (2, 738930), (3, -438930), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 230000), (2, 872208), (3, -642208), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 125989), (3, -125989), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 231648), (3, -231648), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 338467), (3, -338467), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 425585), (3, -425585), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const A_DE_TODO_CUENTA_303: Esperado = &[
    (2020, 1, &[(87, 15000), (110, 15000)]),
    (2020, 2, &[(87, 15000), (110, 15000)]),
    (2020, 3, &[(87, 15000), (110, 15000)]),
    (2020, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2021, 1, &[(87, 15000), (110, 15000)]),
    (2021, 2, &[(87, 15000), (110, 15000)]),
    (2021, 3, &[(87, 15000), (110, 15000)]),
    (2021, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2022, 1, &[(87, 15000), (110, 15000)]),
    (2022, 2, &[(87, 15000), (110, 15000)]),
    (2022, 3, &[(87, 15000), (110, 15000)]),
    (2022, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2023, 1, &[(1, 5000), (3, 200), (4, 30000), (6, 3000), (7, 200000), (9, 42000), (10, 5000), (11, 1050), (12, 8000), (13, 1680), (27, 47930), (28, 18000), (29, 3780), (36, 5000), (37, 1050), (45, 4830), (46, 43100), (59, 400000), (64, 43100), (66, 43100), (69, 28100), (71, 28100), (78, 15000), (110, 15000)]),
    (2023, 2, &[(28, 167000), (29, 31601), (30, 350000), (31, 73500), (45, 105101), (46, -105101), (64, -105101), (66, -105101), (69, -105101), (71, -105101), (120, 250055)]),
    (2023, 3, &[(7, 180033), (9, 37807), (27, 37807), (28, 7000), (29, 725), (45, 725), (46, 37082), (64, 37082), (66, 37082), (78, 37082), (87, 68019), (110, 105101)]),
    (2023, 4, &[(10, 400000), (11, 84000), (12, 310000), (13, 65100), (27, 149100), (28, 96500), (29, 19585), (30, 310000), (31, 65100), (38, 400000), (39, 84000), (45, 168685), (46, -19585), (64, -19585), (66, -19585), (69, -87604), (71, -87604), (78, 68019), (110, 68019)]),
    (2024, 1, &[(7, 100001), (9, 21000), (14, -60000), (15, -12600), (27, 8400), (28, 38000), (29, 7980), (45, 7980), (46, 420), (64, 420), (66, 420), (69, 420), (71, 420)]),
    (2024, 2, &[(7, 20000), (9, 4200), (14, -40000), (15, -4000), (27, 200), (28, 200000), (29, 42000), (45, 42000), (46, -41800), (64, -41800), (66, -41800), (69, -41800), (71, -41800)]),
    (2024, 3, &[(87, 41800), (110, 41800), (150, 10000)]),
    (2024, 4, &[(7, 300000), (9, 63000), (27, 63000), (30, 500000), (31, 105000), (45, 105000), (46, -42000), (59, 200000), (64, -42000), (66, -42000), (69, -83800), (71, -83800), (78, 41800), (110, 41800)]),
    (2025, 1, &[(7, 150000), (9, 31500), (27, 31500), (46, 31500), (64, 31500), (66, 31500), (69, 31500), (71, 31500)]),
    (2025, 2, &[(120, 10000)]),
    (2025, 3, &[(28, 100000), (29, 21000), (30, 600000), (31, 126000), (45, 147000), (46, -147000), (64, -147000), (66, -147000), (69, -147000), (71, -147000)]),
    (2025, 4, &[(7, 500000), (9, 105000), (27, 105000), (28, 10000), (29, 1050), (45, 1050), (46, 103950), (64, 103950), (66, 103950), (69, -43050), (71, -43050), (78, 147000), (110, 147000)]),
    (2026, 1, &[(7, 200000), (9, 42000), (27, 42000), (28, 10000), (29, 2100), (45, 2100), (46, 39900), (64, 39900), (66, 39900), (69, 39900), (71, 39900)]),
    (2026, 2, &[(28, 300000), (29, 63000), (45, 63000), (46, -63000), (64, -63000), (66, -63000), (69, -63000), (71, -63000)]),
    (2026, 3, &[(1, 70000), (3, 2800), (10, 40000), (11, 8400), (27, 11200), (36, 40000), (37, 8400), (45, 8400), (46, 2800), (64, 2800), (66, 2800), (78, 2800), (87, 60200), (110, 63000)]),
    (2026, 4, &[(14, -70000), (15, -2800), (27, -2800), (28, 100000), (29, 21000), (45, 21000), (46, -23800), (64, -23800), (66, -23800), (69, -84000), (71, -84000), (78, 60200), (110, 60200)]),
];
const A_DE_TODO_RN_ANTERIOR: RnAnterior = &[
    (2020, Some(0)),
    (2021, Some(0)),
    (2022, Some(0)),
    (2023, Some(0)),
    (2024, Some(725529)),
    (2025, Some(950050)),
    (2026, Some(103875)),
    (2027, Some(-642208)),
];
const A_DE_TODO_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 0, 1, 9),
    (2024, 0, 1, 8),
    (2025, 0, 1, 0),
    (2026, 0, 1, 4),
    (2027, 0, 0, 0),
];
const A_DE_TODO_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 54610, 162000, 563529, 1620),
    ("", 2024, 8341, 158469, 0, 0),
    ("", 2025, 5467, 103875, 0, 0),
    ("", 2026, 0, 0, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 54610, 162000, 563529, 810),
    ("andalucia", 2024, 8341, 158469, 0, 0),
    ("andalucia", 2025, 5467, 103875, 0, 0),
    ("andalucia", 2026, 0, 0, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 54610, 162000, 563529, 1578),
    ("castilla-leon", 2024, 8341, 158469, 0, 0),
    ("castilla-leon", 2025, 5467, 103875, 0, 0),
    ("castilla-leon", 2026, 0, 0, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn a_de_todo_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: A_DE_TODO_130, m303: A_DE_TODO_303, m390: A_DE_TODO_390, acumulado: A_DE_TODO_ACUMULADO_130, renta: A_DE_TODO_RENTA, gastos: A_DE_TODO_GASTOS, estado: A_DE_TODO_ESTADO, cuenta130: A_DE_TODO_CUENTA_130, cuenta303: A_DE_TODO_CUENTA_303, rn_anterior: A_DE_TODO_RN_ANTERIOR, terceros: A_DE_TODO_347_349, irpf: A_DE_TODO_IRPF };
    let mut a = a_de_todo();
    comprueba(&mut a, &esperado);
}

fn a_de_todo_mezcla() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(Some(fecha("2023-03-01")), None);
    {
        let o = a.opciones_mut();
        o.gdj = true;
        o.gdj_en_130 = false;
        o.rn_anterior.insert(2025, Eur::de_centimos(950050));
        o.m2_vivienda = 90.0;
        o.m2_despacho = 12.0;
        o.personas_salud = 2;
        o.compensar_inicial = Eur::de_centimos(15000);
        o.exento_130 = Exento130::Auto;
    }
    a.agrega_factura(Factura { numero: "2023-001".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f1", "2023-02-10", Operacion::Nacional, 1500, &[(200000, 2100), (30000, 1000), (5000, 400)]) });
    a.agrega_factura(Factura { numero: "2023-002".into(), cliente: cliente("Cliente 1", "b1", "IE"), ..fct("f2", "2023-03-20", Operacion::Nacional, 0, &[(400000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-003".into(), cliente: cliente("Cliente 0", "b0", "US"), ..fct("f3", "2023-05-05", Operacion::Ue, 0, &[(250055, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-004".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f4", "2023-06-30", Operacion::Nacional, 1500, &[(80000, 0)]) });
    a.agrega_factura(Factura { numero: "2023-005".into(), cliente: cliente("", "", "ES"), ..fct("f5", "2023-08-10", Operacion::Fuera, 700, &[(120033, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-006".into(), cliente: cliente("Cliente 1", "b1", "ES"), fecha_operacion: Some(fecha("2023-09-28")), ..fct("f6", "2023-11-15", Operacion::Nacional, 1500, &[(60000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-009".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f9", "2024-01-15", Operacion::Nacional, 1500, &[(100001, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-010".into(), cliente: cliente("Cliente 0", "b0", "ES"), rectifica: Some(Rectifica { numero: "2023-006".into(), fecha: fecha("2023-11-15") }), ..fct("f10", "2024-02-10", Operacion::Ue, 0, &[(-60000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-011".into(), cliente: cliente("", "", "ES"), ..fct("f11", "2024-04-20", Operacion::Nacional, 0, &[(50000, 1000), (20000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-012".into(), cliente: cliente("Cliente 0", "b0", "ES"), rectifica: Some(Rectifica { numero: "2024-011".into(), fecha: fecha("2024-04-20") }), ..fct("f12", "2024-05-10", Operacion::Fuera, 1500, &[(-90000, 1000)]) });
    a.agrega_factura(Factura { numero: "2024-013".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f13", "2024-07-01", Operacion::Nacional, 0, &[(10000, 0), (10000, 500)]) });
    a.agrega_factura(Factura { numero: "2024-014".into(), cliente: cliente("Cliente 0", "b0", "IE"), ..fct("f14", "2024-10-10", Operacion::Nacional, 0, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-015".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f15", "2024-12-31", Operacion::Nacional, 1500, &[(300000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-016".into(), cliente: cliente("", "", "ES"), ..fct("f16", "2025-03-31", Operacion::Ue, 1500, &[(150000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-017".into(), cliente: cliente("Cliente 1", "b1", "US"), ..fct("f17", "2025-06-15", Operacion::Nacional, 0, &[(10000, 0)]) });
    a.agrega_factura(Factura { numero: "2025-018".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f18", "2025-10-01", Operacion::Fuera, 1500, &[(500000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-019".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f19", "2026-01-20", Operacion::Nacional, 1500, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-020".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f20", "2026-04-10", Operacion::Nacional, 0, &[(30000, 0)]) });
    a.agrega_factura(Factura { numero: "2026-021".into(), cliente: cliente("", "", "ES"), ..fct("f21", "2026-09-30", Operacion::Nacional, 0, &[(70000, 400)]) });
    a.agrega_factura(Factura { numero: "2026-022".into(), cliente: cliente("Cliente 0", "b0", "ES"), rectifica: Some(Rectifica { numero: "2026-003".into(), fecha: fecha("2026-09-30") }), ..fct("f22", "2026-11-11", Operacion::Ue, 0, &[(-70000, 400)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g23", "2023-02-15", "software", Origen::Espana, 10000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g24", "2023-02-20", "software", Origen::Espana, 5000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g25", "2023-03-01", "software", Origen::Ue, 8000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g26", "2023-03-05", "banco", Origen::Espana, 1200, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g27", "2023-04-10", "equipo", Origen::Fuera, 120000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g28", "2023-05-10", "equipo", Origen::Espana, 350000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g29", "2023-06-01", "vivienda", Origen::Espana, 12000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g30", "2023-06-02", "vivienda", Origen::Ue, 10000, 2100, None, Some(5000), Some(5000), true, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g31", "2023-06-15", "equipo", Origen::Espana, 25000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g32", "2023-07-07", "dietas", Origen::Fuera, 6000, 1000, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g33", "2023-07-08", "dietas", Origen::Espana, 10000, 1000, None, None, None, false, "ex_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g34", "2023-07-09", "dietas", Origen::Espana, 2000, 1000, None, Some(10000), None, false, "es_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g35", "2023-08-01", "salud", Origen::Ue, 70000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g36", "2023-09-01", "salud", Origen::Espana, 60000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g37", "2023-09-10", "vehiculo", Origen::Fuera, 5000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g38", "2023-10-10", "software", Origen::Espana, 3000, 2100, None, None, None, false, "es", "", true, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g39", "2023-10-11", "ss", Origen::Sin, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g40", "2023-11-01", "formacion", Origen::Ue, 4000, 400, Some(160), None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g41", "2023-11-02", "viajes", Origen::Espana, 20000, 1000, Some(0), None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g42", "2023-12-01", "mobiliario", Origen::Fuera, 40000, 2100, None, None, None, false, "es", "maquinaria", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g43", "2023-12-05", "otros", Origen::Espana, 2500, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g46", "2023-12-20", "equipo", Origen::Espana, 400000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g47", "2023-12-21", "mobiliario", Origen::Fuera, 310000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g48", "2023-12-22", "alquiler", Origen::Espana, 50000, 2100, None, Some(10000), Some(10000), false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g49", "2024-02-29", "reparaciones", Origen::Espana, 8000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g50", "2024-03-01", "profesionales", Origen::Ue, 30000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g51", "2024-05-01", "seguros", Origen::Espana, 20000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g52", "2024-06-01", "equipo", Origen::Fuera, 200000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g53", "2024-09-10", "tributos", Origen::Espana, 15000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g54", "2024-11-11", "mobiliario", Origen::Espana, 500000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g55", "2025-07-15", "equipo", Origen::Ue, 600000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g56", "2025-08-01", "compras", Origen::Espana, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g57", "2025-08-02", "intereses", Origen::Fuera, 9000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g58", "2025-12-01", "suministros", Origen::Espana, 10000, 2100, None, Some(5000), Some(5000), false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g59", "2026-02-01", "software", Origen::Espana, 10000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g60", "2026-05-01", "material", Origen::Ue, 300000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g61", "2026-08-01", "publicidad", Origen::Espana, 40000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g62", "2026-12-01", "equipo", Origen::Fuera, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a
}

const A_DE_TODO_MEZCLA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(1, 635000), (2, 24200), (3, 610800), (4, 122160), (6, 35250), (7, 86910), (12, 86910), (13, 10000), (14, 76910), (17, 76910), (19, 76910)]),
    (2023, 2, &[(1, 965055), (2, 74653), (3, 890402), (4, 178080), (5, 86910), (6, 47250), (7, 43920), (12, 43920), (13, 10000), (14, 33920), (17, 33920), (19, 33920)]),
    (2023, 3, &[(1, 1145088), (2, 219256), (3, 925832), (4, 185166), (5, 130830), (6, 64652), (7, -10316), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(1, 1145088), (2, 364949), (3, 780139), (4, 156028), (5, 130830), (6, 64652), (7, -39454), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(1, 40001), (2, 103322), (3, -63321), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(1, 20001), (2, 192915), (3, -172914), (6, 1500), (7, -1500), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(1, 40001), (2, 287059), (3, -247058), (6, 1500), (7, -1500), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(1, 540001), (2, 373191), (3, 166810), (4, 33362), (6, 46500), (7, -13138), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(1, 150000), (2, 89754), (3, 60246), (4, 12049), (6, 22500), (7, -10451), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 2, &[(1, 160000), (2, 180505), (3, -20505), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 3, &[(1, 160000), (2, 414588), (3, -254588), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 4, &[(1, 660000), (2, 550658), (3, 109342), (4, 21868), (6, 97500), (7, -75632), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2026, 1, &[(1, 200000), (2, 138220), (3, 61780), (4, 12356), (6, 30000), (7, -17644), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 230000), (2, 567864), (3, -337864), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(1, 300000), (2, 738930), (3, -438930), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 230000), (2, 872208), (3, -642208), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 125989), (3, -125989), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 231648), (3, -231648), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 338467), (3, -338467), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 425585), (3, -425585), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const A_DE_TODO_MEZCLA_303: Esperado = &[
    (2020, 1, &[(87, 15000), (110, 15000)]),
    (2020, 2, &[(87, 15000), (110, 15000)]),
    (2020, 3, &[(87, 15000), (110, 15000)]),
    (2020, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2021, 1, &[(87, 15000), (110, 15000)]),
    (2021, 2, &[(87, 15000), (110, 15000)]),
    (2021, 3, &[(87, 15000), (110, 15000)]),
    (2021, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2022, 1, &[(87, 15000), (110, 15000)]),
    (2022, 2, &[(87, 15000), (110, 15000)]),
    (2022, 3, &[(87, 15000), (110, 15000)]),
    (2022, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2023, 1, &[(1, 5000), (3, 200), (4, 30000), (6, 3000), (7, 600000), (9, 126000), (10, 8000), (11, 1680), (27, 130880), (28, 15000), (29, 3150), (36, 8000), (37, 1680), (45, 4830), (46, 126050), (64, 126050), (66, 126050), (69, 111050), (71, 111050), (78, 15000), (110, 15000)]),
    (2023, 2, &[(10, 10000), (11, 2100), (12, 120000), (13, 25200), (27, 27300), (28, 157000), (29, 30551), (30, 350000), (31, 73500), (36, 10000), (37, 1050), (45, 105101), (46, -77801), (59, 250055), (64, -77801), (66, -77801), (69, -77801), (71, -77801), (150, 80000)]),
    (2023, 3, &[(7, 60000), (9, 12600), (10, 70000), (12, 11000), (13, 1650), (27, 14250), (28, 7000), (29, 725), (45, 725), (46, 13525), (64, 13525), (66, 13525), (78, 13525), (87, 64276), (110, 77801), (120, 120033)]),
    (2023, 4, &[(10, 4000), (11, 160), (12, 350000), (13, 73500), (27, 73660), (28, 92500), (29, 19425), (30, 710000), (31, 149100), (36, 4000), (37, 160), (45, 168685), (46, -95025), (64, -95025), (66, -95025), (69, -159301), (71, -159301), (78, 64276), (110, 64276)]),
    (2024, 1, &[(7, 100001), (9, 21000), (10, 30000), (11, 6300), (27, 27300), (28, 8000), (29, 1680), (36, 30000), (37, 6300), (45, 7980), (46, 19320), (59, -60000), (64, 19320), (66, 19320), (69, 19320), (71, 19320)]),
    (2024, 2, &[(4, 50000), (6, 5000), (7, 20000), (9, 4200), (12, 200000), (13, 42000), (27, 51200), (28, 200000), (29, 42000), (45, 42000), (46, 9200), (64, 9200), (66, 9200), (69, 9200), (71, 9200), (120, -90000)]),
    (2024, 3, &[(150, 10000)]),
    (2024, 4, &[(7, 500000), (9, 105000), (27, 105000), (30, 500000), (31, 105000), (45, 105000)]),
    (2025, 1, &[(59, 150000)]),
    (2025, 2, &[(150, 10000)]),
    (2025, 3, &[(10, 600000), (11, 126000), (12, 9000), (27, 126000), (28, 100000), (29, 21000), (38, 600000), (39, 126000), (45, 147000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000)]),
    (2025, 4, &[(28, 10000), (29, 1050), (45, 1050), (46, -1050), (64, -1050), (66, -1050), (69, -22050), (71, -22050), (78, 21000), (110, 21000), (120, 500000)]),
    (2026, 1, &[(7, 200000), (9, 42000), (27, 42000), (28, 10000), (29, 2100), (45, 2100), (46, 39900), (64, 39900), (66, 39900), (69, 39900), (71, 39900)]),
    (2026, 2, &[(10, 300000), (11, 63000), (27, 63000), (36, 300000), (37, 63000), (45, 63000), (150, 30000)]),
    (2026, 3, &[(1, 70000), (3, 2800), (27, 2800), (28, 40000), (29, 8400), (45, 8400), (46, -5600), (64, -5600), (66, -5600), (69, -5600), (71, -5600)]),
    (2026, 4, &[(12, 100000), (13, 21000), (27, 21000), (28, 100000), (29, 21000), (45, 21000), (59, -70000), (69, -5600), (71, -5600), (78, 5600), (110, 5600)]),
];
const A_DE_TODO_MEZCLA_390: Esperado390 = &[
    (2020, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2021, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2022, &[(85, 15000), (86, -15000), (98, 15000)], &[], false),
    (2023, &[(1, 5000), (2, 200), (3, 30000), (4, 3000), (5, 660000), (6, 138600), (27, 481000), (28, 100350), (33, 1348000), (34, 246090), (47, 246090), (48, 271500), (49, 53851), (50, 1060000), (51, 222600), (64, 279341), (65, -33251), (84, -33251), (85, 15000), (86, -48251), (95, 111050), (98, 159301), (99, 775000), (103, 250055), (108, 1145088), (110, 120033), (545, 4000), (546, 160), (551, 88000), (552, 3780), (587, 4000), (588, 160), (597, 22000), (598, 2890), (603, 2000), (604, 200), (605, 269500), (606, 53651), (613, 1060000), (614, 222600), (637, 18000), (638, 2730), (700, 80000)], &[551], true),
    (2024, &[(3, 50000), (4, 5000), (5, 620001), (6, 130200), (27, 200000), (28, 42000), (33, 910001), (34, 183500), (47, 183500), (48, 208000), (49, 43680), (50, 500000), (51, 105000), (64, 154980), (65, 28520), (84, 28520), (86, 28520), (95, 28520), (99, 680001), (103, -60000), (108, 530001), (110, -90000), (551, 30000), (552, 6300), (597, 30000), (598, 6300), (605, 208000), (606, 43680), (613, 500000), (614, 105000), (637, 30000), (638, 6300), (700, 10000)], &[], true),
    (2025, &[(25, 600000), (26, 126000), (27, 9000), (33, 619000), (34, 126000), (47, 126000), (48, 110000), (49, 22050), (58, 600000), (59, 126000), (64, 148050), (65, -22050), (84, -22050), (86, -22050), (98, 22050), (99, 10000), (103, 150000), (108, 660000), (110, 500000), (605, 110000), (606, 22050), (633, 600000), (634, 126000), (700, 10000)], &[], true),
    (2026, &[(1, 70000), (2, 2800), (5, 200000), (6, 42000), (25, 300000), (26, 63000), (27, 100000), (28, 21000), (33, 700000), (34, 128800), (47, 128800), (48, 150000), (49, 31500), (56, 300000), (57, 63000), (64, 94500), (65, 34300), (84, 34300), (86, 34300), (95, 39900), (98, 5600), (99, 300000), (103, -70000), (108, 230000), (605, 150000), (606, 31500), (629, 300000), (630, 63000), (700, 30000)], &[], true),
];
const A_DE_TODO_MEZCLA_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 0, 0, 0),
    (2021, 2, 0, 0, 0, 0, 0),
    (2021, 3, 0, 0, 0, 0, 0),
    (2021, 4, 0, 0, 0, 0, 0),
    (2022, 1, 0, 0, 0, 0, 0),
    (2022, 2, 0, 0, 0, 0, 0),
    (2022, 3, 0, 0, 0, 0, 0),
    (2022, 4, 0, 0, 0, 0, 0),
    (2023, 1, 635000, 35250, 66956, 42756, 568044),
    (2023, 2, 965055, 47250, 136981, 62328, 828074),
    (2023, 3, 1145088, 64652, 284064, 64808, 861024),
    (2023, 4, 1145088, 64652, 419559, 54610, 725529),
    (2024, 1, 40001, 15000, 103322, 0, -63321),
    (2024, 2, 20001, 1500, 192915, 0, -172914),
    (2024, 3, 40001, 1500, 287059, 0, -247058),
    (2024, 4, 540001, 46500, 381532, 8341, 158469),
    (2025, 1, 150000, 22500, 92766, 3012, 57234),
    (2025, 2, 160000, 22500, 180505, 0, -20505),
    (2025, 3, 160000, 22500, 414588, 0, -254588),
    (2025, 4, 660000, 97500, 556125, 5467, 103875),
    (2026, 1, 200000, 30000, 141309, 3089, 58691),
    (2026, 2, 230000, 30000, 567864, 0, -337864),
    (2026, 3, 300000, 30000, 738930, 0, -438930),
    (2026, 4, 230000, 30000, 872208, 0, -642208),
    (2027, 1, 0, 0, 125989, 0, -125989),
    (2027, 2, 0, 0, 231648, 0, -231648),
    (2027, 3, 0, 0, 338467, 0, -338467),
    (2027, 4, 0, 0, 425585, 0, -425585),
];
const A_DE_TODO_MEZCLA_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 0, 0, 0),
    (2022, 0, 0, 0, 0),
    (2023, 1145088, 419559, 54610, 725529),
    (2024, 540001, 381532, 8341, 158469),
    (2025, 660000, 556125, 5467, 103875),
    (2026, 230000, 872208, 0, -642208),
    (2027, 0, 425585, 0, -425585),
];
const A_DE_TODO_MEZCLA_GASTOS: EsperadoGastos = &[
    ("g23", 2100, 2100, 10000, 12100, false),
    ("g24", 1050, 1050, 5000, 6050, false),
    ("g25", 1680, 1680, 8000, 8000, false),
    ("g26", 0, 0, 1200, 1200, false),
    ("g27", 25200, 25200, 120000, 120000, false),
    ("g28", 73500, 73500, 350000, 423500, false),
    ("g29", 2520, 101, 480, 14520, false),
    ("g30", 2100, 1050, 5000, 10000, false),
    ("g31", 5250, 5250, 25000, 30250, false),
    ("g32", 600, 0, 2667, 6000, false),
    ("g33", 1000, 0, 9135, 11000, false),
    ("g34", 200, 200, 2000, 2200, false),
    ("g35", 0, 0, 70000, 70000, false),
    ("g36", 0, 0, 60000, 60000, false),
    ("g37", 1050, 525, 0, 5000, false),
    ("g38", 630, 0, 3630, 3630, false),
    ("g39", 0, 0, 30000, 30000, false),
    ("g40", 160, 160, 4000, 4000, false),
    ("g41", 0, 0, 20000, 20000, false),
    ("g42", 8400, 8400, 40000, 40000, false),
    ("g43", 525, 525, 2500, 3025, false),
    ("g46", 84000, 84000, 400000, 484000, false),
    ("g47", 65100, 65100, 310000, 310000, false),
    ("g48", 10500, 10500, 50000, 60500, false),
    ("g49", 1680, 1680, 8000, 9680, false),
    ("g50", 6300, 6300, 30000, 30000, false),
    ("g51", 0, 0, 20000, 20000, false),
    ("g52", 42000, 42000, 200000, 200000, false),
    ("g53", 0, 0, 15000, 15000, false),
    ("g54", 105000, 105000, 500000, 605000, false),
    ("g55", 126000, 126000, 600000, 600000, false),
    ("g56", 21000, 21000, 100000, 121000, false),
    ("g57", 0, 0, 9000, 9000, false),
    ("g58", 2100, 1050, 5000, 12100, false),
    ("g59", 2100, 2100, 10000, 12100, false),
    ("g60", 63000, 63000, 300000, 300000, false),
    ("g61", 8400, 8400, 40000, 48400, false),
    ("g62", 21000, 21000, 100000, 100000, false),
];
const A_DE_TODO_MEZCLA_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3701, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 2424, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 4323, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 4323, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 4323, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 4323, en_actividad: true, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 7407, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9848, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 8696, en_actividad: true, devuelve: true },
];
const A_DE_TODO_MEZCLA_CUENTA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(1, 635000), (2, 24200), (3, 610800), (4, 122160), (6, 35250), (7, 86910), (12, 86910), (13, 10000), (14, 76910), (17, 76910), (19, 76910)]),
    (2023, 2, &[(1, 965055), (2, 74653), (3, 890402), (4, 178080), (5, 86910), (6, 47250), (7, 43920), (12, 43920), (13, 10000), (14, 33920), (17, 33920), (19, 33920)]),
    (2023, 3, &[(1, 1145088), (2, 219256), (3, 925832), (4, 185166), (5, 130830), (6, 64652), (7, -10316), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(1, 1145088), (2, 364949), (3, 780139), (4, 156028), (5, 130830), (6, 64652), (7, -39454), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(1, 40001), (2, 103322), (3, -63321), (6, 15000), (7, -15000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(1, 20001), (2, 192915), (3, -172914), (6, 1500), (7, -1500), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(1, 40001), (2, 287059), (3, -247058), (6, 1500), (7, -1500), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(1, 540001), (2, 373191), (3, 166810), (4, 33362), (6, 46500), (7, -13138), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(1, 150000), (2, 89754), (3, 60246), (4, 12049), (6, 22500), (7, -10451), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 2, &[(1, 160000), (2, 180505), (3, -20505), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 3, &[(1, 160000), (2, 414588), (3, -254588), (6, 22500), (7, -22500), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2025, 4, &[(1, 660000), (2, 550658), (3, 109342), (4, 21868), (6, 97500), (7, -75632), (13, 7500), (14, -7500), (17, -7500), (19, -7500)]),
    (2026, 1, &[(1, 200000), (2, 138220), (3, 61780), (4, 12356), (6, 30000), (7, -17644), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 230000), (2, 567864), (3, -337864), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(1, 300000), (2, 738930), (3, -438930), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 230000), (2, 872208), (3, -642208), (6, 30000), (7, -30000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 125989), (3, -125989), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 231648), (3, -231648), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 338467), (3, -338467), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 425585), (3, -425585), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const A_DE_TODO_MEZCLA_CUENTA_303: Esperado = &[
    (2020, 1, &[(87, 15000), (110, 15000)]),
    (2020, 2, &[(87, 15000), (110, 15000)]),
    (2020, 3, &[(87, 15000), (110, 15000)]),
    (2020, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2021, 1, &[(87, 15000), (110, 15000)]),
    (2021, 2, &[(87, 15000), (110, 15000)]),
    (2021, 3, &[(87, 15000), (110, 15000)]),
    (2021, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2022, 1, &[(87, 15000), (110, 15000)]),
    (2022, 2, &[(87, 15000), (110, 15000)]),
    (2022, 3, &[(87, 15000), (110, 15000)]),
    (2022, 4, &[(69, -15000), (71, -15000), (78, 15000), (110, 15000)]),
    (2023, 1, &[(1, 5000), (3, 200), (4, 30000), (6, 3000), (7, 600000), (9, 126000), (10, 8000), (11, 1680), (27, 130880), (28, 15000), (29, 3150), (36, 8000), (37, 1680), (45, 4830), (46, 126050), (64, 126050), (66, 126050), (69, 111050), (71, 111050), (78, 15000), (110, 15000)]),
    (2023, 2, &[(10, 10000), (11, 2100), (12, 120000), (13, 25200), (27, 27300), (28, 157000), (29, 30551), (30, 350000), (31, 73500), (36, 10000), (37, 1050), (45, 105101), (46, -77801), (59, 250055), (64, -77801), (66, -77801), (69, -77801), (71, -77801), (150, 80000)]),
    (2023, 3, &[(7, 60000), (9, 12600), (10, 70000), (12, 11000), (13, 1650), (27, 14250), (28, 7000), (29, 725), (45, 725), (46, 13525), (64, 13525), (66, 13525), (78, 13525), (87, 64276), (110, 77801), (120, 120033)]),
    (2023, 4, &[(10, 4000), (11, 160), (12, 350000), (13, 73500), (27, 73660), (28, 92500), (29, 19425), (30, 710000), (31, 149100), (36, 4000), (37, 160), (45, 168685), (46, -95025), (64, -95025), (66, -95025), (69, -159301), (71, -159301), (78, 64276), (110, 64276)]),
    (2024, 1, &[(7, 100001), (9, 21000), (10, 30000), (11, 6300), (27, 27300), (28, 8000), (29, 1680), (36, 30000), (37, 6300), (45, 7980), (46, 19320), (59, -60000), (64, 19320), (66, 19320), (69, 19320), (71, 19320)]),
    (2024, 2, &[(4, 50000), (6, 5000), (7, 20000), (9, 4200), (12, 200000), (13, 42000), (27, 51200), (28, 200000), (29, 42000), (45, 42000), (46, 9200), (64, 9200), (66, 9200), (69, 9200), (71, 9200), (120, -90000)]),
    (2024, 3, &[(150, 10000)]),
    (2024, 4, &[(7, 500000), (9, 105000), (27, 105000), (30, 500000), (31, 105000), (45, 105000)]),
    (2025, 1, &[(59, 150000)]),
    (2025, 2, &[(150, 10000)]),
    (2025, 3, &[(10, 600000), (11, 126000), (12, 9000), (27, 126000), (28, 100000), (29, 21000), (38, 600000), (39, 126000), (45, 147000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000)]),
    (2025, 4, &[(28, 10000), (29, 1050), (45, 1050), (46, -1050), (64, -1050), (66, -1050), (69, -22050), (71, -22050), (78, 21000), (110, 21000), (120, 500000)]),
    (2026, 1, &[(7, 200000), (9, 42000), (27, 42000), (28, 10000), (29, 2100), (45, 2100), (46, 39900), (64, 39900), (66, 39900), (69, 39900), (71, 39900)]),
    (2026, 2, &[(10, 300000), (11, 63000), (27, 63000), (36, 300000), (37, 63000), (45, 63000), (150, 30000)]),
    (2026, 3, &[(1, 70000), (3, 2800), (27, 2800), (28, 40000), (29, 8400), (45, 8400), (46, -5600), (64, -5600), (66, -5600), (69, -5600), (71, -5600)]),
    (2026, 4, &[(12, 100000), (13, 21000), (27, 21000), (28, 100000), (29, 21000), (45, 21000), (59, -70000), (69, -5600), (71, -5600), (78, 5600), (110, 5600)]),
];
const A_DE_TODO_MEZCLA_RN_ANTERIOR: RnAnterior = &[
    (2020, Some(0)),
    (2021, Some(0)),
    (2022, Some(0)),
    (2023, Some(0)),
    (2024, Some(725529)),
    (2025, Some(950050)),
    (2026, Some(103875)),
    (2027, Some(-642208)),
];
const A_DE_TODO_MEZCLA_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 1, 1, 15),
    (2024, 0, 1, 1),
    (2025, 0, 0, 5),
    (2026, 0, 0, 10),
    (2027, 0, 0, 0),
];
const A_DE_TODO_MEZCLA_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 54610, 162000, 563529, 1620),
    ("", 2024, 8341, 158469, 0, 0),
    ("", 2025, 5467, 103875, 0, 0),
    ("", 2026, 0, 0, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 54610, 162000, 563529, 810),
    ("andalucia", 2024, 8341, 158469, 0, 0),
    ("andalucia", 2025, 5467, 103875, 0, 0),
    ("andalucia", 2026, 0, 0, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 54610, 162000, 563529, 1578),
    ("castilla-leon", 2024, 8341, 158469, 0, 0),
    ("castilla-leon", 2025, 5467, 103875, 0, 0),
    ("castilla-leon", 2026, 0, 0, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn a_de_todo_mezcla_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: A_DE_TODO_MEZCLA_130, m303: A_DE_TODO_MEZCLA_303, m390: A_DE_TODO_MEZCLA_390, acumulado: A_DE_TODO_MEZCLA_ACUMULADO_130, renta: A_DE_TODO_MEZCLA_RENTA, gastos: A_DE_TODO_MEZCLA_GASTOS, estado: A_DE_TODO_MEZCLA_ESTADO, cuenta130: A_DE_TODO_MEZCLA_CUENTA_130, cuenta303: A_DE_TODO_MEZCLA_CUENTA_303, rn_anterior: A_DE_TODO_MEZCLA_RN_ANTERIOR, terceros: A_DE_TODO_MEZCLA_347_349, irpf: A_DE_TODO_MEZCLA_IRPF };
    let mut a = a_de_todo_mezcla();
    comprueba(&mut a, &esperado);
}

fn b_hacienda() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(None, None);
    {
        let o = a.opciones_mut();
        o.gdj = true;
        o.gdj_en_130 = true;
        o.rn_anterior.insert(2024, Eur::de_centimos(1500000));
        o.m2_vivienda = 0.0;
        o.m2_despacho = 0.0;
        o.personas_salud = 1;
        o.compensar_inicial = Eur::de_centimos(0);
        o.exento_130 = Exento130::Auto;
    }
    a.agrega_factura(Factura { numero: "2023-101".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f101", "2023-01-10", Operacion::Nacional, 1500, &[(300000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-102".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f102", "2023-02-10", Operacion::Nacional, 1500, &[(250000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-103".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f103", "2023-03-10", Operacion::Nacional, 0, &[(100000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-104".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f104", "2023-05-10", Operacion::Nacional, 1500, &[(250000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-105".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f105", "2023-08-10", Operacion::Nacional, 1500, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-106".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f106", "2023-11-10", Operacion::Nacional, 1500, &[(3000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-107".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f107", "2024-01-10", Operacion::Nacional, 1500, &[(4000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-108".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f108", "2024-04-10", Operacion::Nacional, 1500, &[(3000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-109".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f109", "2024-07-10", Operacion::Nacional, 1500, &[(2000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-110".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f110", "2024-10-10", Operacion::Nacional, 1500, &[(1000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-111".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f111", "2025-02-10", Operacion::Nacional, 0, &[(80000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-112".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f112", "2025-05-10", Operacion::Nacional, 1500, &[(900000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-113".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f113", "2025-11-10", Operacion::Nacional, 1500, &[(120000, 2100)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g114", "2023-01-15", "software", Origen::Espana, 20000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g115", "2023-04-15", "dietas", Origen::Espana, 4500, 1000, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g116", "2023-04-16", "vivienda", Origen::Espana, 9000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g117", "2023-06-15", "salud", Origen::Sin, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g118", "2023-09-15", "profesionales", Origen::Espana, 60000, 2100, None, Some(0), None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g119", "2024-02-15", "equipo", Origen::Espana, 150000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g120", "2024-08-15", "otros", Origen::Fuera, 30000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g121", "2025-03-15", "publicidad", Origen::Ue, 250000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g122", "2025-06-15", "equipo", Origen::Espana, 90000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g123", "2025-07-15", "mobiliario", Origen::Espana, 700000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g124", "2026-01-15", "ss", Origen::Sin, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g125", "2026-04-15", "software", Origen::Espana, 40000, 2100, None, None, None, false, "es", "", false, false) });
    a.presentado(Modelo::M130, 2024, Some(Trimestre::T1), Presentado { casillas: Some(casillas(&[(7, 100000), (15, 2000), (16, 10000), (19, -5000)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2024, Some(Trimestre::T2), Presentado { casillas: Some(casillas(&[(71, -20000), (87, 1000)])), negativo: Some(Negativo::Devolver) });
    a.presentado(Modelo::M303, 2024, Some(Trimestre::T3), Presentado { casillas: Some(casillas(&[(71, -8000), (87, 500)])), negativo: None });
    a.presentado(Modelo::M130, 2025, Some(Trimestre::T1), Presentado { casillas: Some(casillas(&[(1, 80000), (7, -12000), (19, -12000)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2025, Some(Trimestre::T3), Presentado { casillas: Some(casillas(&[(71, -1000), (87, 0)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2025, Some(Trimestre::T4), Presentado { casillas: Some(casillas(&[])), negativo: None });
    a
}

const B_HACIENDA_130: Esperado = &[
    (2023, 1, &[(1, 650000), (2, 64100), (3, 585900), (4, 117180), (6, 82500), (7, 34680), (12, 34680), (14, 34680), (17, 34680), (19, 34680)]),
    (2023, 2, &[(1, 900000), (2, 111980), (3, 788020), (4, 157604), (5, 34680), (6, 120000), (7, 2924), (12, 2924), (14, 2924), (17, 2924), (19, 2924)]),
    (2023, 3, &[(1, 1100000), (2, 193498), (3, 906502), (4, 181300), (5, 37604), (6, 150000), (7, -6304)]),
    (2023, 4, &[(1, 4100000), (2, 325267), (3, 3774733), (4, 754947), (5, 37604), (6, 600000), (7, 117343), (12, 117343), (14, 117343), (17, 117343), (19, 117343)]),
    (2024, 1, &[(1, 4000000), (2, 204669), (3, 3795331), (4, 759066), (6, 600000), (7, 159066), (12, 159066), (14, 159066), (17, 159066), (19, 159066)]),
    (2024, 2, &[(1, 7000000), (2, 214638), (3, 6785362), (4, 1357072), (5, 90000), (6, 1050000), (7, 217072), (12, 217072), (14, 217072), (15, 3000), (17, 214072), (19, 214072)]),
    (2024, 3, &[(1, 9000000), (2, 254468), (3, 8745532), (4, 1749106), (5, 90000), (6, 1350000), (7, 309106), (12, 309106), (14, 309106), (15, 3000), (17, 306106), (19, 306106)]),
    (2024, 4, &[(1, 10000000), (2, 264299), (3, 9735701), (4, 1947140), (5, 90000), (6, 1500000), (7, 357140), (12, 357140), (14, 357140), (15, 3000), (17, 354140), (19, 354140)]),
    (2025, 1, &[(1, 80000), (2, 259616), (3, -179616)]),
    (2025, 2, &[(1, 980000), (2, 305848), (3, 674152), (4, 134830), (6, 135000), (7, -170)]),
    (2025, 3, &[(1, 980000), (2, 335000), (3, 645000), (4, 129000), (6, 135000), (7, -6000)]),
    (2025, 4, &[(1, 1100000), (2, 372704), (3, 727296), (4, 145459), (6, 153000), (7, -7541)]),
    (2026, 1, &[(2, 62646), (3, -62646), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(2, 135656), (3, -135656), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(2, 169028), (3, -169028), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(2, 202400), (3, -202400), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 32646), (3, -32646)]),
    (2027, 2, &[(2, 65656), (3, -65656)]),
    (2027, 3, &[(2, 99028), (3, -99028)]),
    (2027, 4, &[(2, 131101), (3, -131101)]),
];
const B_HACIENDA_303: Esperado = &[
    (2023, 1, &[(7, 650000), (9, 136500), (27, 136500), (28, 20000), (29, 4200), (45, 4200), (46, 132300), (64, 132300), (66, 132300), (69, 132300), (71, 132300)]),
    (2023, 2, &[(7, 250000), (9, 52500), (27, 52500), (46, 52500), (64, 52500), (66, 52500), (69, 52500), (71, 52500)]),
    (2023, 3, &[(7, 200000), (9, 42000), (27, 42000), (46, 42000), (64, 42000), (66, 42000), (69, 42000), (71, 42000)]),
    (2023, 4, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 1, &[(7, 4000000), (9, 840000), (27, 840000), (28, 150000), (29, 31500), (45, 31500), (46, 808500), (64, 808500), (66, 808500), (69, 808500), (71, 808500)]),
    (2024, 2, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 3, &[(7, 2000000), (9, 420000), (12, 30000), (13, 6300), (27, 426300), (28, 30000), (29, 6300), (45, 6300), (46, 420000), (64, 420000), (66, 420000), (69, 419000), (71, 419000), (78, 1000), (110, 1000)]),
    (2024, 4, &[(7, 1000000), (9, 210000), (27, 210000), (46, 210000), (64, 210000), (66, 210000), (69, 201500), (71, 201500), (78, 8500), (110, 8500)]),
    (2025, 1, &[(7, 80000), (9, 16800), (10, 250000), (11, 52500), (27, 69300), (36, 250000), (37, 52500), (45, 52500), (46, 16800), (64, 16800), (66, 16800), (69, 16800), (71, 16800)]),
    (2025, 2, &[(7, 900000), (9, 189000), (27, 189000), (28, 90000), (29, 18900), (45, 18900), (46, 170100), (64, 170100), (66, 170100), (69, 170100), (71, 170100)]),
    (2025, 3, &[(30, 700000), (31, 147000), (45, 147000), (46, -147000), (64, -147000), (66, -147000), (69, -147000), (71, -147000)]),
    (2025, 4, &[(7, 120000), (9, 25200), (27, 25200), (46, 25200), (64, 25200), (66, 25200), (69, 24200), (71, 24200), (78, 1000), (110, 1000)]),
    (2026, 2, &[(28, 40000), (29, 8400), (45, 8400), (46, -8400), (64, -8400), (66, -8400), (69, -8400), (71, -8400)]),
    (2026, 3, &[(87, 8400), (110, 8400)]),
    (2026, 4, &[(69, -8400), (71, -8400), (78, 8400), (110, 8400)]),
];
const B_HACIENDA_390: Esperado390 = &[
    (2023, &[(5, 4100000), (6, 861000), (33, 4100000), (34, 861000), (47, 861000), (48, 20000), (49, 4200), (64, 4200), (65, 856800), (84, 856800), (86, 856800), (95, 856800), (99, 4100000), (108, 4100000), (605, 20000), (606, 4200)], &[], true),
    (2024, &[(5, 5000000), (6, 1050000), (33, 5000000), (34, 1050000), (47, 1050000), (48, 150000), (49, 31500), (64, 31500), (65, 1018500), (84, 1018500), (86, 1018500), (95, 1010000), (99, 5000000), (108, 5000000), (605, 150000), (606, 31500)], &[], true),
    (2025, &[(5, 980000), (6, 205800), (33, 1230000), (34, 258300), (47, 258300), (48, 90000), (49, 18900), (64, 71400), (65, 186900), (84, 186900), (86, 186900), (95, 186900), (99, 980000), (108, 980000), (551, 250000), (552, 52500), (597, 250000), (598, 52500), (605, 90000), (606, 18900), (637, 250000), (638, 52500), (662, 1000)], &[], true),
    (2026, &[(48, 40000), (49, 8400), (64, 8400), (65, -8400), (84, -8400), (86, -8400), (97, 8400), (605, 40000), (606, 8400)], &[], false),
];
const B_HACIENDA_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 0, 0, 0),
    (2021, 2, 0, 0, 0, 0, 0),
    (2021, 3, 0, 0, 0, 0, 0),
    (2021, 4, 0, 0, 0, 0, 0),
    (2022, 1, 0, 0, 0, 0, 0),
    (2022, 2, 0, 0, 0, 0, 0),
    (2022, 3, 0, 0, 0, 0, 0),
    (2022, 4, 0, 0, 0, 0, 0),
    (2023, 1, 650000, 82500, 64100, 44100, 585900),
    (2023, 2, 900000, 120000, 111980, 59313, 788020),
    (2023, 3, 1100000, 150000, 193498, 68231, 906502),
    (2023, 4, 4100000, 600000, 325267, 200000, 3774733),
    (2024, 1, 4000000, 600000, 204669, 199754, 3795331),
    (2024, 2, 7000000, 1050000, 214638, 200000, 6785362),
    (2024, 3, 9000000, 1350000, 254468, 200000, 8745532),
    (2024, 4, 10000000, 1500000, 264299, 200000, 9735701),
    (2025, 1, 80000, 0, 259616, 0, -179616),
    (2025, 2, 980000, 135000, 305848, 35482, 674152),
    (2025, 3, 980000, 135000, 335000, 33947, 645000),
    (2025, 4, 1100000, 153000, 372704, 38279, 727296),
    (2026, 1, 0, 0, 62646, 0, -62646),
    (2026, 2, 0, 0, 135656, 0, -135656),
    (2026, 3, 0, 0, 169028, 0, -169028),
    (2026, 4, 0, 0, 202400, 0, -202400),
    (2027, 1, 0, 0, 32646, 0, -32646),
    (2027, 2, 0, 0, 65656, 0, -65656),
    (2027, 3, 0, 0, 99028, 0, -99028),
    (2027, 4, 0, 0, 131101, 0, -131101),
];
const B_HACIENDA_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 0, 0, 0),
    (2022, 0, 0, 0, 0),
    (2023, 4100000, 325267, 200000, 3774733),
    (2024, 10000000, 264299, 200000, 9735701),
    (2025, 1100000, 372704, 38279, 727296),
    (2026, 0, 202400, 0, -202400),
    (2027, 0, 131101, 0, -131101),
];
const B_HACIENDA_GASTOS: EsperadoGastos = &[
    ("g114", 4200, 4200, 20000, 24200, false),
    ("g115", 450, 0, 2667, 4950, false),
    ("g116", 1890, 0, 0, 10890, false),
    ("g117", 0, 0, 30000, 30000, false),
    ("g118", 12600, 0, 72600, 72600, false),
    ("g119", 31500, 31500, 150000, 181500, false),
    ("g120", 6300, 6300, 30000, 30000, false),
    ("g121", 52500, 52500, 250000, 250000, false),
    ("g122", 18900, 18900, 90000, 108900, false),
    ("g123", 147000, 147000, 700000, 847000, false),
    ("g124", 0, 0, 30000, 30000, false),
    ("g125", 8400, 8400, 40000, 48400, false),
];
const B_HACIENDA_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 8462, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: true, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: true, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9273, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9273, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9273, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9273, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
];
const B_HACIENDA_CUENTA_130: Esperado = &[
    (2023, 1, &[(1, 650000), (2, 64100), (3, 585900), (4, 117180), (6, 82500), (7, 34680), (12, 34680), (14, 34680), (17, 34680), (19, 34680)]),
    (2023, 2, &[(1, 900000), (2, 111980), (3, 788020), (4, 157604), (5, 34680), (6, 120000), (7, 2924), (12, 2924), (14, 2924), (17, 2924), (19, 2924)]),
    (2023, 3, &[(1, 1100000), (2, 193498), (3, 906502), (4, 181300), (5, 37604), (6, 150000), (7, -6304)]),
    (2023, 4, &[(1, 4100000), (2, 325267), (3, 3774733), (4, 754947), (5, 37604), (6, 600000), (7, 117343), (12, 117343), (14, 117343), (17, 117343), (19, 117343)]),
    (2024, 1, &[(7, 100000), (15, 2000), (16, 10000), (19, -5000)]),
    (2024, 2, &[(1, 7000000), (2, 214638), (3, 6785362), (4, 1357072), (5, 90000), (6, 1050000), (7, 217072), (12, 217072), (14, 217072), (15, 3000), (17, 214072), (19, 214072)]),
    (2024, 3, &[(1, 9000000), (2, 254468), (3, 8745532), (4, 1749106), (5, 90000), (6, 1350000), (7, 309106), (12, 309106), (14, 309106), (15, 3000), (17, 306106), (19, 306106)]),
    (2024, 4, &[(1, 10000000), (2, 264299), (3, 9735701), (4, 1947140), (5, 90000), (6, 1500000), (7, 357140), (12, 357140), (14, 357140), (15, 3000), (17, 354140), (19, 354140)]),
    (2025, 1, &[(1, 80000), (7, -12000), (19, -12000)]),
    (2025, 2, &[(1, 980000), (2, 305848), (3, 674152), (4, 134830), (6, 135000), (7, -170)]),
    (2025, 3, &[(1, 980000), (2, 335000), (3, 645000), (4, 129000), (6, 135000), (7, -6000)]),
    (2025, 4, &[(1, 1100000), (2, 372704), (3, 727296), (4, 145459), (6, 153000), (7, -7541)]),
    (2026, 1, &[(2, 62646), (3, -62646), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(2, 135656), (3, -135656), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(2, 169028), (3, -169028), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(2, 202400), (3, -202400), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 32646), (3, -32646)]),
    (2027, 2, &[(2, 65656), (3, -65656)]),
    (2027, 3, &[(2, 99028), (3, -99028)]),
    (2027, 4, &[(2, 131101), (3, -131101)]),
];
const B_HACIENDA_CUENTA_303: Esperado = &[
    (2023, 1, &[(7, 650000), (9, 136500), (27, 136500), (28, 20000), (29, 4200), (45, 4200), (46, 132300), (64, 132300), (66, 132300), (69, 132300), (71, 132300)]),
    (2023, 2, &[(7, 250000), (9, 52500), (27, 52500), (46, 52500), (64, 52500), (66, 52500), (69, 52500), (71, 52500)]),
    (2023, 3, &[(7, 200000), (9, 42000), (27, 42000), (46, 42000), (64, 42000), (66, 42000), (69, 42000), (71, 42000)]),
    (2023, 4, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 1, &[(7, 4000000), (9, 840000), (27, 840000), (28, 150000), (29, 31500), (45, 31500), (46, 808500), (64, 808500), (66, 808500), (69, 808500), (71, 808500)]),
    (2024, 2, &[(71, -20000), (87, 1000)]),
    (2024, 3, &[(71, -8000), (87, 500)]),
    (2024, 4, &[(7, 1000000), (9, 210000), (27, 210000), (46, 210000), (64, 210000), (66, 210000), (69, 201500), (71, 201500), (78, 8500), (110, 8500)]),
    (2025, 1, &[(7, 80000), (9, 16800), (10, 250000), (11, 52500), (27, 69300), (36, 250000), (37, 52500), (45, 52500), (46, 16800), (64, 16800), (66, 16800), (69, 16800), (71, 16800)]),
    (2025, 2, &[(7, 900000), (9, 189000), (27, 189000), (28, 90000), (29, 18900), (45, 18900), (46, 170100), (64, 170100), (66, 170100), (69, 170100), (71, 170100)]),
    (2025, 3, &[(71, -1000)]),
    (2026, 2, &[(28, 40000), (29, 8400), (45, 8400), (46, -8400), (64, -8400), (66, -8400), (69, -8400), (71, -8400)]),
    (2026, 3, &[(87, 8400), (110, 8400)]),
    (2026, 4, &[(69, -8400), (71, -8400), (78, 8400), (110, 8400)]),
];
const B_HACIENDA_RN_ANTERIOR: RnAnterior = &[
    (2020, None),
    (2021, None),
    (2022, None),
    (2023, None),
    (2024, Some(1500000)),
    (2025, Some(9735701)),
    (2026, Some(727296)),
    (2027, None),
];
const B_HACIENDA_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 0, 0, 0),
    (2024, 0, 0, 0),
    (2025, 0, 1, 1),
    (2026, 0, 0, 0),
    (2027, 0, 0, 0),
];
const B_HACIENDA_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 200000, 0, 3774733, 861352),
    ("", 2024, 200000, 0, 9735701, 3365766),
    ("", 2025, 38279, 162000, 565296, 1956),
    ("", 2026, 0, 0, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 200000, 0, 3774733, 854997),
    ("andalucia", 2024, 200000, 0, 9735701, 3359411),
    ("andalucia", 2025, 38279, 162000, 565296, 978),
    ("andalucia", 2026, 0, 0, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 200000, 0, 3774733, 842902),
    ("castilla-leon", 2024, 200000, 0, 9735701, 3329737),
    ("castilla-leon", 2025, 38279, 162000, 565296, 1905),
    ("castilla-leon", 2026, 0, 0, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn b_hacienda_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: B_HACIENDA_130, m303: B_HACIENDA_303, m390: B_HACIENDA_390, acumulado: B_HACIENDA_ACUMULADO_130, renta: B_HACIENDA_RENTA, gastos: B_HACIENDA_GASTOS, estado: B_HACIENDA_ESTADO, cuenta130: B_HACIENDA_CUENTA_130, cuenta303: B_HACIENDA_CUENTA_303, rn_anterior: B_HACIENDA_RN_ANTERIOR, terceros: B_HACIENDA_347_349, irpf: B_HACIENDA_IRPF };
    let mut a = b_hacienda();
    comprueba(&mut a, &esperado);
}

fn b_hacienda_mezcla() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(None, None);
    {
        let o = a.opciones_mut();
        o.gdj = true;
        o.gdj_en_130 = true;
        o.rn_anterior.insert(2024, Eur::de_centimos(1500000));
        o.m2_vivienda = 0.0;
        o.m2_despacho = 0.0;
        o.personas_salud = 1;
        o.compensar_inicial = Eur::de_centimos(0);
        o.exento_130 = Exento130::Auto;
    }
    a.agrega_factura(Factura { numero: "2023-101".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f101", "2023-01-10", Operacion::Nacional, 1500, &[(300000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-102".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f102", "2023-02-10", Operacion::Nacional, 1500, &[(250000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-103".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f103", "2023-03-10", Operacion::Ue, 0, &[(100000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-104".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f104", "2023-05-10", Operacion::Nacional, 1500, &[(250000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-105".into(), cliente: cliente("", "", "ES"), ..fct("f105", "2023-08-10", Operacion::Fuera, 1500, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2023-106".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f106", "2023-11-10", Operacion::Nacional, 1500, &[(3000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-107".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f107", "2024-01-10", Operacion::Nacional, 1500, &[(4000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-108".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f108", "2024-04-10", Operacion::Nacional, 1500, &[(3000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-109".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f109", "2024-07-10", Operacion::Ue, 1500, &[(2000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2024-110".into(), cliente: cliente("", "", "ES"), ..fct("f110", "2024-10-10", Operacion::Nacional, 1500, &[(1000000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-111".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f111", "2025-02-10", Operacion::Fuera, 1500, &[(80000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-112".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f112", "2025-05-10", Operacion::Nacional, 1500, &[(900000, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-113".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f113", "2025-11-10", Operacion::Nacional, 1500, &[(120000, 2100)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g114", "2023-01-15", "software", Origen::Espana, 20000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g115", "2023-04-15", "dietas", Origen::Espana, 4500, 1000, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g116", "2023-04-16", "vivienda", Origen::Ue, 9000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g117", "2023-06-15", "salud", Origen::Espana, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g118", "2023-09-15", "profesionales", Origen::Fuera, 60000, 2100, None, Some(0), None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g119", "2024-02-15", "equipo", Origen::Espana, 150000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g120", "2024-08-15", "otros", Origen::Espana, 30000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g121", "2025-03-15", "publicidad", Origen::Ue, 250000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g122", "2025-06-15", "equipo", Origen::Espana, 90000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g123", "2025-07-15", "mobiliario", Origen::Fuera, 700000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g124", "2026-01-15", "ss", Origen::Sin, 30000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g125", "2026-04-15", "software", Origen::Espana, 40000, 2100, None, None, None, false, "es", "", false, false) });
    a.presentado(Modelo::M130, 2024, Some(Trimestre::T1), Presentado { casillas: Some(casillas(&[(7, 100000), (15, 2000), (16, 10000), (19, -5000)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2024, Some(Trimestre::T2), Presentado { casillas: Some(casillas(&[(71, -20000), (87, 1000)])), negativo: Some(Negativo::Devolver) });
    a.presentado(Modelo::M303, 2024, Some(Trimestre::T3), Presentado { casillas: Some(casillas(&[(71, -8000), (87, 500)])), negativo: None });
    a.presentado(Modelo::M130, 2025, Some(Trimestre::T1), Presentado { casillas: Some(casillas(&[(1, 80000), (7, -12000), (19, -12000)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2025, Some(Trimestre::T3), Presentado { casillas: Some(casillas(&[(71, -1000), (87, 0)])), negativo: Some(Negativo::Compensar) });
    a.presentado(Modelo::M303, 2025, Some(Trimestre::T4), Presentado { casillas: Some(casillas(&[])), negativo: None });
    a
}

const B_HACIENDA_MEZCLA_130: Esperado = &[
    (2023, 1, &[(1, 650000), (2, 64100), (3, 585900), (4, 117180), (6, 82500), (7, 34680), (12, 34680), (14, 34680), (17, 34680), (19, 34680)]),
    (2023, 2, &[(1, 900000), (2, 111980), (3, 788020), (4, 157604), (5, 34680), (6, 120000), (7, 2924), (12, 2924), (14, 2924), (17, 2924), (19, 2924)]),
    (2023, 3, &[(1, 1100000), (2, 193498), (3, 906502), (4, 181300), (5, 37604), (6, 150000), (7, -6304)]),
    (2023, 4, &[(1, 4100000), (2, 325267), (3, 3774733), (4, 754947), (5, 37604), (6, 600000), (7, 117343), (12, 117343), (14, 117343), (17, 117343), (19, 117343)]),
    (2024, 1, &[(1, 4000000), (2, 204669), (3, 3795331), (4, 759066), (6, 600000), (7, 159066), (12, 159066), (14, 159066), (17, 159066), (19, 159066)]),
    (2024, 2, &[(1, 7000000), (2, 214638), (3, 6785362), (4, 1357072), (5, 90000), (6, 1050000), (7, 217072), (12, 217072), (14, 217072), (15, 3000), (17, 214072), (19, 214072)]),
    (2024, 3, &[(1, 9000000), (2, 254468), (3, 8745532), (4, 1749106), (5, 90000), (6, 1350000), (7, 309106), (12, 309106), (14, 309106), (15, 3000), (17, 306106), (19, 306106)]),
    (2024, 4, &[(1, 10000000), (2, 264299), (3, 9735701), (4, 1947140), (5, 90000), (6, 1500000), (7, 357140), (12, 357140), (14, 357140), (15, 3000), (17, 354140), (19, 354140)]),
    (2025, 1, &[(1, 80000), (2, 259616), (3, -179616), (6, 12000), (7, -12000)]),
    (2025, 2, &[(1, 980000), (2, 305848), (3, 674152), (4, 134830), (6, 147000), (7, -12170)]),
    (2025, 3, &[(1, 980000), (2, 335000), (3, 645000), (4, 129000), (6, 147000), (7, -18000)]),
    (2025, 4, &[(1, 1100000), (2, 372704), (3, 727296), (4, 145459), (6, 165000), (7, -19541)]),
    (2026, 1, &[(2, 62646), (3, -62646), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(2, 135656), (3, -135656), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(2, 169028), (3, -169028), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(2, 202400), (3, -202400), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 32646), (3, -32646)]),
    (2027, 2, &[(2, 65656), (3, -65656)]),
    (2027, 3, &[(2, 99028), (3, -99028)]),
    (2027, 4, &[(2, 131101), (3, -131101)]),
];
const B_HACIENDA_MEZCLA_303: Esperado = &[
    (2023, 1, &[(7, 550000), (9, 115500), (27, 115500), (28, 20000), (29, 4200), (45, 4200), (46, 111300), (59, 100000), (64, 111300), (66, 111300), (69, 111300), (71, 111300)]),
    (2023, 2, &[(7, 250000), (9, 52500), (10, 9000), (11, 1890), (27, 54390), (46, 54390), (64, 54390), (66, 54390), (69, 54390), (71, 54390)]),
    (2023, 3, &[(12, 60000), (13, 12600), (27, 12600), (46, 12600), (64, 12600), (66, 12600), (69, 12600), (71, 12600), (120, 200000)]),
    (2023, 4, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 1, &[(7, 4000000), (9, 840000), (27, 840000), (28, 150000), (29, 31500), (45, 31500), (46, 808500), (64, 808500), (66, 808500), (69, 808500), (71, 808500)]),
    (2024, 2, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 3, &[(28, 30000), (29, 6300), (45, 6300), (46, -6300), (59, 2000000), (64, -6300), (66, -6300), (69, -6300), (71, -6300), (87, 1000), (110, 1000)]),
    (2024, 4, &[(7, 1000000), (9, 210000), (27, 210000), (46, 210000), (64, 210000), (66, 210000), (69, 201500), (71, 201500), (78, 8500), (110, 8500)]),
    (2025, 1, &[(10, 250000), (11, 52500), (27, 52500), (36, 250000), (37, 52500), (45, 52500), (120, 80000)]),
    (2025, 2, &[(7, 900000), (9, 189000), (27, 189000), (28, 90000), (29, 18900), (45, 18900), (46, 170100), (64, 170100), (66, 170100), (69, 170100), (71, 170100)]),
    (2025, 3, &[(12, 700000), (13, 147000), (27, 147000), (30, 700000), (31, 147000), (45, 147000)]),
    (2025, 4, &[(7, 120000), (9, 25200), (27, 25200), (46, 25200), (64, 25200), (66, 25200), (69, 24200), (71, 24200), (78, 1000), (110, 1000)]),
    (2026, 2, &[(28, 40000), (29, 8400), (45, 8400), (46, -8400), (64, -8400), (66, -8400), (69, -8400), (71, -8400)]),
    (2026, 3, &[(87, 8400), (110, 8400)]),
    (2026, 4, &[(69, -8400), (71, -8400), (78, 8400), (110, 8400)]),
];
const B_HACIENDA_MEZCLA_390: Esperado390 = &[
    (2023, &[(5, 3800000), (6, 798000), (27, 60000), (28, 12600), (33, 3869000), (34, 812490), (47, 812490), (48, 20000), (49, 4200), (64, 4200), (65, 808290), (84, 808290), (86, 808290), (95, 808290), (99, 3800000), (103, 100000), (108, 4100000), (110, 200000), (551, 9000), (552, 1890), (605, 20000), (606, 4200)], &[], true),
    (2024, &[(5, 5000000), (6, 1050000), (33, 5000000), (34, 1050000), (47, 1050000), (48, 150000), (49, 31500), (64, 31500), (65, 1018500), (84, 1018500), (86, 1018500), (95, 1010000), (99, 5000000), (108, 5000000), (605, 150000), (606, 31500)], &[], true),
    (2025, &[(5, 900000), (6, 189000), (33, 1150000), (34, 241500), (47, 241500), (48, 90000), (49, 18900), (64, 71400), (65, 170100), (84, 170100), (86, 170100), (95, 170100), (99, 900000), (108, 980000), (110, 80000), (551, 250000), (552, 52500), (597, 250000), (598, 52500), (605, 90000), (606, 18900), (637, 250000), (638, 52500), (662, 1000)], &[], true),
    (2026, &[(48, 40000), (49, 8400), (64, 8400), (65, -8400), (84, -8400), (86, -8400), (97, 8400), (605, 40000), (606, 8400)], &[], false),
];
const B_HACIENDA_MEZCLA_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 0, 0, 0),
    (2021, 2, 0, 0, 0, 0, 0),
    (2021, 3, 0, 0, 0, 0, 0),
    (2021, 4, 0, 0, 0, 0, 0),
    (2022, 1, 0, 0, 0, 0, 0),
    (2022, 2, 0, 0, 0, 0, 0),
    (2022, 3, 0, 0, 0, 0, 0),
    (2022, 4, 0, 0, 0, 0, 0),
    (2023, 1, 650000, 82500, 64100, 44100, 585900),
    (2023, 2, 900000, 120000, 111980, 59313, 788020),
    (2023, 3, 1100000, 150000, 193498, 68231, 906502),
    (2023, 4, 4100000, 600000, 325267, 200000, 3774733),
    (2024, 1, 4000000, 600000, 204669, 199754, 3795331),
    (2024, 2, 7000000, 1050000, 214638, 200000, 6785362),
    (2024, 3, 9000000, 1350000, 254468, 200000, 8745532),
    (2024, 4, 10000000, 1500000, 264299, 200000, 9735701),
    (2025, 1, 80000, 12000, 259616, 0, -179616),
    (2025, 2, 980000, 147000, 305848, 35482, 674152),
    (2025, 3, 980000, 147000, 335000, 33947, 645000),
    (2025, 4, 1100000, 165000, 372704, 38279, 727296),
    (2026, 1, 0, 0, 62646, 0, -62646),
    (2026, 2, 0, 0, 135656, 0, -135656),
    (2026, 3, 0, 0, 169028, 0, -169028),
    (2026, 4, 0, 0, 202400, 0, -202400),
    (2027, 1, 0, 0, 32646, 0, -32646),
    (2027, 2, 0, 0, 65656, 0, -65656),
    (2027, 3, 0, 0, 99028, 0, -99028),
    (2027, 4, 0, 0, 131101, 0, -131101),
];
const B_HACIENDA_MEZCLA_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 0, 0, 0),
    (2022, 0, 0, 0, 0),
    (2023, 4100000, 325267, 200000, 3774733),
    (2024, 10000000, 264299, 200000, 9735701),
    (2025, 1100000, 372704, 38279, 727296),
    (2026, 0, 202400, 0, -202400),
    (2027, 0, 131101, 0, -131101),
];
const B_HACIENDA_MEZCLA_GASTOS: EsperadoGastos = &[
    ("g114", 4200, 4200, 20000, 24200, false),
    ("g115", 450, 0, 2667, 4950, false),
    ("g116", 1890, 0, 0, 9000, false),
    ("g117", 0, 0, 30000, 30000, false),
    ("g118", 12600, 0, 72600, 60000, false),
    ("g119", 31500, 31500, 150000, 181500, false),
    ("g120", 6300, 6300, 30000, 36300, false),
    ("g121", 52500, 52500, 250000, 250000, false),
    ("g122", 18900, 18900, 90000, 108900, false),
    ("g123", 147000, 147000, 700000, 700000, false),
    ("g124", 0, 0, 30000, 30000, false),
    ("g125", 8400, 8400, 40000, 48400, false),
];
const B_HACIENDA_MEZCLA_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 8462, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: true, se_libra: false, exento: false, sugerido: 1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: true, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: true },
    Estado { anio: 2024, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 9756, en_actividad: true, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: true, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: false, se_libra: true, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: true },
];
const B_HACIENDA_MEZCLA_CUENTA_130: Esperado = &[
    (2023, 1, &[(1, 650000), (2, 64100), (3, 585900), (4, 117180), (6, 82500), (7, 34680), (12, 34680), (14, 34680), (17, 34680), (19, 34680)]),
    (2023, 2, &[(1, 900000), (2, 111980), (3, 788020), (4, 157604), (5, 34680), (6, 120000), (7, 2924), (12, 2924), (14, 2924), (17, 2924), (19, 2924)]),
    (2023, 3, &[(1, 1100000), (2, 193498), (3, 906502), (4, 181300), (5, 37604), (6, 150000), (7, -6304)]),
    (2023, 4, &[(1, 4100000), (2, 325267), (3, 3774733), (4, 754947), (5, 37604), (6, 600000), (7, 117343), (12, 117343), (14, 117343), (17, 117343), (19, 117343)]),
    (2024, 1, &[(7, 100000), (15, 2000), (16, 10000), (19, -5000)]),
    (2024, 2, &[(1, 7000000), (2, 214638), (3, 6785362), (4, 1357072), (5, 90000), (6, 1050000), (7, 217072), (12, 217072), (14, 217072), (15, 3000), (17, 214072), (19, 214072)]),
    (2024, 3, &[(1, 9000000), (2, 254468), (3, 8745532), (4, 1749106), (5, 90000), (6, 1350000), (7, 309106), (12, 309106), (14, 309106), (15, 3000), (17, 306106), (19, 306106)]),
    (2024, 4, &[(1, 10000000), (2, 264299), (3, 9735701), (4, 1947140), (5, 90000), (6, 1500000), (7, 357140), (12, 357140), (14, 357140), (15, 3000), (17, 354140), (19, 354140)]),
    (2025, 1, &[(1, 80000), (7, -12000), (19, -12000)]),
    (2025, 2, &[(1, 980000), (2, 305848), (3, 674152), (4, 134830), (6, 147000), (7, -12170)]),
    (2025, 3, &[(1, 980000), (2, 335000), (3, 645000), (4, 129000), (6, 147000), (7, -18000)]),
    (2025, 4, &[(1, 1100000), (2, 372704), (3, 727296), (4, 145459), (6, 165000), (7, -19541)]),
    (2026, 1, &[(2, 62646), (3, -62646), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(2, 135656), (3, -135656), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 3, &[(2, 169028), (3, -169028), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(2, 202400), (3, -202400), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 32646), (3, -32646)]),
    (2027, 2, &[(2, 65656), (3, -65656)]),
    (2027, 3, &[(2, 99028), (3, -99028)]),
    (2027, 4, &[(2, 131101), (3, -131101)]),
];
const B_HACIENDA_MEZCLA_CUENTA_303: Esperado = &[
    (2023, 1, &[(7, 550000), (9, 115500), (27, 115500), (28, 20000), (29, 4200), (45, 4200), (46, 111300), (59, 100000), (64, 111300), (66, 111300), (69, 111300), (71, 111300)]),
    (2023, 2, &[(7, 250000), (9, 52500), (10, 9000), (11, 1890), (27, 54390), (46, 54390), (64, 54390), (66, 54390), (69, 54390), (71, 54390)]),
    (2023, 3, &[(12, 60000), (13, 12600), (27, 12600), (46, 12600), (64, 12600), (66, 12600), (69, 12600), (71, 12600), (120, 200000)]),
    (2023, 4, &[(7, 3000000), (9, 630000), (27, 630000), (46, 630000), (64, 630000), (66, 630000), (69, 630000), (71, 630000)]),
    (2024, 1, &[(7, 4000000), (9, 840000), (27, 840000), (28, 150000), (29, 31500), (45, 31500), (46, 808500), (64, 808500), (66, 808500), (69, 808500), (71, 808500)]),
    (2024, 2, &[(71, -20000), (87, 1000)]),
    (2024, 3, &[(71, -8000), (87, 500)]),
    (2024, 4, &[(7, 1000000), (9, 210000), (27, 210000), (46, 210000), (64, 210000), (66, 210000), (69, 201500), (71, 201500), (78, 8500), (110, 8500)]),
    (2025, 1, &[(10, 250000), (11, 52500), (27, 52500), (36, 250000), (37, 52500), (45, 52500), (120, 80000)]),
    (2025, 2, &[(7, 900000), (9, 189000), (27, 189000), (28, 90000), (29, 18900), (45, 18900), (46, 170100), (64, 170100), (66, 170100), (69, 170100), (71, 170100)]),
    (2025, 3, &[(71, -1000)]),
    (2026, 2, &[(28, 40000), (29, 8400), (45, 8400), (46, -8400), (64, -8400), (66, -8400), (69, -8400), (71, -8400)]),
    (2026, 3, &[(87, 8400), (110, 8400)]),
    (2026, 4, &[(69, -8400), (71, -8400), (78, 8400), (110, 8400)]),
];
const B_HACIENDA_MEZCLA_RN_ANTERIOR: RnAnterior = &[
    (2020, None),
    (2021, None),
    (2022, None),
    (2023, None),
    (2024, Some(1500000)),
    (2025, Some(9735701)),
    (2026, Some(727296)),
    (2027, None),
];
const B_HACIENDA_MEZCLA_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 0, 0, 3),
    (2024, 0, 0, 4),
    (2025, 0, 0, 1),
    (2026, 0, 0, 0),
    (2027, 0, 0, 0),
];
const B_HACIENDA_MEZCLA_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 200000, 0, 3774733, 861352),
    ("", 2024, 200000, 0, 9735701, 3365766),
    ("", 2025, 38279, 162000, 565296, 1956),
    ("", 2026, 0, 0, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 200000, 0, 3774733, 854997),
    ("andalucia", 2024, 200000, 0, 9735701, 3359411),
    ("andalucia", 2025, 38279, 162000, 565296, 978),
    ("andalucia", 2026, 0, 0, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 200000, 0, 3774733, 842902),
    ("castilla-leon", 2024, 200000, 0, 9735701, 3329737),
    ("castilla-leon", 2025, 38279, 162000, 565296, 1905),
    ("castilla-leon", 2026, 0, 0, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn b_hacienda_mezcla_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: B_HACIENDA_MEZCLA_130, m303: B_HACIENDA_MEZCLA_303, m390: B_HACIENDA_MEZCLA_390, acumulado: B_HACIENDA_MEZCLA_ACUMULADO_130, renta: B_HACIENDA_MEZCLA_RENTA, gastos: B_HACIENDA_MEZCLA_GASTOS, estado: B_HACIENDA_MEZCLA_ESTADO, cuenta130: B_HACIENDA_MEZCLA_CUENTA_130, cuenta303: B_HACIENDA_MEZCLA_CUENTA_303, rn_anterior: B_HACIENDA_MEZCLA_RN_ANTERIOR, terceros: B_HACIENDA_MEZCLA_347_349, irpf: B_HACIENDA_MEZCLA_IRPF };
    let mut a = b_hacienda_mezcla();
    comprueba(&mut a, &esperado);
}

fn c_sin_gdj() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(Some(fecha("2025-06-01")), None);
    {
        let o = a.opciones_mut();
        o.gdj = false;
        o.gdj_en_130 = true;
        o.rn_anterior.insert(2025, Eur::de_centimos(1100050));
        o.rn_anterior.insert(2026, Eur::de_centimos(0));
        o.m2_vivienda = 50.0;
        o.m2_despacho = 100.0;
        o.personas_salud = 3;
        o.compensar_inicial = Eur::de_centimos(9999);
        o.exento_130 = Exento130::No;
    }
    a.agrega_factura(Factura { numero: "2025-201".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f201", "2025-07-01", Operacion::Nacional, 1500, &[(100000, 2100), (25, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-202".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f202", "2025-08-01", Operacion::Nacional, 1500, &[(12345, 1000)]) });
    a.agrega_factura(Factura { numero: "2026-203".into(), cliente: cliente("Cliente nacional", "", "ES"), fecha_operacion: Some(fecha("2025-12-31")), ..fct("f203", "2026-01-05", Operacion::Nacional, 1500, &[(40000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-204".into(), cliente: cliente("Cliente ", "", "ES"), ..fct("f204", "2026-02-01", Operacion::SinClasificar, 0, &[(15000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-205".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f205", "2026-05-01", Operacion::Nacional, 0, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-206".into(), cliente: cliente("Cliente nacional", "", "ES"), ..fct("f206", "2026-08-01", Operacion::Nacional, 1500, &[(100000, 2100)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g207", "2021-01-01", "equipo", Origen::Espana, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g208", "2024-06-30", "equipo", Origen::Espana, 30100, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g209", "2025-07-10", "vivienda", Origen::Espana, 20000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g210", "2025-07-11", "salud", Origen::Sin, 160000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g211", "2025-09-10", "equipo", Origen::Espana, 500000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g212", "2025-12-31", "equipo", Origen::Espana, 80000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g213", "2025-12-15", "material", Origen::Espana, 200000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g214", "2026-03-01", "dietas", Origen::Espana, 10000, 1000, None, None, None, false, "es_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g215", "2026-06-01", "equipo", Origen::Fuera, 300507, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g216", "2026-06-02", "mobiliario", Origen::Ue, 300506, 2100, None, None, None, false, "es", "", false, false) });
    a
}

const C_SIN_GDJ_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(2, 6482), (3, -6482), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(2, 12985), (3, -12985), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(2, 21512), (3, -21512), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(2, 25967), (3, -25967), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(2, 1930), (3, -1930), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 2, &[(2, 3881), (3, -3881), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 3, &[(1, 112370), (2, 169332), (3, -56962), (6, 16856), (7, -16856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 4, &[(1, 152370), (2, 404130), (3, -251760), (6, 22856), (7, -22856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2026, 1, &[(1, 15000), (2, 44448), (3, -29448), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 215000), (2, 92806), (3, 122194), (4, 24439), (7, 24439), (12, 24439), (13, 10000), (14, 14439), (15, 10000), (17, 4439), (19, 4439)]),
    (2026, 3, &[(1, 315000), (2, 160054), (3, 154946), (4, 30989), (5, 24439), (6, 15000), (7, -8450), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 315000), (2, 227305), (3, 87695), (4, 17539), (5, 24439), (6, 15000), (7, -21900), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 65789), (3, -65789), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 132309), (3, -132309), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 199557), (3, -199557), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 266809), (3, -266809), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const C_SIN_GDJ_303: Esperado = &[
    (2020, 1, &[(87, 9999), (110, 9999)]),
    (2020, 2, &[(87, 9999), (110, 9999)]),
    (2020, 3, &[(87, 9999), (110, 9999)]),
    (2020, 4, &[(69, -9999), (71, -9999), (78, 9999), (110, 9999)]),
    (2021, 1, &[(28, 100000), (29, 21000), (45, 21000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000), (87, 9999), (110, 9999)]),
    (2021, 2, &[(87, 30999), (110, 30999)]),
    (2021, 3, &[(87, 30999), (110, 30999)]),
    (2021, 4, &[(69, -30999), (71, -30999), (78, 30999), (110, 30999)]),
    (2024, 2, &[(28, 30100), (29, 6321), (45, 6321), (46, -6321), (64, -6321), (66, -6321), (69, -6321), (71, -6321)]),
    (2024, 3, &[(87, 6321), (110, 6321)]),
    (2024, 4, &[(69, -6321), (71, -6321), (78, 6321), (110, 6321)]),
    (2025, 3, &[(4, 12345), (6, 1235), (7, 100025), (9, 21005), (27, 22240), (28, 20000), (29, 1260), (30, 500000), (31, 105000), (45, 106260), (46, -84020), (64, -84020), (66, -84020), (69, -84020), (71, -84020)]),
    (2025, 4, &[(7, 40000), (9, 8400), (27, 8400), (28, 280000), (29, 58800), (45, 58800), (46, -50400), (64, -50400), (66, -50400), (69, -134420), (71, -134420), (78, 84020), (110, 84020)]),
    (2026, 2, &[(7, 200000), (9, 42000), (10, 300506), (11, 63106), (12, 300507), (13, 63106), (27, 168212), (30, 300507), (31, 63106), (36, 300506), (37, 63106), (45, 126212), (46, 42000), (64, 42000), (66, 42000), (69, 42000), (71, 42000)]),
    (2026, 3, &[(7, 100000), (9, 21000), (27, 21000), (46, 21000), (64, 21000), (66, 21000), (69, 21000), (71, 21000)]),
];
const C_SIN_GDJ_390: Esperado390 = &[
    (2020, &[(85, 9999), (86, -9999), (98, 9999)], &[], false),
    (2021, &[(48, 100000), (49, 21000), (64, 21000), (65, -21000), (84, -21000), (85, 9999), (86, -30999), (98, 30999), (605, 100000), (606, 21000)], &[], false),
    (2024, &[(48, 30100), (49, 6321), (64, 6321), (65, -6321), (84, -6321), (86, -6321), (98, 6321), (605, 30100), (606, 6321)], &[], false),
    (2025, &[(3, 12345), (4, 1235), (5, 140025), (6, 29405), (33, 152370), (34, 30640), (47, 30640), (48, 300000), (49, 60060), (50, 500000), (51, 105000), (64, 165060), (65, -134420), (84, -134420), (86, -134420), (98, 134420), (99, 152370), (108, 152370), (605, 300000), (606, 60060), (613, 500000), (614, 105000)], &[], false),
    (2026, &[(5, 300000), (6, 63000), (25, 300506), (26, 63106), (27, 300507), (28, 63106), (33, 901013), (34, 189212), (47, 189212), (50, 300507), (51, 63106), (56, 300506), (57, 63106), (64, 126212), (65, 63000), (84, 63000), (86, 63000), (95, 63000), (99, 300000), (108, 300000), (613, 300507), (614, 63106), (629, 300506), (630, 63106)], &[], false),
];
const C_SIN_GDJ_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 6411, 0, -6411),
    (2021, 2, 0, 0, 12893, 0, -12893),
    (2021, 3, 0, 0, 19447, 0, -19447),
    (2021, 4, 0, 0, 26000, 0, -26000),
    (2022, 1, 0, 0, 6411, 0, -6411),
    (2022, 2, 0, 0, 12893, 0, -12893),
    (2022, 3, 0, 0, 19447, 0, -19447),
    (2022, 4, 0, 0, 26000, 0, -26000),
    (2023, 1, 0, 0, 6411, 0, -6411),
    (2023, 2, 0, 0, 12893, 0, -12893),
    (2023, 3, 0, 0, 19447, 0, -19447),
    (2023, 4, 0, 0, 26000, 0, -26000),
    (2024, 1, 0, 0, 6482, 0, -6482),
    (2024, 2, 0, 0, 12985, 0, -12985),
    (2024, 3, 0, 0, 21512, 0, -21512),
    (2024, 4, 0, 0, 25967, 0, -25967),
    (2025, 1, 0, 0, 1930, 0, -1930),
    (2025, 2, 0, 0, 3881, 0, -3881),
    (2025, 3, 112370, 16856, 169332, 0, -56962),
    (2025, 4, 152370, 22856, 404130, 0, -251760),
    (2026, 1, 15000, 0, 44448, 0, -29448),
    (2026, 2, 215000, 0, 92806, 0, 122194),
    (2026, 3, 315000, 15000, 160054, 0, 154946),
    (2026, 4, 315000, 15000, 227305, 0, 87695),
    (2027, 1, 0, 0, 65789, 0, -65789),
    (2027, 2, 0, 0, 132309, 0, -132309),
    (2027, 3, 0, 0, 199557, 0, -199557),
    (2027, 4, 0, 0, 266809, 0, -266809),
];
const C_SIN_GDJ_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 26000, 0, -26000),
    (2022, 0, 26000, 0, -26000),
    (2023, 0, 26000, 0, -26000),
    (2024, 0, 25967, 0, -25967),
    (2025, 152370, 404130, 0, -251760),
    (2026, 315000, 227305, 0, 87695),
    (2027, 0, 266809, 0, -266809),
];
const C_SIN_GDJ_GASTOS: EsperadoGastos = &[
    ("g207", 21000, 21000, 100000, 121000, false),
    ("g208", 6321, 6321, 30100, 36421, false),
    ("g209", 4200, 1260, 6000, 24200, false),
    ("g210", 0, 0, 160000, 160000, false),
    ("g211", 105000, 105000, 500000, 605000, false),
    ("g212", 16800, 16800, 80000, 96800, false),
    ("g213", 42000, 42000, 200000, 242000, false),
    ("g214", 1000, 0, 5334, 11000, false),
    ("g215", 63106, 63106, 300507, 300507, false),
    ("g216", 63106, 63106, 300506, 300506, false),
];
const C_SIN_GDJ_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3175, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3175, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3175, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3175, en_actividad: true, devuelve: true },
];
const C_SIN_GDJ_CUENTA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(2, 6482), (3, -6482), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(2, 12985), (3, -12985), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(2, 21512), (3, -21512), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(2, 25967), (3, -25967), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(2, 1930), (3, -1930), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 2, &[(2, 3881), (3, -3881), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 3, &[(1, 112370), (2, 169332), (3, -56962), (6, 16856), (7, -16856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 4, &[(1, 152370), (2, 404130), (3, -251760), (6, 22856), (7, -22856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2026, 1, &[(1, 15000), (2, 44448), (3, -29448), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 215000), (2, 92806), (3, 122194), (4, 24439), (7, 24439), (12, 24439), (13, 10000), (14, 14439), (15, 10000), (17, 4439), (19, 4439)]),
    (2026, 3, &[(1, 315000), (2, 160054), (3, 154946), (4, 30989), (5, 24439), (6, 15000), (7, -8450), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 315000), (2, 227305), (3, 87695), (4, 17539), (5, 24439), (6, 15000), (7, -21900), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 65789), (3, -65789), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 132309), (3, -132309), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 199557), (3, -199557), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 266809), (3, -266809), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const C_SIN_GDJ_CUENTA_303: Esperado = &[
    (2020, 1, &[(87, 9999), (110, 9999)]),
    (2020, 2, &[(87, 9999), (110, 9999)]),
    (2020, 3, &[(87, 9999), (110, 9999)]),
    (2020, 4, &[(69, -9999), (71, -9999), (78, 9999), (110, 9999)]),
    (2021, 1, &[(28, 100000), (29, 21000), (45, 21000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000), (87, 9999), (110, 9999)]),
    (2021, 2, &[(87, 30999), (110, 30999)]),
    (2021, 3, &[(87, 30999), (110, 30999)]),
    (2021, 4, &[(69, -30999), (71, -30999), (78, 30999), (110, 30999)]),
    (2024, 2, &[(28, 30100), (29, 6321), (45, 6321), (46, -6321), (64, -6321), (66, -6321), (69, -6321), (71, -6321)]),
    (2024, 3, &[(87, 6321), (110, 6321)]),
    (2024, 4, &[(69, -6321), (71, -6321), (78, 6321), (110, 6321)]),
    (2025, 3, &[(4, 12345), (6, 1235), (7, 100025), (9, 21005), (27, 22240), (28, 20000), (29, 1260), (30, 500000), (31, 105000), (45, 106260), (46, -84020), (64, -84020), (66, -84020), (69, -84020), (71, -84020)]),
    (2025, 4, &[(7, 40000), (9, 8400), (27, 8400), (28, 280000), (29, 58800), (45, 58800), (46, -50400), (64, -50400), (66, -50400), (69, -134420), (71, -134420), (78, 84020), (110, 84020)]),
    (2026, 2, &[(7, 200000), (9, 42000), (10, 300506), (11, 63106), (12, 300507), (13, 63106), (27, 168212), (30, 300507), (31, 63106), (36, 300506), (37, 63106), (45, 126212), (46, 42000), (64, 42000), (66, 42000), (69, 42000), (71, 42000)]),
    (2026, 3, &[(7, 100000), (9, 21000), (27, 21000), (46, 21000), (64, 21000), (66, 21000), (69, 21000), (71, 21000)]),
];
const C_SIN_GDJ_RN_ANTERIOR: RnAnterior = &[
    (2020, Some(0)),
    (2021, Some(0)),
    (2022, Some(0)),
    (2023, Some(0)),
    (2024, Some(0)),
    (2025, Some(1100050)),
    (2026, Some(0)),
    (2027, Some(87695)),
];
const C_SIN_GDJ_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 0, 0, 0),
    (2024, 0, 0, 0),
    (2025, 0, 1, 0),
    (2026, 0, 0, 2),
    (2027, 0, 0, 0),
];
const C_SIN_GDJ_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 0, 0, 0, 0),
    ("", 2024, 0, 0, 0, 0),
    ("", 2025, 0, 0, 0, 0),
    ("", 2026, 0, 87695, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 0, 0, 0, 0),
    ("andalucia", 2024, 0, 0, 0, 0),
    ("andalucia", 2025, 0, 0, 0, 0),
    ("andalucia", 2026, 0, 87695, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 0, 0, 0, 0),
    ("castilla-leon", 2024, 0, 0, 0, 0),
    ("castilla-leon", 2025, 0, 0, 0, 0),
    ("castilla-leon", 2026, 0, 87695, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn c_sin_gdj_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: C_SIN_GDJ_130, m303: C_SIN_GDJ_303, m390: C_SIN_GDJ_390, acumulado: C_SIN_GDJ_ACUMULADO_130, renta: C_SIN_GDJ_RENTA, gastos: C_SIN_GDJ_GASTOS, estado: C_SIN_GDJ_ESTADO, cuenta130: C_SIN_GDJ_CUENTA_130, cuenta303: C_SIN_GDJ_CUENTA_303, rn_anterior: C_SIN_GDJ_RN_ANTERIOR, terceros: C_SIN_GDJ_347_349, irpf: C_SIN_GDJ_IRPF };
    let mut a = c_sin_gdj();
    comprueba(&mut a, &esperado);
}

fn c_sin_gdj_mezcla() -> Autonomo {
    let mut a = Autonomo::new();
    a.vive_en("").actividad(Some(fecha("2025-06-01")), None);
    {
        let o = a.opciones_mut();
        o.gdj = false;
        o.gdj_en_130 = true;
        o.rn_anterior.insert(2025, Eur::de_centimos(1100050));
        o.rn_anterior.insert(2026, Eur::de_centimos(0));
        o.m2_vivienda = 50.0;
        o.m2_despacho = 100.0;
        o.personas_salud = 3;
        o.compensar_inicial = Eur::de_centimos(9999);
        o.exento_130 = Exento130::No;
    }
    a.agrega_factura(Factura { numero: "2025-201".into(), cliente: cliente("Cliente 0", "b0", "ES"), ..fct("f201", "2025-07-01", Operacion::Nacional, 1500, &[(100000, 2100), (25, 2100)]) });
    a.agrega_factura(Factura { numero: "2025-202".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f202", "2025-08-01", Operacion::Nacional, 1500, &[(12345, 1000)]) });
    a.agrega_factura(Factura { numero: "2026-203".into(), cliente: cliente("Cliente 0", "b0", "ES"), fecha_operacion: Some(fecha("2025-12-31")), ..fct("f203", "2026-01-05", Operacion::Ue, 1500, &[(40000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-204".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f204", "2026-02-01", Operacion::Nacional, 1500, &[(15000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-205".into(), cliente: cliente("", "", "ES"), ..fct("f205", "2026-05-01", Operacion::Fuera, 0, &[(200000, 2100)]) });
    a.agrega_factura(Factura { numero: "2026-206".into(), cliente: cliente("Cliente 1", "b1", "ES"), ..fct("f206", "2026-08-01", Operacion::Nacional, 1500, &[(100000, 2100)]) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g207", "2021-01-01", "equipo", Origen::Espana, 100000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g208", "2024-06-30", "equipo", Origen::Espana, 30100, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g209", "2025-07-10", "vivienda", Origen::Ue, 20000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g210", "2025-07-11", "salud", Origen::Espana, 160000, 0, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g211", "2025-09-10", "equipo", Origen::Fuera, 500000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g212", "2025-12-31", "equipo", Origen::Espana, 80000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 0".into(), nif: "P0".into(), ..gst("g213", "2025-12-15", "material", Origen::Espana, 200000, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 1".into(), nif: "P1".into(), ..gst("g214", "2026-03-01", "dietas", Origen::Ue, 10000, 1000, None, None, None, false, "es_p", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor 2".into(), nif: "P2".into(), ..gst("g215", "2026-06-01", "equipo", Origen::Espana, 300507, 2100, None, None, None, false, "es", "", false, false) });
    a.agrega_gasto(Gasto { proveedor: "Proveedor".into(), ..gst("g216", "2026-06-02", "mobiliario", Origen::Fuera, 300506, 2100, None, None, None, false, "es", "", false, false) });
    a
}

const C_SIN_GDJ_MEZCLA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(2, 6482), (3, -6482), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(2, 12985), (3, -12985), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(2, 21512), (3, -21512), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(2, 25967), (3, -25967), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(2, 1930), (3, -1930), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 2, &[(2, 3881), (3, -3881), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 3, &[(1, 112370), (2, 169332), (3, -56962), (6, 16856), (7, -16856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 4, &[(1, 152370), (2, 404130), (3, -251760), (6, 22856), (7, -22856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2026, 1, &[(1, 15000), (2, 44448), (3, -29448), (6, 2250), (7, -2250), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 215000), (2, 92806), (3, 122194), (4, 24439), (6, 2250), (7, 22189), (12, 22189), (13, 10000), (14, 12189), (15, 10000), (17, 2189), (19, 2189)]),
    (2026, 3, &[(1, 315000), (2, 160054), (3, 154946), (4, 30989), (5, 22189), (6, 17250), (7, -8450), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 315000), (2, 227305), (3, 87695), (4, 17539), (5, 22189), (6, 17250), (7, -21900), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 65789), (3, -65789), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 132309), (3, -132309), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 199557), (3, -199557), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 266809), (3, -266809), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const C_SIN_GDJ_MEZCLA_303: Esperado = &[
    (2020, 1, &[(87, 9999), (110, 9999)]),
    (2020, 2, &[(87, 9999), (110, 9999)]),
    (2020, 3, &[(87, 9999), (110, 9999)]),
    (2020, 4, &[(69, -9999), (71, -9999), (78, 9999), (110, 9999)]),
    (2021, 1, &[(28, 100000), (29, 21000), (45, 21000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000), (87, 9999), (110, 9999)]),
    (2021, 2, &[(87, 30999), (110, 30999)]),
    (2021, 3, &[(87, 30999), (110, 30999)]),
    (2021, 4, &[(69, -30999), (71, -30999), (78, 30999), (110, 30999)]),
    (2024, 2, &[(28, 30100), (29, 6321), (45, 6321), (46, -6321), (64, -6321), (66, -6321), (69, -6321), (71, -6321)]),
    (2024, 3, &[(87, 6321), (110, 6321)]),
    (2024, 4, &[(69, -6321), (71, -6321), (78, 6321), (110, 6321)]),
    (2025, 3, &[(4, 12345), (6, 1235), (7, 100025), (9, 21005), (10, 20000), (11, 4200), (12, 500000), (13, 105000), (27, 131440), (30, 500000), (31, 105000), (36, 20000), (37, 1260), (45, 106260), (46, 25180), (64, 25180), (66, 25180), (69, 25180), (71, 25180)]),
    (2025, 4, &[(28, 280000), (29, 58800), (45, 58800), (46, -58800), (59, 40000), (64, -58800), (66, -58800), (69, -58800), (71, -58800)]),
    (2026, 1, &[(7, 15000), (9, 3150), (10, 10000), (11, 1000), (27, 4150), (46, 4150), (64, 4150), (66, 4150), (69, 4150), (71, 4150)]),
    (2026, 2, &[(12, 300506), (13, 63106), (27, 63106), (28, 300506), (29, 63106), (30, 300507), (31, 63106), (45, 126212), (46, -63106), (64, -63106), (66, -63106), (69, -63106), (71, -63106), (120, 200000)]),
    (2026, 3, &[(7, 100000), (9, 21000), (27, 21000), (46, 21000), (64, 21000), (66, 21000), (78, 21000), (87, 42106), (110, 63106)]),
    (2026, 4, &[(69, -42106), (71, -42106), (78, 42106), (110, 42106)]),
];
const C_SIN_GDJ_MEZCLA_390: Esperado390 = &[
    (2020, &[(85, 9999), (86, -9999), (98, 9999)], &[], false),
    (2021, &[(48, 100000), (49, 21000), (64, 21000), (65, -21000), (84, -21000), (85, 9999), (86, -30999), (98, 30999), (605, 100000), (606, 21000)], &[], false),
    (2024, &[(48, 30100), (49, 6321), (64, 6321), (65, -6321), (84, -6321), (86, -6321), (98, 6321), (605, 30100), (606, 6321)], &[], false),
    (2025, &[(3, 12345), (4, 1235), (5, 100025), (6, 21005), (27, 500000), (28, 105000), (33, 632370), (34, 131440), (47, 131440), (48, 280000), (49, 58800), (50, 500000), (51, 105000), (64, 165060), (65, -33620), (84, -33620), (86, -33620), (95, 25180), (98, 58800), (99, 112370), (103, 40000), (108, 152370), (551, 20000), (552, 4200), (597, 20000), (598, 1260), (605, 280000), (606, 58800), (613, 500000), (614, 105000), (637, 20000), (638, 1260)], &[], false),
    (2026, &[(5, 115000), (6, 24150), (27, 300506), (28, 63106), (33, 425506), (34, 88256), (47, 88256), (48, 300506), (49, 63106), (50, 300507), (51, 63106), (64, 126212), (65, -37956), (84, -37956), (86, -37956), (95, 4150), (98, 42106), (99, 115000), (108, 315000), (110, 200000), (547, 10000), (548, 1000), (605, 300506), (606, 63106), (613, 300507), (614, 63106)], &[], false),
];
const C_SIN_GDJ_MEZCLA_ACUMULADO_130: Acumulado130 = &[
    (2020, 1, 0, 0, 0, 0, 0),
    (2020, 2, 0, 0, 0, 0, 0),
    (2020, 3, 0, 0, 0, 0, 0),
    (2020, 4, 0, 0, 0, 0, 0),
    (2021, 1, 0, 0, 6411, 0, -6411),
    (2021, 2, 0, 0, 12893, 0, -12893),
    (2021, 3, 0, 0, 19447, 0, -19447),
    (2021, 4, 0, 0, 26000, 0, -26000),
    (2022, 1, 0, 0, 6411, 0, -6411),
    (2022, 2, 0, 0, 12893, 0, -12893),
    (2022, 3, 0, 0, 19447, 0, -19447),
    (2022, 4, 0, 0, 26000, 0, -26000),
    (2023, 1, 0, 0, 6411, 0, -6411),
    (2023, 2, 0, 0, 12893, 0, -12893),
    (2023, 3, 0, 0, 19447, 0, -19447),
    (2023, 4, 0, 0, 26000, 0, -26000),
    (2024, 1, 0, 0, 6482, 0, -6482),
    (2024, 2, 0, 0, 12985, 0, -12985),
    (2024, 3, 0, 0, 21512, 0, -21512),
    (2024, 4, 0, 0, 25967, 0, -25967),
    (2025, 1, 0, 0, 1930, 0, -1930),
    (2025, 2, 0, 0, 3881, 0, -3881),
    (2025, 3, 112370, 16856, 169332, 0, -56962),
    (2025, 4, 152370, 22856, 404130, 0, -251760),
    (2026, 1, 15000, 2250, 44448, 0, -29448),
    (2026, 2, 215000, 2250, 92806, 0, 122194),
    (2026, 3, 315000, 17250, 160054, 0, 154946),
    (2026, 4, 315000, 17250, 227305, 0, 87695),
    (2027, 1, 0, 0, 65789, 0, -65789),
    (2027, 2, 0, 0, 132309, 0, -132309),
    (2027, 3, 0, 0, 199557, 0, -199557),
    (2027, 4, 0, 0, 266809, 0, -266809),
];
const C_SIN_GDJ_MEZCLA_RENTA: EsperadoRenta = &[
    (2020, 0, 0, 0, 0),
    (2021, 0, 26000, 0, -26000),
    (2022, 0, 26000, 0, -26000),
    (2023, 0, 26000, 0, -26000),
    (2024, 0, 25967, 0, -25967),
    (2025, 152370, 404130, 0, -251760),
    (2026, 315000, 227305, 0, 87695),
    (2027, 0, 266809, 0, -266809),
];
const C_SIN_GDJ_MEZCLA_GASTOS: EsperadoGastos = &[
    ("g207", 21000, 21000, 100000, 121000, false),
    ("g208", 6321, 6321, 30100, 36421, false),
    ("g209", 4200, 1260, 6000, 20000, false),
    ("g210", 0, 0, 160000, 160000, false),
    ("g211", 105000, 105000, 500000, 500000, false),
    ("g212", 16800, 16800, 80000, 96800, false),
    ("g213", 42000, 42000, 200000, 242000, false),
    ("g214", 1000, 0, 5334, 10000, false),
    ("g215", 63106, 63106, 300507, 363613, false),
    ("g216", 63106, 63106, 300506, 300506, false),
];
const C_SIN_GDJ_MEZCLA_ESTADO: &[Estado] = &[
    Estado { anio: 2020, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2020, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2021, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2021, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2022, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2022, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2023, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2023, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2024, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 2, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 3, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2024, q: 4, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: true },
    Estado { anio: 2025, q: 1, obligado: false, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: false, devuelve: false },
    Estado { anio: 2025, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 0, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 3, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2025, q: 4, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2026, q: 1, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 2, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 3, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: false },
    Estado { anio: 2026, q: 4, obligado: true, se_libra: false, exento: true, sugerido: -1, pct: 10000, en_actividad: true, devuelve: true },
    Estado { anio: 2027, q: 1, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3651, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 2, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3651, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 3, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3651, en_actividad: true, devuelve: false },
    Estado { anio: 2027, q: 4, obligado: true, se_libra: false, exento: false, sugerido: -1, pct: 3651, en_actividad: true, devuelve: true },
];
const C_SIN_GDJ_MEZCLA_CUENTA_130: Esperado = &[
    (2020, 1, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 2, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 3, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2020, 4, &[(13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2021, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2022, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 1, &[(2, 6411), (3, -6411), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 2, &[(2, 12893), (3, -12893), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 3, &[(2, 19447), (3, -19447), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2023, 4, &[(2, 26000), (3, -26000), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 1, &[(2, 6482), (3, -6482), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 2, &[(2, 12985), (3, -12985), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 3, &[(2, 21512), (3, -21512), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2024, 4, &[(2, 25967), (3, -25967), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2025, 1, &[(2, 1930), (3, -1930), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 2, &[(2, 3881), (3, -3881), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 3, &[(1, 112370), (2, 169332), (3, -56962), (6, 16856), (7, -16856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2025, 4, &[(1, 152370), (2, 404130), (3, -251760), (6, 22856), (7, -22856), (13, 2500), (14, -2500), (17, -2500), (19, -2500)]),
    (2026, 1, &[(1, 15000), (2, 44448), (3, -29448), (6, 2250), (7, -2250), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 2, &[(1, 215000), (2, 92806), (3, 122194), (4, 24439), (6, 2250), (7, 22189), (12, 22189), (13, 10000), (14, 12189), (15, 10000), (17, 2189), (19, 2189)]),
    (2026, 3, &[(1, 315000), (2, 160054), (3, 154946), (4, 30989), (5, 22189), (6, 17250), (7, -8450), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2026, 4, &[(1, 315000), (2, 227305), (3, 87695), (4, 17539), (5, 22189), (6, 17250), (7, -21900), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 1, &[(2, 65789), (3, -65789), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 2, &[(2, 132309), (3, -132309), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 3, &[(2, 199557), (3, -199557), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
    (2027, 4, &[(2, 266809), (3, -266809), (13, 10000), (14, -10000), (17, -10000), (19, -10000)]),
];
const C_SIN_GDJ_MEZCLA_CUENTA_303: Esperado = &[
    (2020, 1, &[(87, 9999), (110, 9999)]),
    (2020, 2, &[(87, 9999), (110, 9999)]),
    (2020, 3, &[(87, 9999), (110, 9999)]),
    (2020, 4, &[(69, -9999), (71, -9999), (78, 9999), (110, 9999)]),
    (2021, 1, &[(28, 100000), (29, 21000), (45, 21000), (46, -21000), (64, -21000), (66, -21000), (69, -21000), (71, -21000), (87, 9999), (110, 9999)]),
    (2021, 2, &[(87, 30999), (110, 30999)]),
    (2021, 3, &[(87, 30999), (110, 30999)]),
    (2021, 4, &[(69, -30999), (71, -30999), (78, 30999), (110, 30999)]),
    (2024, 2, &[(28, 30100), (29, 6321), (45, 6321), (46, -6321), (64, -6321), (66, -6321), (69, -6321), (71, -6321)]),
    (2024, 3, &[(87, 6321), (110, 6321)]),
    (2024, 4, &[(69, -6321), (71, -6321), (78, 6321), (110, 6321)]),
    (2025, 3, &[(4, 12345), (6, 1235), (7, 100025), (9, 21005), (10, 20000), (11, 4200), (12, 500000), (13, 105000), (27, 131440), (30, 500000), (31, 105000), (36, 20000), (37, 1260), (45, 106260), (46, 25180), (64, 25180), (66, 25180), (69, 25180), (71, 25180)]),
    (2025, 4, &[(28, 280000), (29, 58800), (45, 58800), (46, -58800), (59, 40000), (64, -58800), (66, -58800), (69, -58800), (71, -58800)]),
    (2026, 1, &[(7, 15000), (9, 3150), (10, 10000), (11, 1000), (27, 4150), (46, 4150), (64, 4150), (66, 4150), (69, 4150), (71, 4150)]),
    (2026, 2, &[(12, 300506), (13, 63106), (27, 63106), (28, 300506), (29, 63106), (30, 300507), (31, 63106), (45, 126212), (46, -63106), (64, -63106), (66, -63106), (69, -63106), (71, -63106), (120, 200000)]),
    (2026, 3, &[(7, 100000), (9, 21000), (27, 21000), (46, 21000), (64, 21000), (66, 21000), (78, 21000), (87, 42106), (110, 63106)]),
    (2026, 4, &[(69, -42106), (71, -42106), (78, 42106), (110, 42106)]),
];
const C_SIN_GDJ_MEZCLA_RN_ANTERIOR: RnAnterior = &[
    (2020, Some(0)),
    (2021, Some(0)),
    (2022, Some(0)),
    (2023, Some(0)),
    (2024, Some(0)),
    (2025, Some(1100050)),
    (2026, Some(0)),
    (2027, Some(87695)),
];
const C_SIN_GDJ_MEZCLA_347_349: Terceros = &[
    (2020, 0, 0, 0),
    (2021, 0, 0, 0),
    (2022, 0, 0, 0),
    (2023, 0, 0, 0),
    (2024, 0, 0, 0),
    (2025, 0, 1, 12),
    (2026, 0, 1, 1),
    (2027, 0, 0, 0),
];
const C_SIN_GDJ_MEZCLA_IRPF: EsperadoIrpf = &[
    ("", 2020, 0, 0, 0, 0),
    ("", 2021, 0, 0, 0, 0),
    ("", 2022, 0, 0, 0, 0),
    ("", 2023, 0, 0, 0, 0),
    ("", 2024, 0, 0, 0, 0),
    ("", 2025, 0, 0, 0, 0),
    ("", 2026, 0, 87695, 0, 0),
    ("", 2027, 0, 0, 0, 0),
    ("andalucia", 2020, 0, 0, 0, 0),
    ("andalucia", 2021, 0, 0, 0, 0),
    ("andalucia", 2022, 0, 0, 0, 0),
    ("andalucia", 2023, 0, 0, 0, 0),
    ("andalucia", 2024, 0, 0, 0, 0),
    ("andalucia", 2025, 0, 0, 0, 0),
    ("andalucia", 2026, 0, 87695, 0, 0),
    ("andalucia", 2027, 0, 0, 0, 0),
    ("castilla-leon", 2020, 0, 0, 0, 0),
    ("castilla-leon", 2021, 0, 0, 0, 0),
    ("castilla-leon", 2022, 0, 0, 0, 0),
    ("castilla-leon", 2023, 0, 0, 0, 0),
    ("castilla-leon", 2024, 0, 0, 0, 0),
    ("castilla-leon", 2025, 0, 0, 0, 0),
    ("castilla-leon", 2026, 0, 87695, 0, 0),
    ("castilla-leon", 2027, 0, 0, 0, 0),
];

#[test]
fn c_sin_gdj_mezcla_cuadra_con_gesshtor() {
    let esperado = Esperados { m130: C_SIN_GDJ_MEZCLA_130, m303: C_SIN_GDJ_MEZCLA_303, m390: C_SIN_GDJ_MEZCLA_390, acumulado: C_SIN_GDJ_MEZCLA_ACUMULADO_130, renta: C_SIN_GDJ_MEZCLA_RENTA, gastos: C_SIN_GDJ_MEZCLA_GASTOS, estado: C_SIN_GDJ_MEZCLA_ESTADO, cuenta130: C_SIN_GDJ_MEZCLA_CUENTA_130, cuenta303: C_SIN_GDJ_MEZCLA_CUENTA_303, rn_anterior: C_SIN_GDJ_MEZCLA_RN_ANTERIOR, terceros: C_SIN_GDJ_MEZCLA_347_349, irpf: C_SIN_GDJ_MEZCLA_IRPF };
    let mut a = c_sin_gdj_mezcla();
    comprueba(&mut a, &esperado);
}
