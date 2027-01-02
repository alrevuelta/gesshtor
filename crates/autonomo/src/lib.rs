#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
pub mod autonomo;
pub mod casillas;
pub mod categorias;
pub mod ejercicio;
pub mod error;
pub mod eur;
pub mod fecha;
pub mod gasto;
pub mod hechos;
pub mod irpf;
pub mod iva;
pub mod m130;
pub mod m303;
pub mod m347;
pub mod m349;
pub mod m390;
pub mod plazos;
#[cfg(test)]
mod pruebas;
pub mod renta;
pub mod tablas;

pub use autonomo::{Autonomo, CambioCenso, Exento130, Modelo, Negativo, Opciones, Presentado};
pub use casillas::Casillas;
pub use categorias::{Categoria, Dieta, Origen, Tabla};
pub use ejercicio::{DiaDe, Ejercicio, Euros, Mes};
pub use error::{Error, Errores};
pub use eur::{Eur, Pct, Porcentaje};
pub use fecha::{Fecha, Trimestre};
pub use hechos::{Cliente, Factura, Gasto, Linea, Operacion, Pais};
pub use iva::Iva;

/// El primer ejercicio con reglas (como gesshtor).
pub const PRIMER_ANIO: i32 = 2020;

/// Lo que se usa casi siempre: `use autonomo_es::prelude::*;`.
pub mod prelude {
    pub use crate::{Autonomo, Categoria, DiaDe, Dieta, Eur, Euros, Fecha, Iva, Mes, Origen, Pais, Pct, Porcentaje, Tabla, Trimestre};
}
