//! Compara el crate nuevo con los cálculos actuales de gesshtor, casilla a casilla, con tolerancia cero.
//!
//! `cargo run --offline -q` compara; `cargo run --offline -q -- --dorados ../../tests/dorados.rs` además regenera las pruebas
//! congeladas. Hace falta el `Cargo.lock` de la raíz al lado (`cp ../../../../Cargo.lock .`) y un `CARGO_TARGET_DIR` fuera del repo.
use autonomo_es as n;
use gesshtor_impuestos::dominio::{self, Datos};
use gesshtor_impuestos::hacienda::{self, irpf, modelo::Memo, modelo_130, modelo_303, modelo_390, Modelo, Trimestral};
use std::path::Path;
mod dorados;

fn cent(x: f64) -> i64 {
    (x.signum() * (x.abs() * 100.0 + 1e-7).round()) as i64
}

fn adaptar(d: &Datos) -> n::Autonomo {
    let mut a = n::Autonomo::new();
    a.actividad(n::Fecha::parse(&d.perfil.fecha_alta), n::Fecha::parse(&d.perfil.fecha_baja));
    a.censo(d.lecturas.censo.iter().filter_map(|c| Some(n::CambioCenso { fecha: n::Fecha::parse(&c.fecha)?, alta: c.alta })).collect());
    let o = a.opciones_mut();
    o.gdj = d.fiscal.gdj;
    o.gdj_en_130 = d.fiscal.gdj130;
    o.rn_anterior = d.fiscal.rn_anterior.iter().map(|(y, v)| (*y, n::Eur::de_f64(*v))).collect();
    o.m2_vivienda = d.fiscal.m2_vivienda.v();
    o.m2_despacho = d.fiscal.m2_despacho.v();
    let p = d.fiscal.personas_salud.v();
    o.personas_salud = if p == 0.0 || p.is_nan() { 1 } else { p.max(1.0) as u32 };
    o.compensar_inicial = n::Eur::de_f64(d.fiscal.compensar_inicial.v());
    o.exento_130 = match d.fiscal.exento130.as_str() {
        "si" => n::Exento130::Si,
        "no" => n::Exento130::No,
        _ => n::Exento130::Auto,
    };
    for f in dominio::factura::emitidas(d) {
        let (Some(fecha), Some(op)) = (n::Fecha::parse(&f.fecha), n::Operacion::de_clave(&f.operacion)) else { panic!("factura rara {}", f.id) };
        a.agrega_factura(n::Factura {
            id: f.id.clone(),
            numero: f.numero.clone(),
            fecha,
            fecha_operacion: n::Fecha::parse(&f.fecha_operacion),
            cliente: n::Cliente { nombre: f.cliente.nombre.clone(), nif: f.cliente.nif.clone(), pais: n::Pais::new(&f.cliente.pais) },
            operacion: op,
            lineas: f.lineas.iter().map(|l| n::Linea { concepto: l.concepto.clone(), base: n::Eur::de_centimos(cent(l.cantidad.v() * l.precio.v())), iva: n::Iva::de_pct(n::Pct::de_f64(l.iva.v())) }).collect(),
            retencion: n::Pct::de_f64(f.retencion.v()),
            rectifica: f.rectifica.as_ref().and_then(|r| Some(n::hechos::Rectifica { numero: r.numero.clone(), fecha: n::Fecha::parse(&r.fecha)? })),
        });
    }
    for g in d.gastos.iter().filter(|g| n::Fecha::parse(&g.fecha).is_some()) {
        let origen = match g.origen.as_str() {
            "ue" => n::Origen::Ue,
            "extra" => n::Origen::Fuera,
            "sin" => n::Origen::Sin,
            _ => n::Origen::Espana,
        };
        a.agrega_gasto(n::Gasto {
            id: g.id.clone(),
            proveedor: g.proveedor.clone(),
            nif: g.nif.clone(),
            concepto: g.concepto.clone(),
            categoria: n::Categoria::de_id(&g.categoria),
            origen,
            base: n::Eur::de_f64(g.base.v()),
            iva: n::Iva::de_pct(n::Pct::de_f64(g.iva_tipo.v())),
            cuota: g.cuota.0.map(n::Eur::de_f64),
            p_iva: g.p_iva.0.map(n::Pct::de_f64),
            p_irpf: g.p_irpf.0.map(n::Pct::de_f64),
            p_manual: g.p_manual,
            dieta: n::Dieta::de_clave(&g.dieta).unwrap_or_default(),
            amort: n::Tabla::de_clave(&g.amort_tipo),
            fecha: n::Fecha::parse(&g.fecha).unwrap_or_else(|| panic!("gasto sin fecha {}", g.id)),
            iva_no_deducible: g.iva_no_ded,
            recibo: g.es_recibo(),
        });
    }
    // Los recibos de 0 € no son gastos, pero cuentan para saber si una cuota a mano se repite.
    for r in d.tgss.recibos.iter().filter(|r| r.importe.abs() <= 0.005) {
        if let Some(f) = n::Fecha::parse(r.fecha_cargo()).or_else(|| n::Fecha::parse(&format!("{}-01", r.fecha_cargo()))) {
            a.agrega_gasto(n::Gasto { recibo: true, ..n::Gasto::nuevo("ss:cero", f, n::Categoria::CuotaAutonomo, n::Eur::CERO) });
        }
    }
    for anio in 2020..=2027 {
        for q in 0..=4 {
            for (m, nm) in [(Modelo::M130, n::Modelo::M130), (Modelo::M303, n::Modelo::M303)] {
                if q == 0 || !hacienda::consta(d, anio, q, m) {
                    continue;
                }
                let leido = m.leido(d, anio, q);
                let casillas = leido.map(|l| l.casillas.iter().map(|(k, v)| (*k, n::Eur::de_centimos(cent(*v)))).collect::<n::Casillas>());
                let negativo = leido.and_then(|l| l.tipo).map(|t| if t.devuelve() { n::Negativo::Devolver } else { n::Negativo::Compensar });
                a.presentado(nm, anio, n::Trimestre::de_numero(q), n::Presentado { casillas, negativo });
            }
        }
        if let Some(act) = d.lecturas.rentas.get(&anio).and_then(|r| r.actividad.as_ref()) {
            a.renta_presentada(anio, n::Eur::de_centimos(cent(act.neto)));
        }
    }
    a
}

