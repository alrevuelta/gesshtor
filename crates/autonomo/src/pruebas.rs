//! Ayudas para las pruebas del crate.
use crate::categorias::{Categoria, Origen};
use crate::eur::{Eur, Porcentaje};
use crate::fecha::Fecha;
use crate::hechos::{Cliente, Factura, Gasto, Linea, Operacion};
use crate::iva::Iva;

pub fn fecha(s: &str) -> Fecha {
    Fecha::parse(s).unwrap_or_else(|| panic!("fecha mala: {s}"))
}

/// Una factura emitida de una línea.
pub fn factura(f: &str, operacion: Operacion, precio: i32, iva: i32) -> Factura {
    Factura {
        id: format!("f-{f}"),
        numero: f.into(),
        fecha: fecha(f),
        fecha_operacion: None,
        cliente: Cliente::default(),
        operacion,
        lineas: vec![Linea { concepto: "Servicio".into(), base: Eur::from(precio), iva: Iva::de_pct(iva.pct()) }],
        retencion: 0.pct(),
        rectifica: None,
    }
}

/// Un gasto de «software» con el IVA que se diga.
pub fn gasto(f: &str, origen: Origen, base: i32, iva: i32) -> Gasto {
    Gasto { origen, iva: Iva::de_pct(iva.pct()), ..Gasto::nuevo(&format!("g-{f}"), fecha(f), Categoria::Software, Eur::from(base)) }
}
