//! El IRPF de la actividad de un autónomo:
//!
//! 1. **Lo acumulado desde el 1 de enero** (`Autonomo::acumulado`): ingresos, gastos por línea de la Renta, difícil
//!    justificación y rendimiento neto. Lo usan el 130 y el bloque de actividad de la Renta.
//! 2. **La cuota** de una actividad de un año entero, sin otras rentas (`cuota_actividad`), con las reglas de cada año
//!    y comunidad (`reglas`), copiadas de las de gesshtor (ver `tablas.rs`).
use crate::autonomo::Autonomo;
use crate::categorias::{Especial, LineaRenta};
use crate::eur::{divide_redondeando, Eur, Pct};
use crate::fecha::{Fecha, Trimestre};
use crate::gasto::amort_en_rango;
use crate::tablas::{Escala, Reglas as ReglasEscala, AUTONOMICAS, ESTATAL, GDJ, GDJ_GENERAL, MINIMO_RENTAS_BAJAS};
use std::collections::BTreeMap;

/// Las comunidades: (clave, nombre). Las cuatro últimas no tienen reglas: Ceuta y Melilla tienen su propia deducción, y
/// País Vasco y Navarra su IRPF.
pub const COMUNIDADES: [(&str, &str); 19] = [
    ("andalucia", "Andalucía"),
    ("aragon", "Aragón"),
    ("asturias", "Principado de Asturias"),
    ("baleares", "Illes Balears"),
    ("canarias", "Canarias"),
    ("cantabria", "Cantabria"),
    ("castilla-mancha", "Castilla-La Mancha"),
    ("castilla-leon", "Castilla y León"),
    ("cataluna", "Cataluña"),
    ("extremadura", "Extremadura"),
    ("galicia", "Galicia"),
    ("madrid", "Comunidad de Madrid"),
    ("murcia", "Región de Murcia"),
    ("rioja", "La Rioja"),
    ("valenciana", "Comunitat Valenciana"),
    ("ceuta", "Ceuta"),
    ("melilla", "Melilla"),
    ("pais-vasco", "País Vasco (régimen foral)"),
    ("navarra", "Navarra (régimen foral)"),
];

/// «castilla-leon» → «Castilla y León» (la clave tal cual si no se conoce).
pub fn nombre_comunidad(clave: &str) -> &str {
    COMUNIDADES.iter().find(|c| c.0 == clave).map_or(clave, |c| c.1)
}

/// % y máximo de los gastos de difícil justificación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gdj {
    pub pct: Pct,
    pub max: Eur,
}

const GENERAL: Gdj = Gdj { pct: Pct::de_centesimas(GDJ_GENERAL.0), max: Eur::de_centimos(GDJ_GENERAL.1) };

/// % y máximo de los gastos de difícil justificación de un año. Antes del primer año de la lista, el del primero; después
/// del último, el general del Reglamento: las subidas de 2023 y 2026 lo son solo de ese año, y no se arrastran al
/// siguiente.
pub fn gdj_reglas(anio: i32) -> Gdj {
    if GDJ.last().is_some_and(|g| anio > g.0) {
        return GENERAL;
    }
    let r = GDJ.iter().rev().find(|g| g.0 <= anio).unwrap_or(&GDJ[0]);
    Gdj { pct: Pct::de_centesimas(r.1), max: Eur::de_centimos(r.2) }
}

/// Los de difícil justificación con que se calcula el 130 del trimestre `q` de un año. Son los del año (`gdj_reglas`),
/// salvo en 2026: la subida de la DA 67.ª «se tendrá en cuenta para cuantificar el rendimiento neto a efectos del pago
/// fraccionado correspondiente al cuarto trimestre de 2026», así que los 130 del 1T al 3T siguen con el general (5 %,
/// 2.000 €) y el del 4T, acumulado desde el 1 de enero, ya con el 10 % y 3.000 €.
pub fn gdj_reglas_130(anio: i32, q: Trimestre) -> Gdj {
    if anio == 2026 && q < Trimestre::T4 { GENERAL } else { gdj_reglas(anio) }
}

