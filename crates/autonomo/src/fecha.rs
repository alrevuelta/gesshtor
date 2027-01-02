//! Fechas y trimestres, sin dependencias: lo justo para los plazos y los periodos de los modelos.
use std::fmt;

/// Un día del calendario (siempre válido).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fecha {
    anio: i32,
    mes: u8,
    dia: u8,
}

fn bisiesto(a: i32) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

fn dias_del_mes(a: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if bisiesto(a) => 29,
        _ => 28,
    }
}

impl Fecha {
    /// `Fecha::new(2026, 4, 10)`; `None` si ese día no existe.
    pub fn new(anio: i32, mes: u32, dia: u32) -> Option<Fecha> {
        if !(1..=12).contains(&mes) || dia < 1 || dia > dias_del_mes(anio, mes as u8) as u32 {
            return None;
        }
        Some(Fecha { anio, mes: mes as u8, dia: dia as u8 })
    }

    /// Como en `Fecha::new`, para constantes y pruebas: si el día no existe, falla.
    #[track_caller]
    pub fn ymd(anio: i32, mes: u32, dia: u32) -> Fecha {
        Fecha::new(anio, mes, dia).unwrap_or_else(|| panic!("el {dia}/{mes}/{anio} no existe"))
    }

    /// De «AAAA-MM-DD» (lo que venga después de los diez primeros caracteres se ignora: «2026-04-10T10:03:00»).
    pub fn parse(s: &str) -> Option<Fecha> {
        let b = s.get(..10)?.as_bytes();
        if b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let n = |r: std::ops::Range<usize>| -> Option<u32> {
            let t = std::str::from_utf8(&b[r]).ok()?;
            t.bytes().all(|c| c.is_ascii_digit()).then(|| t.parse().ok()).flatten()
        };
        Fecha::new(n(0..4)? as i32, n(5..7)?, n(8..10)?)
    }

    pub fn anio(self) -> i32 {
        self.anio
    }
    pub fn mes(self) -> u32 {
        self.mes as u32
    }
    pub fn dia(self) -> u32 {
        self.dia as u32
    }
    pub fn trimestre(self) -> Trimestre {
        Trimestre::de_mes(self.mes as u32)
    }

    /// Días desde el 1 de enero de 1970 (algoritmo de Howard Hinnant).
    fn dias(self) -> i64 {
        let (y, m, d) = (self.anio as i64 - i64::from(self.mes <= 2), self.mes as i64, self.dia as i64);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn de_dias(z: i64) -> Fecha {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        Fecha { anio: y as i32, mes: m as u8, dia: d as u8 }
    }

    /// Días de `self` a `otra` (`otra − self`).
    pub fn dias_hasta(self, otra: Fecha) -> i64 {
        otra.dias() - self.dias()
    }

    pub fn mas_dias(self, n: i64) -> Fecha {
        Fecha::de_dias(self.dias() + n)
    }

    /// ¿Sábado o domingo?
    pub fn es_fin_de_semana(self) -> bool {
        // El 1-1-1970 fue jueves.
        matches!((self.dias() + 4).rem_euclid(7), 0 | 6)
    }

    /// Si cae en sábado o domingo, el lunes siguiente (como los plazos de Hacienda).
    pub fn habil(self) -> Fecha {
        let mut f = self;
        while f.es_fin_de_semana() {
            f = f.mas_dias(1);
        }
        f
    }

    /// El último día de un mes.
    pub fn fin_de_mes(anio: i32, mes: u32) -> Fecha {
        Fecha { anio, mes: mes as u8, dia: dias_del_mes(anio, mes as u8) }
    }
}

impl fmt::Display for Fecha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.anio, self.mes, self.dia)
    }
}
impl fmt::Debug for Fecha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// Un trimestre natural: 1T (enero–marzo) … 4T (octubre–diciembre).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Trimestre {
    T1,
    T2,
    T3,
    T4,
}

