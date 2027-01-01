//! Los impuestos de gesshtor: los datos de un autónomo o un asalariado y todo lo de Hacienda, sin pantallas.
//!
//! - `dominio`: los datos de una persona (facturas, gastos, nóminas, lo traído de Hacienda y la Seguridad Social),
//!   su carpeta y cómo se escriben importes y fechas. Las facturas y los gastos, con lo que se calcula con ellos
//!   (totales, parte deducible, amortizaciones), en `dominio::factura` y `dominio::gasto`.
//! - `hacienda`: los modelos (303, 130, 390, la Renta), leer sus PDF, el IRPF de la actividad y de un sueldo, las
//!   reglas del ahorro, los plazos y preguntar a Hacienda lo presentado (solo consulta, con tu certificado).
//! - `red`: el certificado y la conexión HTTPS (solo con los dominios de Hacienda y la Seguridad Social).
//!
//! Lo orientativo sigue siéndolo: no es asesoramiento fiscal (ver el README de gesshtor).
//!
//! Features: `pruebas`, ayudas para las pruebas de quien lo usa (`red::certificado::Certificado::de_prueba`).
// El `Error` de lo que no se entiende lleva todo su informe (`dominio::fallo`): es grande a propósito, y solo se crea
// cuando algo falla.
#![allow(clippy::result_large_err)]
pub mod dominio;
pub mod hacienda;
pub mod red;

/// La versión y el commit de gesshtor del que sale («0.1.0 · 1a2b3c4d5e6f», «-sucio» si había cambios sin commit):
/// lo pone `build.rs`. Va en lo que se guarda (`dominio::fuente`) y en los informes de fallos.
pub const VERSION: &str = concat!(env!("GESSHTOR_VERSION"), " · ", env!("GESSHTOR_COMMIT"));