/// Lo acumulado del IRPF de la actividad desde el 1 de enero hasta una fecha.
#[derive(Debug, Clone, Default)]
pub struct Acumulado {
    pub ingresos: Eur,
    pub retenciones: Eur,
    /// Ingresos de facturas con retención (para la exención del 130).
    pub ingresos_con_ret: Eur,
    /// Gastos por línea de la Renta.
    pub lineas: BTreeMap<LineaRenta, Eur>,
    /// Todos los gastos, con el de difícil justificación.
    pub gastos: Eur,
    pub gdj: Eur,
    /// Rendimiento neto (ingresos − gastos).
    pub rn: Eur,
}

impl Autonomo {
    /// Lo acumulado desde el 1 de enero de `anio` hasta `hasta`, con los de difícil justificación del año.
    pub fn acumulado(&self, anio: i32, hasta: Fecha) -> Acumulado {
        self.acumulado_con(anio, hasta, gdj_reglas(anio))
    }

    /// Como `acumulado`, con el % y el máximo de los gastos de difícil justificación que se digan (el 130 de un trimestre
    /// no siempre lleva los del año: ver `gdj_reglas_130`).
    pub fn acumulado_con(&self, anio: i32, hasta: Fecha, gdj: Gdj) -> Acumulado {
        let desde = Fecha::ymd(anio, 1, 1);
        let mut lineas: BTreeMap<LineaRenta, Eur> = LineaRenta::TODAS.iter().map(|l| (*l, Eur::CERO)).collect();
        let (mut ingresos, mut retenciones, mut ingresos_con_ret) = (Eur::CERO, Eur::CERO, Eur::CERO);
        for f in &self.facturas {
            if !(desde..=hasta).contains(&f.devengo()) {
                continue;
            }
            let t = f.totales();
            ingresos += t.base;
            retenciones += t.retencion;
            if t.retencion.es_positivo() {
                ingresos_con_ret += t.base;
            }
        }
        let mut salud = Eur::CERO;
        for g in &self.gastos {
            let gc = self.calcula_gasto(g);
            if gc.amortizable {
                *lineas.entry(LineaRenta::Amortizaciones).or_default() += amort_en_rango(g, &gc, desde, hasta);
            } else if (desde..=hasta).contains(&g.fecha) {
                if gc.cat.especial == Especial::Salud {
                    salud += gc.coste;
                } else {
                    *lineas.entry(gc.cat.renta).or_default() += gc.coste;
                }
            }
        }
        // 500 € por persona cubierta (como mínimo, una).
        let salud_max = Eur::de_euros(500) * self.opciones.personas_salud.max(1) as i64;
        *lineas.entry(LineaRenta::Seguros).or_default() += salud.min(salud_max);
        let subtotal: Eur = lineas.iter().filter(|(k, _)| **k != LineaRenta::Provisiones).map(|(_, v)| *v).sum();
        let rn_previo = ingresos - subtotal;
        // 5 % (7 % en 2023, 10 % en 2026), con un máximo.
        let gdj = if self.opciones.gdj { rn_previo.por(gdj.pct).max(Eur::CERO).min(gdj.max) } else { Eur::CERO };
        lineas.insert(LineaRenta::Provisiones, gdj);
        let gastos = subtotal + gdj;
        Acumulado { ingresos, retenciones, ingresos_con_ret, lineas, gastos, gdj, rn: ingresos - gastos }
    }
}

impl Autonomo {
    /// El IRPF de la actividad de un año entero, sin otras rentas, con las reglas de tu comunidad (sin comunidad, o foral, la
    /// escala estatal hace también de autonómica: una aproximación, ver `Reglas::autonomica`). El rendimiento es lo facturado
    /// menos lo gastado (con la cuota de autónomo) y antes de la difícil justificación, que se resta según `Opciones::gdj`.
    pub fn irpf_actividad(&self, anio: i32) -> CuotaActividad {
        let a = self.acumulado(anio, Fecha::ymd(anio, 12, 31));
        let rendimiento = a.ingresos - (a.gastos - a.gdj);
        cuota_actividad(&reglas(anio, &self.comunidad), rendimiento, self.opciones.gdj)
    }
}

/* ================= la cuota de una actividad de un año entero ================= */