impl Trimestre {
    pub const TODOS: [Trimestre; 4] = [Trimestre::T1, Trimestre::T2, Trimestre::T3, Trimestre::T4];

    /// De 1 a 4.
    pub fn de_numero(n: u32) -> Option<Trimestre> {
        Trimestre::TODOS.get(n.checked_sub(1)? as usize).copied()
    }
    pub fn de_mes(mes: u32) -> Trimestre {
        Trimestre::TODOS[((mes.clamp(1, 12) - 1) / 3) as usize]
    }
    pub fn numero(self) -> u32 {
        self as u32 + 1
    }
    /// Del 1 de enero al 31 de marzo, etc.
    pub fn periodo(self, anio: i32) -> (Fecha, Fecha) {
        let m = self.numero() * 3;
        (Fecha { anio, mes: (m - 2) as u8, dia: 1 }, Fecha::fin_de_mes(anio, m))
    }
    /// El trimestre de antes: (2026, 1T) → (2025, 4T).
    pub fn anterior(self, anio: i32) -> (i32, Trimestre) {
        match self {
            Trimestre::T1 => (anio - 1, Trimestre::T4),
            t => (anio, Trimestre::TODOS[t as usize - 1]),
        }
    }
    /// Los trimestres de antes de este, en el mismo año.
    pub fn previos(self) -> impl Iterator<Item = Trimestre> {
        Trimestre::TODOS.into_iter().take(self as usize)
    }
}

impl fmt::Display for Trimestre {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T", self.numero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas() {
        let f = Fecha::ymd(2026, 2, 28);
        assert_eq!(f.mas_dias(1).to_string(), "2026-03-01");
        assert_eq!(Fecha::ymd(2024, 2, 28).mas_dias(1).to_string(), "2024-02-29");
        assert_eq!(Fecha::ymd(2026, 1, 1).dias_hasta(Fecha::ymd(2027, 1, 1)), 365);
        assert_eq!(Fecha::parse("2026-04-10T10:03:00"), Fecha::new(2026, 4, 10));
        assert_eq!(Fecha::parse("2026-13-10"), None);
        assert_eq!(Fecha::parse("2026-02-30"), None);
        assert_eq!(Fecha::parse("19/10/2026"), None);
        assert_eq!(Fecha::parse(""), None);
    }

    /// Como `plazos_trimestres` de gesshtor: 20 de julio de 2025 fue domingo; 30 de enero de 2027, sábado; 28 de febrero
    /// de 2026, sábado.
    #[test]
    fn fines_de_semana() {
        assert_eq!(Fecha::ymd(2025, 7, 20).habil().to_string(), "2025-07-21");
        assert_eq!(Fecha::ymd(2027, 1, 30).habil().to_string(), "2027-02-01");
        assert_eq!(Fecha::fin_de_mes(2026, 2).habil().to_string(), "2026-03-02");
        assert_eq!(Fecha::ymd(2026, 4, 20).habil().to_string(), "2026-04-20");
    }

    #[test]
    fn trimestres() {
        assert_eq!(Trimestre::T1.anterior(2026), (2025, Trimestre::T4));
        assert_eq!(Trimestre::T3.anterior(2026), (2026, Trimestre::T2));
        assert_eq!(Trimestre::T2.periodo(2026), (Fecha::ymd(2026, 4, 1), Fecha::ymd(2026, 6, 30)));
        assert_eq!(Trimestre::T4.periodo(2026).1, Fecha::ymd(2026, 12, 31));
        assert_eq!(Fecha::ymd(2026, 11, 3).trimestre(), Trimestre::T4);
        assert_eq!(Trimestre::T3.previos().collect::<Vec<_>>(), [Trimestre::T1, Trimestre::T2]);
        assert_eq!(Trimestre::de_numero(0), None);
        assert_eq!(Trimestre::de_numero(5), None);
    }
}
