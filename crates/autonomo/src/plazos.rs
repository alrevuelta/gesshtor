//! Los plazos de presentación: 303 y 130 del 1 al 20 del mes siguiente al trimestre (el 4T, hasta el 30 de enero, con el
//! 390), la Renta del 1 de abril al 30 de junio y el 347 en febrero. Si el último día es sábado o domingo, pasa al lunes.
use crate::autonomo::Modelo;
use crate::fecha::{Fecha, Trimestre};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plazo {
    pub anio: i32,
    pub trimestre: Trimestre,
    pub inicio: Fecha,
    pub fin: Fecha,
    /// Último día para domiciliar el pago, si Hacienda ya lo ha publicado (`DOMICILIAR`).
    pub domiciliar: Option<Fecha>,
    pub modelos: Vec<Modelo>,
}

/// El último día para domiciliar el 303 y el 130 de cada trimestre, (ejercicio, trimestre, mes, día), tal como lo publica la
/// AEAT en el calendario del contribuyente («Plazos de presentación de autoliquidaciones con domiciliación bancaria»). No
/// se calcula: el 4T de 2025 acabó el 27 de enero aunque la regla general diga el 25. Cada año, añadir los suyos cuando salga
/// su calendario; hasta entonces, no hay fecha.
const DOMICILIAR: [(i32, u32, i32, u32, u32); 4] = [(2025, 4, 2026, 1, 27), (2026, 1, 2026, 4, 15), (2026, 2, 2026, 7, 15), (2026, 3, 2026, 10, 15)];

/// Los plazos de los trimestres de un año (303 y 130; el 4T, también el 390).
pub fn plazos_trimestres(anio: i32) -> Vec<Plazo> {
    Trimestre::TODOS
        .into_iter()
        .map(|q| {
            let (inicio, fin) = if q == Trimestre::T4 {
                (Fecha::ymd(anio + 1, 1, 1), Fecha::ymd(anio + 1, 1, 30).habil())
            } else {
                let m = q.numero() * 3 + 1;
                (Fecha::ymd(anio, m, 1), Fecha::ymd(anio, m, 20).habil())
            };
            let domiciliar = DOMICILIAR.iter().find(|x| (x.0, x.1) == (anio, q.numero())).map(|x| Fecha::ymd(x.2, x.3, x.4));
            let modelos = if q == Trimestre::T4 { vec![Modelo::M303, Modelo::M130, Modelo::M390] } else { vec![Modelo::M303, Modelo::M130] };
            Plazo { anio, trimestre: q, inicio, fin, domiciliar, modelos }
        })
        .collect()
}

/// Plazo de la Renta de un año: del 1 de abril al 30 de junio del siguiente.
pub fn plazo_renta(anio: i32) -> (Fecha, Fecha) {
    (Fecha::ymd(anio + 1, 4, 1), Fecha::ymd(anio + 1, 6, 30).habil())
}

/// Plazo del 347 de un año: febrero del siguiente (si el último día es inhábil, el primero hábil después).
pub fn plazo_347(anio: i32) -> (Fecha, Fecha) {
    (Fecha::ymd(anio + 1, 2, 1), Fecha::fin_de_mes(anio + 1, 2).habil())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plazos() {
        // 20 de julio de 2025 fue domingo: pasa al lunes 21.
        assert_eq!(plazos_trimestres(2025)[1].fin, Fecha::ymd(2025, 7, 21));
        assert_eq!(plazos_trimestres(2026)[3].fin, Fecha::ymd(2027, 2, 1)); // 30 ene 2027 es sábado
        // Lo publicado por la AEAT para domiciliar; lo que aún no ha publicado, sin fecha.
        assert_eq!(plazos_trimestres(2025)[3].domiciliar, Some(Fecha::ymd(2026, 1, 27)));
        assert_eq!(plazos_trimestres(2026)[2].domiciliar, Some(Fecha::ymd(2026, 10, 15)));
        assert_eq!(plazos_trimestres(2026)[3].domiciliar, None);
        // El 347 de 2025 acabó el 2 de marzo de 2026 (28 de febrero, sábado).
        assert_eq!(plazo_347(2025), (Fecha::ymd(2026, 2, 1), Fecha::ymd(2026, 3, 2)));
        assert_eq!(plazos_trimestres(2026)[3].modelos, [Modelo::M303, Modelo::M130, Modelo::M390]);
    }
}