/// Las reglas con que se calcula un año.
#[derive(Debug, Clone, Copy)]
pub struct Reglas {
    /// El año de las reglas: si no están las del año pedido, las del último que tiene antes (o el primero).
    pub anio: i32,
    pub estatal: &'static ReglasEscala,
    /// Las de tu comunidad; `None` si no se sabe o no las tiene el crate (entonces la escala estatal hace también de
    /// autonómica: una aproximación).
    pub autonomica: Option<&'static ReglasEscala>,
    /// Un mínimo autonómico más alto con una base liquidable pequeña: (hasta esa base, mínimo).
    pub minimo_rentas_bajas: Option<(Eur, Eur)>,
}

/// Las reglas de un año para una comunidad (por su clave; "" si no se sabe).
pub fn reglas(anio: i32, comunidad: &str) -> Reglas {
    let (y, estatal) = ESTATAL.iter().rev().find(|(y, _)| *y <= anio).unwrap_or(&ESTATAL[0]);
    let autonomica = AUTONOMICAS.iter().find(|(c, _)| *c == comunidad).and_then(|(_, v)| v.iter().find(|(a, _)| a == y)).map(|(_, a)| a);
    let minimo_rentas_bajas = MINIMO_RENTAS_BAJAS.iter().find(|m| m.0 == comunidad && m.1 == *y).map(|m| (Eur::de_centimos(m.2), Eur::de_centimos(m.3)));
    Reglas { anio: *y, estatal, autonomica, minimo_rentas_bajas }
}

/// La cuota de una base con una escala, como las tablas oficiales: la del principio del tramo y el resto al tipo.
pub fn por_tramos(escala: Escala, base: Eur) -> Eur {
    let base = base.max(Eur::CERO).centimos();
    let mut desde = 0i64;
    for &(hasta, tipo, cuota) in escala {
        if base <= hasta {
            return Eur::de_centimos(cuota + divide_redondeando((base - desde) as i128 * tipo as i128, 10_000));
        }
        desde = hasta;
    }
    escala.last().map_or(Eur::CERO, |&(_, tipo, cuota)| Eur::de_centimos(cuota + divide_redondeando((base - desde) as i128 * tipo as i128, 10_000)))
}

/// La cuota íntegra de una base liquidable general: (estatal, autonómica), cada escala menos lo del mínimo personal.
pub fn cuota_general(r: &Reglas, base: Eur) -> (Eur, Eur) {
    let e = r.estatal;
    let (escala, minimo) = r.autonomica.map_or((e.escala, e.minimo), |a| (a.escala, a.minimo));
    let mut minimo = Eur::de_centimos(minimo);
    if let Some((hasta, m)) = r.minimo_rentas_bajas
        && base <= hasta
    {
        minimo = m;
    }
    let estatal = por_tramos(e.escala, base) - por_tramos(e.escala, base.min(Eur::de_centimos(e.minimo)));
    let autonomica = por_tramos(escala, base) - por_tramos(escala, base.min(minimo));
    (estatal, autonomica)
}

/// La reducción del rendimiento neto de una actividad para quien tiene pocas rentas (art. 32.2.3.º de la Ley del IRPF):
/// con rentas (sin las exentas) de 8.000 € o menos, 1.620 €; de ahí a 12.000 €, 1.620 € menos el 0,405 de lo que pasen
/// de 8.000 €; desde 12.000 €, nada. Sin dejar el rendimiento en negativo.
pub fn reduccion_rentas_bajas(rentas: Eur, rendimiento: Eur) -> Eur {
    let r = rentas.centimos() as i128;
    // En milésimas de céntimo.
    let red = if r <= 800_000 {
        162_000 * 1000
    } else if r < 1_200_000 {
        162_000 * 1000 - 405 * (r - 800_000)
    } else {
        0
    };
    let tope = rendimiento.max(Eur::CERO).centimos() as i128 * 1000;
    Eur::de_centimos(divide_redondeando(red.min(tope), 1000))
}

