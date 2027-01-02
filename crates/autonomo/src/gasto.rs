//! Lo que cuenta cada gasto en el IVA y en el IRPF, con las amortizaciones.
use crate::autonomo::Autonomo;
use crate::categorias::{Cat, Categoria, Especial, Origen};
use crate::eur::{divide_redondeando, Eur, Pct};
use crate::fecha::Fecha;
use crate::hechos::Gasto;
use crate::iva::Iva;

/// Hasta esto (sin IVA) un bien se deduce entero; si cuesta más, se amortiza.
pub const LIMITE_AMORTIZAR: Eur = Eur::de_euros(300);
/// Bien de inversión para el IVA: más de 3.005,06 € (art. 108 LIVA).
pub const BIEN_DE_INVERSION: Eur = Eur::de_centimos(300_506);

#[derive(Debug, Clone)]
pub struct GastoCalc {
    pub cat: &'static Cat,
    pub origen: Origen,
    pub base: Eur,
    pub iva: Iva,
    /// Cuota de IVA (en los de la UE o de fuera, la que autoliquidas tú).
    pub cuota: Eur,
    pub p_iva: Pct,
    pub p_irpf: Pct,
    /// IVA que te deduces.
    pub iva_ded: Eur,
    /// Coste fiscal en el IRPF: la parte afecta del gasto más el IVA que no recuperas.
    pub coste: Eur,
    /// Se amortiza (equipos de más de 300 €).
    pub amortizable: bool,
    /// Bien de inversión para el IVA (más de 3.005,06 €).
    pub inversion_iva: bool,
    /// Lo que pagaste.
    pub pagado: Eur,
    /// Una cuota apuntada a mano en un mes con recibo de la Seguridad Social: no cuenta.
    pub repetido: bool,
}

impl Autonomo {
    /// % de la vivienda afecto a la actividad (30 % de m² despacho ÷ m² totales).
    fn pct_vivienda(&self) -> Pct {
        let (v, d) = (self.opciones.m2_vivienda, self.opciones.m2_despacho);
        if v <= 0.0 || d <= 0.0 || v.is_nan() || d.is_nan() {
            return Pct::CERO;
        }
        Pct::de_f64(30.0 * (d / v).min(1.0))
    }

    pub fn calcula_gasto(&self, g: &Gasto) -> GastoCalc {
        let cat = g.categoria.datos();
        let origen = g.origen;
        let base = g.base;
        let iva = if origen == Origen::Sin { Iva::Cero } else { g.iva };
        let cuota = match origen {
            Origen::Espana => g.cuota.unwrap_or_else(|| base.por(iva.pct())),
            // inversión del sujeto pasivo: la autoliquidas tú
            Origen::Ue | Origen::Fuera => base.por(iva.pct()),
            Origen::Sin => Eur::CERO,
        };
        let mut p_iva = g.p_iva.unwrap_or(cat.p_iva);
        let mut p_irpf = g.p_irpf.unwrap_or(cat.p_irpf);
        if cat.especial == Especial::Vivienda && !g.p_manual {
            p_iva = self.pct_vivienda();
            p_irpf = p_iva;
        }
        if origen == Origen::Sin || (origen == Origen::Espana && g.iva_no_deducible) {
            p_iva = Pct::CERO;
        }
        let iva_ded = cuota.por(p_iva);
        let mut coste = ((base + cuota).por(p_irpf) - iva_ded).max(Eur::CERO);
        if cat.especial == Especial::Dietas {
            coste = coste.min(g.dieta.limite());
        }
        // Un recibo de la Seguridad Social cuenta entero (y los de devolución, restando).
        if g.recibo {
            coste = base;
        }
        let amortizable = cat.amort.is_some() && base > LIMITE_AMORTIZAR;
        let inversion_iva = cat.amort.is_some() && base > BIEN_DE_INVERSION;
        let mut pagado = if origen == Origen::Espana { base + cuota } else { base };
        let repetido = g.categoria == Categoria::CuotaAutonomo && !g.recibo && self.meses_con_recibo.contains(&(g.fecha.anio(), g.fecha.mes()));
        if repetido {
            (coste, pagado) = (Eur::CERO, Eur::CERO);
        }
        GastoCalc { cat, origen, base, iva, cuota, p_iva, p_irpf, iva_ded, coste, amortizable, inversion_iva, pagado, repetido }
    }
}

