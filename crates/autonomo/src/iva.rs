//! Los tipos de IVA, por clase: cada clase tiene sus casillas en el 303 y su porcentaje depende de la fecha.
use crate::eur::Pct;

/// El IVA de una línea de factura o de un gasto.
///
/// Según las instrucciones del 303 (sede.agenciatributaria.gob.es → IVA → Modelo 303 → Instrucciones 2026): 150-152 al
/// 0 % (el de hoy es el de los bienes donados a entidades sin fines lucrativos, art. 91.Cuatro de la Ley 37/1992), 01-03
/// al 4 %, 04-06 al 10 % y 07-09 al 21 %. No hay otro tipo hoy (arts. 90 y 91 de la Ley del IVA): el 5 % acabó el
/// 30-9-2024 y el 2 % y el 7,5 %, el 31-12-2024 (RDL 4/2024, art. 1). Una línea con otro tipo (`Otro`: la luz del 5 % de
/// 2023, por ejemplo) cuenta en la factura pero **no va al 303**, y el 303 lo dice (`Aviso::TipoSinCasilla`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Iva {
    General,
    Reducido,
    Superreducido,
    Cero,
    Otro(Pct),
}

impl Iva {
    /// De un porcentaje: 21 → `General`, 10 → `Reducido`, 4 → `Superreducido`, 0 → `Cero`, otro → `Otro`.
    pub fn de_pct(p: Pct) -> Iva {
        match p.centesimas() {
            2100 => Iva::General,
            1000 => Iva::Reducido,
            400 => Iva::Superreducido,
            0 => Iva::Cero,
            _ => Iva::Otro(p),
        }
    }

    pub fn pct(self) -> Pct {
        match self {
            Iva::General => Pct::de_centesimas(2100),
            Iva::Reducido => Pct::de_centesimas(1000),
            Iva::Superreducido => Pct::de_centesimas(400),
            Iva::Cero => Pct::CERO,
            Iva::Otro(p) => p,
        }
    }

    /// Las casillas del 303 de su base y su cuota; ninguna para un tipo que no es de hoy.
    pub fn casillas(self) -> Option<(u32, u32)> {
        match self {
            Iva::Cero => Some((150, 152)),
            Iva::Superreducido => Some((1, 3)),
            Iva::Reducido => Some((4, 6)),
            Iva::General => Some((7, 9)),
            Iva::Otro(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;

    #[test]
    fn por_clase() {
        assert_eq!((Iva::de_pct(21.pct()), Iva::de_pct(0.pct()), Iva::de_pct(5.pct()), Iva::de_pct(7.5.pct())), (Iva::General, Iva::Cero, Iva::Otro(5.pct()), Iva::Otro(7.5.pct())));
        assert_eq!(Iva::Reducido.casillas(), Some((4, 6)));
        assert_eq!(Iva::Otro(5.pct()).casillas(), None);
    }
}
