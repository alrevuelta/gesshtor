//! Dinero en céntimos enteros y porcentajes en centésimas de punto: sin coma flotante, sin errores de 0,01.
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Un importe en euros, en céntimos.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Eur(i64);

impl Eur {
    pub const CERO: Eur = Eur(0);
    pub const fn de_centimos(c: i64) -> Eur {
        Eur(c)
    }
    pub const fn de_euros(e: i64) -> Eur {
        Eur(e * 100)
    }
    pub const fn centimos(self) -> i64 {
        self.0
    }
    /// De un importe en euros con decimales, redondeado al céntimo (la mitad, hacia fuera de cero).
    pub fn de_f64(x: f64) -> Eur {
        if !x.is_finite() {
            return Eur(0);
        }
        Eur((x.signum() * (x.abs() * 100.0 + 1e-7).round()) as i64)
    }
    pub fn a_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }
    pub const fn abs(self) -> Eur {
        Eur(self.0.abs())
    }
    pub const fn es_cero(self) -> bool {
        self.0 == 0
    }
    pub const fn es_negativo(self) -> bool {
        self.0 < 0
    }
    pub const fn es_positivo(self) -> bool {
        self.0 > 0
    }
    /// Este porcentaje del importe, redondeado al céntimo (la mitad, hacia fuera de cero).
    pub fn por(self, p: Pct) -> Eur {
        Eur(divide_redondeando(self.0 as i128 * p.0 as i128, 10_000))
    }
    /// Este importe multiplicado por un número de veces con decimales (una cantidad), redondeado al céntimo.
    pub fn veces(self, n: f64) -> Eur {
        Eur::de_f64(self.a_f64() * n)
    }
}

/// `num / den` redondeado a entero, la mitad hacia fuera de cero.
pub(crate) fn divide_redondeando(num: i128, den: i128) -> i64 {
    let q = (2 * num.abs() + den) / (2 * den);
    (q * num.signum()) as i64
}

impl Add for Eur {
    type Output = Eur;
    fn add(self, o: Eur) -> Eur {
        Eur(self.0 + o.0)
    }
}
impl Sub for Eur {
    type Output = Eur;
    fn sub(self, o: Eur) -> Eur {
        Eur(self.0 - o.0)
    }
}
impl std::ops::Mul<i64> for Eur {
    type Output = Eur;
    fn mul(self, n: i64) -> Eur {
        Eur(self.0 * n)
    }
}
impl Neg for Eur {
    type Output = Eur;
    fn neg(self) -> Eur {
        Eur(-self.0)
    }
}
impl AddAssign for Eur {
    fn add_assign(&mut self, o: Eur) {
        self.0 += o.0;
    }
}
impl SubAssign for Eur {
    fn sub_assign(&mut self, o: Eur) {
        self.0 -= o.0;
    }
}
impl Sum for Eur {
    fn sum<I: Iterator<Item = Eur>>(i: I) -> Eur {
        i.fold(Eur(0), |a, b| a + b)
    }
}
impl<'a> Sum<&'a Eur> for Eur {
    fn sum<I: Iterator<Item = &'a Eur>>(i: I) -> Eur {
        i.fold(Eur(0), |a, b| a + *b)
    }
}
impl From<i32> for Eur {
    /// Euros enteros: `Eur::from(20_000)`.
    fn from(euros: i32) -> Eur {
        Eur::de_euros(euros as i64)
    }
}
impl fmt::Display for Eur {
    /// «1.234,56 €».
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (signo, c) = (if self.0 < 0 { "-" } else { "" }, self.0.unsigned_abs());
        let (ent, cent) = (c / 100, c % 100);
        let mut miles = ent.to_string();
        let mut i = miles.len();
        while i > 3 {
            i -= 3;
            miles.insert(i, '.');
        }
        write!(f, "{signo}{miles},{cent:02} €")
    }
}
impl fmt::Debug for Eur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Eur({self})")
    }
}

/// Un porcentaje, en centésimas de punto (`Pct::de_f64(7.5)` son 750): los hay con decimales (un 7,5 %, el 12,35 % de
/// una vivienda).
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pct(u32);

impl Pct {
    pub const CERO: Pct = Pct(0);
    pub const CIEN: Pct = Pct(10_000);
    pub const fn de_centesimas(c: u32) -> Pct {
        Pct(c)
    }
    pub const fn centesimas(self) -> u32 {
        self.0
    }
    /// De un porcentaje con decimales (`21.0`, `7.5`), redondeado a la centésima; uno negativo o que no es un número, 0.
    pub fn de_f64(x: f64) -> Pct {
        if !x.is_finite() || x < 0.0 {
            return Pct(0);
        }
        Pct((x * 100.0 + 1e-7).round() as u32)
    }
    pub fn a_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }
    pub const fn es_cero(self) -> bool {
        self.0 == 0
    }
}
impl fmt::Display for Pct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_multiple_of(100) {
            write!(f, "{} %", self.0 / 100)
        } else {
            write!(f, "{},{:02} %", self.0 / 100, self.0 % 100)
        }
    }
}
impl fmt::Debug for Pct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pct({self})")
    }
}

/// `21.pct()`, `7.5.pct()`: un porcentaje no se confunde con euros.
pub trait Porcentaje {
    fn pct(self) -> Pct;
}
impl Porcentaje for i32 {
    fn pct(self) -> Pct {
        Pct::de_f64(self as f64)
    }
}
impl Porcentaje for u32 {
    fn pct(self) -> Pct {
        Pct::de_f64(self as f64)
    }
}
impl Porcentaje for f64 {
    fn pct(self) -> Pct {
        Pct::de_f64(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redondeo_como_r2() {
        // la mitad, hacia fuera de cero, y simétrico en negativos
        assert_eq!(Eur::from(1).por(Pct::de_f64(0.5)), Eur::de_centimos(1)); // 0,005 → 0,01
        assert_eq!(Eur::from(-1).por(Pct::de_f64(0.5)), Eur::de_centimos(-1));
        assert_eq!(Eur::de_centimos(1_050).por(21.pct()), Eur::de_centimos(221)); // 10,50 × 21 % = 2,205 → 2,21
        assert_eq!(Eur::from(1000).por(21.pct()), Eur::from(210));
        assert_eq!(Eur::de_f64(0.285), Eur::de_centimos(29));
        assert_eq!(Eur::de_f64(-0.285), Eur::de_centimos(-29));
        assert_eq!(Eur::de_f64(f64::NAN), Eur::CERO);
    }

    #[test]
    fn se_escribe_a_la_espanola() {
        assert_eq!(Eur::de_centimos(123_456).to_string(), "1.234,56 €");
        assert_eq!(Eur::de_centimos(-5).to_string(), "-0,05 €");
        assert_eq!(7.5.pct().to_string(), "7,50 %");
        assert_eq!(21.pct().to_string(), "21 %");
    }
}