/// Amortización de un bien en [desde, hasta] (ambos incluidos), por días: el coste × su % anual × los días ÷ 365, sin
/// pasar de lo que queda por amortizar. Con aritmética exacta (fracciones de céntimo) y redondeando solo al final.
pub fn amort_en_rango(g: &Gasto, gc: &GastoCalc, desde: Fecha, hasta: Fecha) -> Eur {
    let valor = gc.coste.centimos() as i128;
    if valor <= 0 || g.fecha > hasta {
        return Eur::CERO;
    }
    let coef = g.amort.or(gc.cat.amort).map_or(1000, |t| t.pct().centesimas()) as i128;
    let a = g.fecha.max(desde);
    let d1 = g.fecha.dias_hasta(a) as i128;
    let d2 = a.dias_hasta(hasta) as i128 + 1;
    // Todo multiplicado por 3.650.000 (= 10.000 × 365) para no dividir hasta el final.
    const D: i128 = 3_650_000;
    let ya = (valor * D).min(valor * coef * d1);
    let res = (valor * D - ya).min(valor * coef * d2).max(0);
    Eur::de_centimos(divide_redondeando(res, D))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;

    fn hoy() -> Fecha {
        Fecha::ymd(2026, 2, 1)
    }

    #[test]
    fn un_gasto_normal() {
        let a = Autonomo::new();
        // 100 € de software al 21 %: 21 de IVA deducible, 100 de coste.
        let g = Gasto::nuevo("g", hoy(), Categoria::Software, Eur::from(100));
        let c = a.calcula_gasto(&g);
        assert_eq!((c.cuota, c.iva_ded, c.coste, c.pagado), (Eur::from(21), Eur::from(21), Eur::from(100), Eur::from(121)));
        // El coche: la mitad del IVA, y nada en el IRPF, pero el IVA que no recuperas cuenta... como coste cero (máx. 0).
        let g = Gasto::nuevo("v", hoy(), Categoria::Vehiculo, Eur::from(200));
        let c = a.calcula_gasto(&g);
        assert_eq!((c.cuota, c.iva_ded, c.coste), (Eur::from(42), Eur::from(21), Eur::CERO));
        // Tique sin tu NIF: sin IVA deducible, y ese IVA se suma al coste.
        let g = Gasto { iva_no_deducible: true, ..Gasto::nuevo("t", hoy(), Categoria::Software, Eur::from(10)) };
        let c = a.calcula_gasto(&g);
        assert_eq!((c.iva_ded, c.coste), (Eur::CERO, Eur::de_f64(12.1)));
    }

    #[test]
    fn amortizacion_por_dias() {
        let a = Autonomo::new();
        // 1.000 € de ordenador el 1-7-2026: el 26 % al año, 184 días de 2026 (del 1 de julio al 31 de diciembre).
        let g = Gasto::nuevo("e", Fecha::ymd(2026, 7, 1), Categoria::Equipo, Eur::from(1000));
        let c = a.calcula_gasto(&g);
        assert!(c.amortizable && !c.inversion_iva);
        let a26 = amort_en_rango(&g, &c, Fecha::ymd(2026, 1, 1), Fecha::ymd(2026, 12, 31));
        assert_eq!(a26, Eur::de_f64(1000.0 * 0.26 * 184.0 / 365.0)); // 131,07
        // Hasta 300 €, entero en su año y nada de amortizar.
        let g = Gasto::nuevo("m", hoy(), Categoria::Equipo, Eur::from(300));
        assert!(!a.calcula_gasto(&g).amortizable);
        // Con su tabla propia (herramientas, 30 %).
        let g = Gasto { amort: Some(crate::categorias::Tabla::Herramientas), ..Gasto::nuevo("h", Fecha::ymd(2026, 1, 1), Categoria::Equipo, Eur::from(1000)) };
        let c = a.calcula_gasto(&g);
        assert_eq!(amort_en_rango(&g, &c, Fecha::ymd(2026, 1, 1), Fecha::ymd(2026, 12, 31)), Eur::de_f64(1000.0 * 0.30 * 365.0 / 365.0));
    }

    /// Un recibo de la Seguridad Social cuenta entero; una cuota a mano del mismo mes, no.
    #[test]
    fn los_recibos_son_gastos() {
        let mut a = Autonomo::new();
        let mut recibo = Gasto::nuevo("ss:1", Fecha::ymd(2026, 2, 27), Categoria::CuotaAutonomo, Eur::from(300));
        recibo.recibo = true;
        a.agrega_gasto(recibo.clone());
        let mano = Gasto::nuevo("a", Fecha::ymd(2026, 2, 10), Categoria::CuotaAutonomo, Eur::from(300));
        let otra = Gasto::nuevo("b", Fecha::ymd(2026, 4, 30), Categoria::CuotaAutonomo, Eur::from(300));
        assert_eq!(a.calcula_gasto(&recibo).coste, Eur::from(300));
        let (x, y) = (a.calcula_gasto(&mano), a.calcula_gasto(&otra));
        assert!(x.repetido && x.coste.es_cero() && x.pagado.es_cero());
        assert!(!y.repetido && y.coste == Eur::from(300));
        // Un recibo de devolución resta.
        let devolucion = Gasto { recibo: true, ..Gasto::nuevo("ss:2", Fecha::ymd(2026, 3, 1), Categoria::CuotaAutonomo, Eur::from(-50)) };
        assert_eq!(a.calcula_gasto(&devolucion).coste, Eur::from(-50));
    }

    #[test]
    fn vivienda_y_dietas() {
        let mut a = Autonomo::new();
        a.opciones_mut().m2_vivienda = 80.0;
        a.opciones_mut().m2_despacho = 10.0;
        // 30 % × 10/80 = 3,75 %.
        let g = Gasto::nuevo("v", hoy(), Categoria::Vivienda, Eur::from(100));
        let c = a.calcula_gasto(&g);
        assert_eq!(c.p_irpf, 3.75.pct());
        assert_eq!(c.iva_ded, Eur::de_f64(0.79)); // 21 × 3,75 % = 0,7875
        // Las dietas, con su límite diario (26,67 € España sin pernoctar).
        let g = Gasto::nuevo("d", hoy(), Categoria::Dietas, Eur::from(40));
        let c = a.calcula_gasto(&g);
        assert_eq!(c.coste, Eur::de_f64(26.67));
    }
}
