//! Las casillas de un modelo: número → valor. Los importes, en euros; los tipos y porcentajes (la 02 del 303 es un 4,00),
//! con sus dos decimales, como salen en el modelo.
use crate::eur::Eur;
use std::collections::BTreeMap;

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Casillas(BTreeMap<u32, Eur>);

impl Casillas {
    pub fn new() -> Casillas {
        Casillas::default()
    }
    /// El valor de una casilla; 0 si no está.
    pub fn v(&self, n: u32) -> Eur {
        self.0.get(&n).copied().unwrap_or(Eur::CERO)
    }
    pub fn get(&self, n: u32) -> Option<Eur> {
        self.0.get(&n).copied()
    }
    pub fn contiene(&self, n: u32) -> bool {
        self.0.contains_key(&n)
    }
    pub fn pon(&mut self, n: u32, v: Eur) {
        self.0.insert(n, v);
    }
    /// Suma a una casilla (la crea si no está).
    pub fn suma(&mut self, n: u32, v: Eur) {
        *self.0.entry(n).or_insert(Eur::CERO) += v;
    }
    pub fn iter(&self) -> impl Iterator<Item = (u32, Eur)> + '_ {
        self.0.iter().map(|(k, v)| (*k, *v))
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<(u32, Eur)> for Casillas {
    fn from_iter<I: IntoIterator<Item = (u32, Eur)>>(i: I) -> Casillas {
        Casillas(i.into_iter().collect())
    }
}