/// El IRPF de una actividad de un año entero, sin otras rentas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuotaActividad {
    /// Gastos de difícil justificación.
    pub gdj: Eur,
    /// Reducción por rentas bajas.
    pub reduccion: Eur,
    /// Base liquidable.
    pub base: Eur,
    pub estatal: Eur,
    pub autonomica: Eur,
    /// Lo que toca pagar.
    pub total: Eur,
}

/// El IRPF de una actividad de un año entero, sin otras rentas: el rendimiento neto (`rendimiento`: ingresos menos
/// gastos, con la cuota de autónomo) menos la difícil justificación (si `con_gdj`) y la reducción por rentas bajas.
pub fn cuota_actividad(r: &Reglas, rendimiento: Eur, con_gdj: bool) -> CuotaActividad {
    let g = gdj_reglas(r.anio);
    let gdj = if rendimiento.es_positivo() && con_gdj { rendimiento.por(g.pct).min(g.max) } else { Eur::CERO };
    let neto = rendimiento - gdj;
    let reduccion = reduccion_rentas_bajas(neto, neto);
    let base = (neto - reduccion).max(Eur::CERO);
    let (estatal, autonomica) = cuota_general(r, base);
    CuotaActividad { gdj, reduccion, base, estatal, autonomica, total: estatal + autonomica }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;

    fn e(x: f64) -> Eur {
        Eur::de_f64(x)
    }

    #[test]
    fn dificil_justificacion() {
        let g = |p: i32, max: i32| Gdj { pct: p.pct(), max: Eur::from(max) };
        assert_eq!(gdj_reglas(2023), g(7, 2000));
        assert_eq!(gdj_reglas(2024), g(5, 2000));
        assert_eq!(gdj_reglas(2015), g(5, 2000)); // antes de 2020: la de 2020
        // 2026: la DA 67.ª sube 5 puntos el 5 % y el máximo a 3.000 €, solo para ese año.
        assert_eq!(gdj_reglas(2026), g(10, 3000));
        assert_eq!(gdj_reglas(2027), g(5, 2000), "la subida de 2026 no pasa al año siguiente");
        // En los 130 de 2026, la subida solo cuenta desde el del 4T (DA 67.ª, apartado 3).
        assert_eq!([Trimestre::T1, Trimestre::T2, Trimestre::T3].map(|q| gdj_reglas_130(2026, q)), [g(5, 2000); 3]);
        assert_eq!(gdj_reglas_130(2026, Trimestre::T4), g(10, 3000));
        assert_eq!([gdj_reglas_130(2025, Trimestre::T3), gdj_reglas_130(2027, Trimestre::T1)], [g(5, 2000); 2]);
        assert_eq!(gdj_reglas(2030), g(5, 2000));
    }

    #[test]
    fn que_reglas_se_usan() {
        let r = reglas(2025, "madrid");
        assert_eq!(r.anio, 2025);
        assert!(r.autonomica.is_some());
        // Sin las de ese año: las del último que hay antes; antes del primero, las del primero.
        assert_eq!(reglas(2026, "madrid").anio, 2026);
        assert_eq!(reglas(2027, "madrid").anio, 2026, "de 2027 aún no hay: las de 2026 (y `Reglas::anio` lo dice)");
        assert_eq!(reglas(2021, "madrid").anio, 2021);
        assert_eq!(reglas(2019, "madrid").anio, 2020);
        // Sin comunidad, o foral: sin escala autonómica.
        assert!(reglas(2025, "").autonomica.is_none() && reglas(2025, "navarra").autonomica.is_none());
        // Las quince de territorio común, todos los años.
        for (c, _) in &COMUNIDADES[..15] {
            for y in 2020..=2026 {
                assert!(reglas(y, c).autonomica.is_some(), "{c} {y}");
            }
        }
        // Cataluña, 2020: con una base de 12.450 € o menos, un mínimo autonómico de 6.105 € (si no, el de 5.550 €).
        let r = reglas(2020, "cataluna");
        let es = r.autonomica.unwrap().escala;
        assert_eq!(cuota_general(&r, e(12000.0)).1, por_tramos(es, e(12000.0)) - por_tramos(es, e(6105.0)));
        assert_eq!(cuota_general(&r, e(12500.0)).1, por_tramos(es, e(12500.0)) - por_tramos(es, e(5550.0)));
        assert!(reglas(2021, "cataluna").minimo_rentas_bajas.is_none());
        assert_eq!(nombre_comunidad("castilla-leon"), "Castilla y León");
        assert_eq!(nombre_comunidad("x"), "x");
    }

    /// Cada escala cuadra consigo misma: la cuota al empezar un tramo es la del anterior más lo de ese tramo (ancho por
    /// tipo), como en las tablas oficiales (con un céntimo de redondeo); los tramos, crecientes. Así, una cifra mal copiada
    /// salta. Salvo Murcia 2022 (el Decreto-ley 4/2022 deflactó solo los cuatro primeros tramos) y Canarias 2026 (la Ley
    /// 11/2026 da las cuotas de una escala deflactada y los umbrales redondeados a euros no cuadran con el céntimo).
    #[test]
    fn las_escalas_cuadran() {
        let cuadra = |que: &str, escala: Escala| {
            let (mut desde, mut cuota) = (0i64, 0i64);
            let tolerancia = if que == "canarias 2026" { 7 } else { 1 };
            for (i, &(hasta, tipo, c)) in escala.iter().enumerate() {
                let salto = if que == "murcia 2022" && i == 4 { 871_667 - 862_583 } else { 0 };
                assert!((c - cuota - salto).abs() <= tolerancia, "{que}, tramo {}: {c} y debería ser {cuota}", i + 1);
                assert!(hasta > desde && tipo > 0, "{que}, tramo {}", i + 1);
                if hasta == i64::MAX {
                    assert_eq!(i, escala.len() - 1, "{que}: el último tramo, sin tope");
                    return;
                }
                cuota = c + ((hasta - desde) as i128 * tipo as i128 / 10_000) as i64;
                desde = hasta;
            }
            panic!("{que}: el último tramo, sin tope");
        };
        for (y, r) in ESTATAL {
            cuadra(&format!("estatal {y}"), r.escala);
        }
        for (c, v) in AUTONOMICAS {
            for (y, r) in v.iter() {
                cuadra(&format!("{c} {y}"), r.escala);
            }
        }
    }

    #[test]
    fn escalas() {
        let es = reglas(2025, "").estatal.escala;
        assert_eq!(por_tramos(es, e(0.0)), e(0.0));
        assert_eq!(por_tramos(es, e(5550.0)), e(527.25));
        assert_eq!(por_tramos(es, e(26095.0)), e(2997.0));
        assert_eq!(por_tramos(es, e(1_000_000.0)), e(62950.75 + 700_000.0 * 0.245));
        assert_eq!(por_tramos(es, e(-5.0)), e(0.0));
    }

    /// La reducción por rentas bajas: 1.620 € hasta 8.000 €, baja 0,405 por euro hasta 12.000 €.
    #[test]
    fn reduccion_por_rentas_bajas() {
        assert_eq!(reduccion_rentas_bajas(e(8000.0), e(8000.0)), e(1620.0));
        assert_eq!(reduccion_rentas_bajas(e(10000.0), e(10000.0)), e(1620.0 - 0.405 * 2000.0));
        assert_eq!(reduccion_rentas_bajas(e(12000.0), e(12000.0)), e(0.0));
        assert_eq!(reduccion_rentas_bajas(e(500.0), e(500.0)), e(500.0), "no más que el rendimiento");
    }

    /// La cuota de una actividad de un año entero, sin otras rentas.
    #[test]
    fn cuota_de_una_actividad() {
        // 30.000 € de rendimiento en Madrid, 2025: difícil justificación del 5 % (1.500 €).
        let r = reglas(2025, "madrid");
        let c = cuota_actividad(&r, e(30000.0), true);
        assert_eq!((c.gdj, c.reduccion, c.base), (e(1500.0), e(0.0), e(28500.0)));
        assert_eq!(c.total, c.estatal + c.autonomica);
        // Sin difícil justificación.
        assert_eq!(cuota_actividad(&r, e(30000.0), false).base, e(30000.0));
        // Por debajo del mínimo, nada.
        assert_eq!(cuota_actividad(&r, e(5000.0), false).total, e(0.0));
    }
}