/// Los mismos datos con clientes y proveedores identificados y repartidos entre nacionales, de la UE y de fuera, con alguna
/// retención y con algunos sin identificar: así el 347, el 349 y las casillas de operaciones exteriores no quedan vacíos.
fn mezcla(d: &Datos) -> Datos {
    let mut d = d.clone();
    for (i, f) in d.facturas.iter_mut().enumerate() {
        if i % 5 != 4 {
            f.cliente.nif = format!("b{}", i % 2);
            f.cliente.nombre = format!("Cliente {}", i % 2);
        } else {
            f.cliente.nif.clear();
            f.cliente.nombre.clear();
        }
        f.operacion = ["nacional", "nacional", "ue", "nacional", "extra", "nacional"][i % 6].into();
        if i % 7 == 3 {
            f.retencion = dominio::Num::de(15.0);
        }
    }
    for (i, g) in d.gastos.iter_mut().enumerate() {
        if i % 5 != 4 {
            g.nif = format!("P{}", i % 3);
            g.proveedor = format!("Proveedor {}", i % 3);
        }
        if g.categoria != "ss" {
            g.origen = ["es", "es", "ue", "es", "extra"][i % 5].into();
        }
    }
    d
}

/// El umbral del 347 (3.005,06 €): muchas divisiones de esa cifra en dos facturas de un mismo cliente, y un poco más y un poco menos.
/// Gesshtor suma en `f64`; el crate, en céntimos.
fn umbral(c: &mut Cuenta, plantilla: &Datos) {
    let t = dominio::factura::emitidas(plantilla).next().expect("una factura de plantilla").clone();
    let mut estado = 12345u64;
    let mut azar = |n: u64| {
        estado = estado.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (estado >> 33) % n
    };
    let mut exactos_en_el_umbral = 0;
    for caso in 0..6000 {
        let total = 300_506 + [-2, -1, 0, 1, 2][caso % 5];
        let parte = 1 + azar(total as u64 - 1) as i64;
        let (ret, iva) = ([0.0, 0.0, 15.0][caso % 3], [0.0, 21.0][(caso / 3) % 2]);
        // Con IVA el total no es un céntimo exacto de base: se parte la base y se deja el IVA como salga.
        let mut d = Datos::default();
        for (i, cent_base) in [parte, total - parte].into_iter().enumerate() {
            let mut f = t.clone();
            f.id = format!("u{caso}-{i}");
            f.numero = f.id.clone();
            f.fecha = "2026-03-01".into();
            f.fecha_operacion = String::new();
            f.operacion = "nacional".into();
            f.cliente.nif = "B1".into();
            f.retencion = dominio::Num::de(ret);
            f.rectifica = None;
            f.lineas.truncate(1);
            f.lineas[0].cantidad = dominio::Num::de(1.0);
            f.lineas[0].precio = dominio::Num::de(cent_base as f64 / 100.0);
            f.lineas[0].iva = dominio::Num::de(iva);
            d.facturas.push(f);
        }
        let (nc, _) = gesshtor::informe::autonomo::terceros_347(&d, 2026);
        let mut a = n::Autonomo::new();
        for f in dominio::factura::emitidas(&d) {
            a.agrega_factura(n::Factura {
                id: f.id.clone(),
                numero: f.numero.clone(),
                fecha: n::Fecha::parse(&f.fecha).unwrap(),
                fecha_operacion: None,
                cliente: n::Cliente { nombre: String::new(), nif: f.cliente.nif.clone(), pais: None },
                operacion: n::Operacion::Nacional,
                lineas: f.lineas.iter().map(|l| n::Linea { concepto: String::new(), base: n::Eur::de_centimos(cent(l.cantidad.v() * l.precio.v())), iva: n::Iva::de_pct(n::Pct::de_f64(l.iva.v())) }).collect(),
                retencion: n::Pct::de_f64(f.retencion.v()),
                rectifica: None,
            });
        }
        let nuevo = a.modelo_347(2026).clientes.len() as i64;
        // Justo en 3.005,06 € no se «pasa» de 3.005,06 €; gesshtor lo cuenta a veces por una suma en `f64` (1042,13 + 1962,93 =
        // 3005,0600000000004). Es la única diferencia admitida, y solo en ese sentido.
        if iva == 0.0 && ret == 0.0 && total == 300_506 && nc as i64 == 1 && nuevo == 0 {
            exactos_en_el_umbral += 1;
            continue;
        }
        c.igual(&format!("umbral 347 caso {caso} (partes {parte} + {}, retención {ret}, IVA {iva})", total - parte), nc as i64, nuevo);
    }
    println!("umbral 347: {exactos_en_el_umbral} casos justo en 3.005,06 € que gesshtor cuenta por la suma en f64 y el crate no (diferencia admitida)");
}

