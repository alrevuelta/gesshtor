//! El bloque de la actividad económica de la Renta (modelo 100, estimación directa simplificada): solo lo relativo a la
//! actividad del autónomo. Las casillas son las de la Renta de 2018 en adelante (las mismas que lee gesshtor de su PDF).
use crate::autonomo::Autonomo;
use crate::casillas::Casillas;
use crate::categorias::LineaRenta;
use crate::fecha::Fecha;

/// Ingresos íntegros de la actividad.
pub const INGRESOS: u32 = 180;
/// Provisiones deducibles y gastos de difícil justificación (es la última de las casillas de gastos y cuenta en la 223).
pub const PROVISIONES_Y_GDJ: u32 = 222;
/// Total de gastos fiscalmente deducibles.
pub const TOTAL_GASTOS: u32 = 223;
/// Rendimiento neto.
pub const RENDIMIENTO_NETO: u32 = 224;

impl Autonomo {
    /// Las casillas de la actividad de la Renta de un año, con lo facturado y gastado: los ingresos (180), cada línea de gastos
    /// (181, 183, 184… 217), las provisiones y la difícil justificación juntas (222), el total de gastos (223: la suma de todas
    /// las líneas, la 222 incluida) y el rendimiento neto (224). No incluye la reducción por rentas bajas (234-235): depende de las demás rentas, que el crate no conoce
    /// (`irpf::cuota_actividad` la calcula suponiendo que no hay otras).
    pub fn renta_actividad(&self, anio: i32) -> Casillas {
        let a = self.acumulado(anio, Fecha::ymd(anio, 12, 31));
        let mut c = Casillas::new();
        c.pon(INGRESOS, a.ingresos);
        for l in LineaRenta::TODAS {
            let casilla: u32 = l.casilla().parse().expect("las casillas de la Renta son números");
            c.pon(casilla, a.lineas.get(&l).copied().unwrap_or_default());
        }
        // La 222 («provisiones y difícil justificación») es la línea `Provisiones` del acumulado, que ya lleva la difícil
        // justificación (ninguna categoría de gasto va ahí): no hay que sumarla otra vez.
        c.pon(TOTAL_GASTOS, a.gastos);
        c.pon(RENDIMIENTO_NETO, a.rn);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Ninguna línea comparte casilla con otra ni con los ingresos, el total o el neto; la única que cae en la 222 es
    /// «provisiones» (que es donde va la difícil justificación).
    #[test]
    fn las_casillas_no_chocan() {
        let mut vistas = BTreeSet::new();
        for l in LineaRenta::TODAS {
            let c: u32 = l.casilla().parse().unwrap();
            assert!(vistas.insert(c), "casilla repetida: {c}");
            assert!(![INGRESOS, TOTAL_GASTOS, RENDIMIENTO_NETO].contains(&c), "{c}");
            assert_eq!(c == PROVISIONES_Y_GDJ, l == LineaRenta::Provisiones);
        }
    }
}
