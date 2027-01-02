//! Lo que puede salir mal al anotar algo con los verbos de un ejercicio. Los verbos no fallan a mitad de la cadena: guardan
//! el error y lo dan al leer un resultado (`Ejercicio::modelo_130`…) o al cerrar (`Ejercicio::termina`).
use crate::eur::Eur;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Ese día no existe (el 31 de abril, el 30 de febrero…).
    FechaInexistente { anio: i32, mes: u32, dia: u32 },
    /// La fecha es de otro año que el del ejercicio.
    FechaDeOtroAnio { esperado: i32, recibido: i32 },
    /// Antes de 2020 no hay reglas.
    AnioNoSoportado(i32),
    /// Un importe que tiene que ser positivo (para devolver dinero hay rectificativas, que aún no se admiten).
    ImporteNoPositivo(Eur),
    /// La retención tiene que ser más de 0 % y como mucho 100 %: sin retención, `.sin_retencion()`.
    RetencionInvalida,
    /// Un cliente de España se factura con `a_particular` o `a_empresa`.
    ClienteDeEspana,
    /// Una factura sin ninguna línea, o un mes que no existe.
    Vacio(&'static str),
    /// El rango de meses está al revés.
    MesesAlReves,
    /// Un porcentaje de más del 100 %.
    PorcentajeInvalido,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::FechaInexistente { anio, mes, dia } => write!(f, "el {dia}/{mes}/{anio} no existe"),
            Error::FechaDeOtroAnio { esperado, recibido } => write!(f, "la fecha es de {recibido} y el ejercicio es {esperado}"),
            Error::AnioNoSoportado(a) => write!(f, "no hay reglas de {a}: se admiten los ejercicios desde 2020"),
            Error::ImporteNoPositivo(e) => write!(f, "el importe tiene que ser positivo y es {e}"),
            Error::RetencionInvalida => f.write_str("la retención tiene que ser de más de 0 % y como mucho 100 %; sin retención, `.sin_retencion()`"),
            Error::ClienteDeEspana => f.write_str("un cliente de España se factura con `a_particular` o `a_empresa`"),
            Error::Vacio(que) => write!(f, "falta {que}"),
            Error::MesesAlReves => f.write_str("el primer mes es posterior al último"),
            Error::PorcentajeInvalido => f.write_str("un porcentaje no puede pasar del 100 %"),
        }
    }
}

impl std::error::Error for Error {}

/// Todos los errores que se acumularon en un ejercicio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errores(pub Vec<Error>);

impl fmt::Display for Errores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v: Vec<String> = self.0.iter().map(|e| e.to_string()).collect();
        f.write_str(&v.join("; "))
    }
}

impl std::error::Error for Errores {}