struct Cuenta {
    casos: usize,
    fallos: Vec<String>,
}

impl Cuenta {
    fn igual(&mut self, que: &str, viejo: i64, nuevo: i64) {
        self.casos += 1;
        if viejo != nuevo {
            self.fallos.push(format!("{que}: gesshtor {viejo} ≠ nuevo {nuevo}"));
        }
    }
    fn casillas(&mut self, que: &str, v: &dominio::Casillas, nv: &n::Casillas) {
        let viejas: Vec<(u32, i64)> = v.iter().map(|(k, x)| (*k, cent(*x))).collect();
        let nuevas: Vec<(u32, i64)> = nv.iter().map(|(k, x)| (k, x.centimos())).collect();
        self.casos += viejas.len().max(nuevas.len());
        if viejas != nuevas {
            let dif: Vec<String> = viejas.iter().filter(|x| !nuevas.contains(x)).map(|x| format!("viejo {x:?}")).chain(nuevas.iter().filter(|x| !viejas.contains(x)).map(|x| format!("nuevo {x:?}"))).collect();
            self.fallos.push(format!("{que}: {}", dif.join(", ")));
        }
    }
}

fn main() {
    let raiz = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../pruebas"));
    let mut total = 0;
    let mut dorado = String::from(dorados::CABECERA);
    let mut todos = Vec::new();
    let mut conjuntos: Vec<(String, Datos)> = Vec::new();
    for base in ["a-de-todo", "b-hacienda", "c-sin-gdj"] {
        let mut d = dominio::almacen::cargar(&raiz.join(base)).expect("cargar");
        // Lo leído de la AEAT, como en las pruebas de gesshtor (sin tocar la carpeta: nada de `leer_todo`).
        if let Ok(t) = std::fs::read_to_string(raiz.join(base).join("lecturas.json")) {
            d.lecturas = serde_json::from_str(&t).expect("lecturas.json");
        }
        let m = mezcla(&d);
        conjuntos.push((base.to_string(), d));
        conjuntos.push((format!("{base}-mezcla"), m));
    }
    for (caso, d) in &conjuntos {
        let (caso, d) = (caso.as_str(), d);
        let mut a = adaptar(d);
        let mut c = Cuenta { casos: 0, fallos: Vec::new() };
        for anio in 2020..=2027 {
            let qs = n::Trimestre::TODOS;
            for q in qs {
                let qn = q.numero();
                let t = format!("{caso} {anio} {q}");
                let (ini, fin) = dominio::fmt::periodo(anio, qn);
                // Acumulado del 130 (con los GDJ del trimestre) y de la Renta.
                let (av, an) = (modelo_130::acumulado(&d, anio, qn), a.acumulado_130(anio, q));
                for (k, x, y) in [("ingresos", av.ingresos, an.ingresos), ("retenciones", av.retenciones, an.retenciones), ("con_ret", av.ingresos_con_ret, an.ingresos_con_ret), ("gastos", av.gastos, an.gastos), ("gdj", av.gdj, an.gdj), ("rn", av.rn, an.rn)] {
                    c.igual(&format!("{t} acumulado.{k}"), cent(x), y.centimos());
                }
                for (clave, x) in &av.lineas {
                    let l = n::categorias::LineaRenta::de_clave(clave).unwrap();
                    c.igual(&format!("{t} linea {clave}"), cent(*x), an.lineas[&l].centimos());
                }
                // 130 y 303 calculados.
                c.casillas(&format!("{t} 130"), &modelo_130::calcular(&d, anio, qn, &mut Memo::default()), &a.modelo_130(anio, q));
                c.casillas(&format!("{t} 303"), &modelo_303::calcular(&d, anio, qn, &mut Memo::default()), &a.modelo_303(anio, q));
                // Lo que cuenta (presentado si se leyó).
                c.casillas(&format!("{t} 130 cuenta"), &Trimestral::M130.cuenta(&d, anio, qn, &mut Memo::default()), &a.que_cuenta(n::Modelo::M130, anio, q));
                c.casillas(&format!("{t} 303 cuenta"), &Trimestral::M303.cuenta(&d, anio, qn, &mut Memo::default()), &a.que_cuenta(n::Modelo::M303, anio, q));
                c.igual(&format!("{t} obligado130"), modelo_130::obligado(&d, anio, qn) as i64, a.obligado_130(anio, q) as i64);
                c.igual(&format!("{t} se_libra"), modelo_130::se_libra(&d, anio, qn) as i64, a.se_libra_130(anio, Some(q)) as i64);
                let (xv, xn) = (modelo_130::exento(&d, anio, qn), a.exento_130(anio, Some(q)));
                c.igual(&format!("{t} exento"), xv.exento as i64, xn.exento as i64);
                c.igual(&format!("{t} exento.sugerido"), xv.sugerido.map_or(-1, |s| s as i64), xn.sugerido.map_or(-1, |s| s as i64));
                c.igual(&format!("{t} exento.pct"), cent(xv.pct), xn.pct.centesimas() as i64);
                c.igual(&format!("{t} en_actividad"), modelo_303::en_actividad(&d, anio, qn) as i64, a.en_actividad(anio, q) as i64);
                c.igual(&format!("{t} negativo"), (modelo_303::negativo(&d, anio, qn) == modelo_303::Negativo::Devolver) as i64, (a.negativo_303(anio, q) == n::Negativo::Devolver) as i64);
                c.igual(&format!("{t} de_baja"), hacienda::de_baja(&d, &ini, &fin) as i64, a.de_baja(n::Fecha::parse(&ini).unwrap(), n::Fecha::parse(&fin).unwrap()) as i64);
                c.igual(&format!("{t} fuera"), modelo_303::fuera(&d, &ini, &fin).len() as i64, a.fuera(n::Fecha::parse(&ini).unwrap(), n::Fecha::parse(&fin).unwrap()).len() as i64);
            }
            let t = format!("{caso} {anio}");
            let (rv, rn) = (modelo_130::rn_anterior(&d, anio), a.rn_anterior(anio));
            c.igual(&format!("{t} rn_anterior"), rv.valor.map_or(i64::MIN, cent), rn.valor.map_or(i64::MIN, |x| x.centimos()));
            let (nc, np) = gesshtor::informe::autonomo::terceros_347(&d, anio);
            let m347 = a.modelo_347(anio);
            c.igual(&format!("{t} 347 clientes"), nc as i64, m347.clientes.len() as i64);
            c.igual(&format!("{t} 347 proveedores"), np as i64, m347.proveedores.len() as i64);
            let v349 = gesshtor::informe::autonomo::trimestres_349(&d, anio);
            if nc + np + v349.len() > 0 {
                println!("   {t}: 347 con {nc} clientes y {np} proveedores; 349 en los trimestres {v349:?}");
            }
            let n349 = a.trimestres_349(anio);
            c.igual(&format!("{t} 349 trimestres"), v349.iter().fold(0, |m, q| m | 1 << q), n349.iter().fold(0, |m, q| m | 1 << q.numero()));
            for q in n::Trimestre::TODOS {
                c.igual(&format!("{t} 349 {q} toca"), v349.contains(&q.numero()) as i64, a.modelo_349(anio, q).toca() as i64);
            }
            let hasta = format!("{anio}-12-31");
            let (av, an) = (irpf::irpf_acumulado(&d, anio, &hasta), a.acumulado(anio, n::Fecha::ymd(anio, 12, 31)));
            for (k, x, y) in [("ingresos", av.ingresos, an.ingresos), ("gastos", av.gastos, an.gastos), ("gdj", av.gdj, an.gdj), ("rn", av.rn, an.rn)] {
                c.igual(&format!("{t} renta.{k}"), cent(x), y.centimos());
            }
            // El IRPF de la actividad del año con las reglas de cada comunidad.
            for (com, _) in irpf::COMUNIDADES.iter().map(|x| (x.0, x.1)).chain([("", "")]) {
                a.vive_en(com);
                let (g, red, base, cu) = irpf::cuota_actividad_con(&irpf::reglas(anio, com), av.rn + av.gdj, d.fiscal.gdj);
                let ni = a.irpf_actividad(anio);
                for (k, x, y) in [("gdj", g, ni.gdj), ("reduccion", red, ni.reduccion), ("base", base, ni.base), ("total", cu.total, ni.total)] {
                    c.igual(&format!("{t} irpf_actividad {com:?} {k}"), cent(x), y.centimos());
                }
            }
            a.vive_en("");
            // 390.
            let (v390, n390) = (modelo_390::calcular(&d, anio, &mut Memo::default()), a.modelo_390(anio));
            c.casillas(&format!("{t} 390"), &v390.casillas, &n390.casillas);
            c.igual(&format!("{t} 390 completo"), v390.completo as i64, n390.completo as i64);
            c.igual(&format!("{t} 390 sin_repartir"), v390.sin_repartir.len() as i64, n390.sin_repartir.len() as i64);
        }
        // Gasto a gasto.
        for g in &d.gastos {
            let gv = dominio::gasto::gasto_calc(g, &d);
            let Some(ng) = a.gastos().iter().find(|x| x.id == g.id) else {
                println!("{caso}: el gasto {} no tiene fecha válida ({:?}): no cuenta, como en gesshtor", g.id, g.fecha);
                continue;
            };
            let gn = a.calcula_gasto(ng);
            let t = format!("{caso} gasto {}", g.id);
            for (k, x, y) in [("cuota", gv.cuota, gn.cuota), ("iva_ded", gv.iva_ded, gn.iva_ded), ("coste", gv.coste, gn.coste), ("pagado", gv.pagado, gn.pagado)] {
                c.igual(&format!("{t} {k}"), cent(x), y.centimos());
            }
            c.igual(&format!("{t} flags"), gv.amortizable as i64 * 4 + gv.inversion_iva as i64 * 2 + gv.repetido as i64, gn.amortizable as i64 * 4 + gn.inversion_iva as i64 * 2 + gn.repetido as i64);
        }
        dorados::caso(&mut dorado, caso, d, &a);
        println!("{caso}: {} comparaciones, {} diferencias", c.casos, c.fallos.len());
        for f in c.fallos.iter().take(25) {
            println!("   {f}");
        }
        total += c.casos;
        todos.extend(c.fallos);
    }
    let mut c = Cuenta { casos: 0, fallos: Vec::new() };
    umbral(&mut c, &conjuntos[0].1);
    println!("umbral 347: {} comparaciones, {} diferencias", c.casos, c.fallos.len());
    for f in c.fallos.iter().take(10) {
        println!("   {f}");
    }
    total += c.casos;
    todos.extend(c.fallos);
    // Las reglas de IRPF: cada escala de cada año y comunidad, con una rejilla de bases.
    let mut c = Cuenta { casos: 0, fallos: Vec::new() };
    for anio in 2019..=2028 {
        for (com, _) in irpf::COMUNIDADES.iter().map(|x| (x.0, x.1)).chain([("", "")]) {
            let (rv, rn) = (irpf::reglas(anio, com), n::irpf::reglas(anio, com));
            c.igual(&format!("reglas {anio} {com} año"), rv.anio as i64, rn.anio as i64);
            for base in (0..=400_000).step_by(1_337).map(|x| x as f64 + 0.37).chain([12450.0, 12000.0, 5550.0, 300000.0]) {
                let (ev, en) = (irpf::cuota_general(&rv, base), n::irpf::cuota_general(&rn, n::Eur::de_f64(base)));
                c.igual(&format!("cuota_general {anio} {com} {base} estatal"), cent(ev.0), en.0.centimos());
                c.igual(&format!("cuota_general {anio} {com} {base} autonómica"), cent(ev.1), en.1.centimos());
            }
            for rend in [-500.0, 0.0, 1234.56, 7999.99, 8000.0, 9500.0, 11999.0, 12000.0, 20000.0, 33333.33, 60000.0, 150000.0, 400000.0] {
                for gdj in [true, false] {
                    let (v, (gd, red, base, cu)) = ((), irpf::cuota_actividad_con(&rv, rend, gdj));
                    let _ = v;
                    let nn = n::irpf::cuota_actividad(&rn, n::Eur::de_f64(rend), gdj);
                    c.igual(&format!("actividad {anio} {com} {rend} {gdj} gdj"), cent(gd), nn.gdj.centimos());
                    c.igual(&format!("actividad {anio} {com} {rend} {gdj} reduccion"), cent(red), nn.reduccion.centimos());
                    c.igual(&format!("actividad {anio} {com} {rend} {gdj} base"), cent(base), nn.base.centimos());
                    c.igual(&format!("actividad {anio} {com} {rend} {gdj} total"), cent(cu.total), nn.total.centimos());
                }
            }
        }
        let (gv, gn) = (irpf::gdj_reglas(anio), n::irpf::gdj_reglas(anio));
        c.igual(&format!("gdj {anio}"), cent(gv.0) * 1_000_000 + cent(gv.1), gn.pct.centesimas() as i64 * 1_000_000 + gn.max.centimos());
    }
    println!("irpf: {} comparaciones, {} diferencias", c.casos, c.fallos.len());
    for f in c.fallos.iter().take(25) {
        println!("   {f}");
    }
    total += c.casos;
    todos.extend(c.fallos);
    println!("TOTAL: {total} comparaciones, {} diferencias", todos.len());
    if !todos.is_empty() {
        std::process::exit(1);
    }
    if let Some(ruta) = std::env::args().skip_while(|a| a != "--dorados").nth(1) {
        std::fs::write(&ruta, dorado).unwrap();
        println!("escrito {ruta}");
    }
}
