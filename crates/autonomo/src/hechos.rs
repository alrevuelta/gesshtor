//! Lo que pasa en la vida de un autónomo y cuenta para los impuestos: facturas emitidas y gastos pagados.
use crate::categorias::{Categoria, Dieta, Origen, Tabla};
use crate::eur::{Eur, Pct};
use crate::fecha::Fecha;
use crate::iva::Iva;

/// Un país, por su código ISO de dos letras (ES, FR, US…).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Pais([u8; 2]);

impl Pais {
    pub const ES: Pais = Pais(*b"ES");

    pub fn new(codigo: &str) -> Option<Pais> {
        let b = codigo.trim().as_bytes();
        (b.len() == 2 && b.iter().all(u8::is_ascii_alphabetic)).then(|| Pais([b[0].to_ascii_uppercase(), b[1].to_ascii_uppercase()]))
    }
    pub fn codigo(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("??")
    }
    /// ¿Es miembro de la UE? (España incluida; el IVA de Canarias, Ceuta y Melilla es otra cosa: ver `Operacion::Fuera`.)
    pub fn en_la_ue(&self) -> bool {
        const UE: [&str; 27] = ["AT", "BE", "BG", "HR", "CY", "CZ", "DK", "EE", "FI", "FR", "DE", "GR", "HU", "IE", "IT", "LV", "LT", "LU", "MT", "NL", "PL", "PT", "RO", "SK", "SI", "ES", "SE"];
        UE.contains(&self.codigo())
    }
}

impl std::fmt::Display for Pais {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.codigo())
    }
}

/// Quién te paga una factura.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cliente {
    pub nombre: String,
    /// NIF, o el número de IVA comunitario si es de la UE (para el 347 y el 349).
    pub nif: String,
    pub pais: Option<Pais>,
}

/// Qué tipo de operación es una factura para el IVA. Lo elige quien factura (un particular de la UE es `Nacional`;
/// Canarias, Ceuta y Melilla son `Fuera`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Operacion {
    /// Con IVA: cliente en España o particular de la UE.
    #[default]
    Nacional,
    /// Sin IVA: empresa de otro país de la UE (inversión del sujeto pasivo).
    Ue,
    /// Sin IVA: cliente de fuera de la UE, Canarias, Ceuta o Melilla (no sujeta por reglas de localización).
    Fuera,
    /// Exenta de IVA (art. 20 LIVA: sanidad, enseñanza…).
    Exenta,
    /// Sin decidir qué operación es: cuenta como ingreso del IRPF, pero no va al 303 ni al 390 («no se sabe») y el 303
    /// lo avisa (`Aviso::OperacionSinClasificar`).
    SinClasificar,
}

impl Operacion {
    /// De la clave de gesshtor: nacional | ue | extra | exenta.
    pub fn de_clave(c: &str) -> Option<Operacion> {
        match c {
            "nacional" => Some(Operacion::Nacional),
            "ue" => Some(Operacion::Ue),
            "extra" => Some(Operacion::Fuera),
            "exenta" => Some(Operacion::Exenta),
            "" => Some(Operacion::SinClasificar),
            _ => None,
        }
    }
    pub fn clave(self) -> &'static str {
        match self {
            Operacion::Nacional => "nacional",
            Operacion::Ue => "ue",
            Operacion::Fuera => "extra",
            Operacion::Exenta => "exenta",
            Operacion::SinClasificar => "",
        }
    }
}

/// Una línea de una factura: su base y su IVA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linea {
    pub concepto: String,
    pub base: Eur,
    /// Solo cuenta en las operaciones nacionales.
    pub iva: Iva,
}

impl Linea {
    /// `cantidad × precio`, redondeado al céntimo.
    pub fn de(concepto: &str, cantidad: f64, precio: f64, iva: Iva) -> Linea {
        Linea { concepto: concepto.into(), base: Eur::de_f64(cantidad * precio), iva }
    }
}

/// La factura que rectifica una rectificativa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rectifica {
    pub numero: String,
    pub fecha: Fecha,
}

/// Una factura emitida (las borradores y las de prueba no cuentan para los impuestos: no se pasan).
#[derive(Clone, Debug)]
pub struct Factura {
    /// Para saber de dónde sale cada casilla.
    pub id: String,
    pub numero: String,
    pub fecha: Fecha,
    /// Si la operación es de otra fecha (devengo); si no, `None`.
    pub fecha_operacion: Option<Fecha>,
    pub cliente: Cliente,
    pub operacion: Operacion,
    pub lineas: Vec<Linea>,
    /// Retención de IRPF que pone la factura.
    pub retencion: Pct,
    /// Si es rectificativa, la factura que rectifica.
    pub rectifica: Option<Rectifica>,
}

/// Una base y su cuota, de un tipo de IVA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrupoIva {
    pub iva: Iva,
    pub base: Eur,
    pub cuota: Eur,
}

#[derive(Clone, Debug, Default)]
pub struct Totales {
    /// Bases y cuotas por tipo de IVA, de mayor a menor tipo.
    pub desglose: Vec<GrupoIva>,
    pub base: Eur,
    pub cuota: Eur,
    pub retencion: Eur,
    /// Importe de la factura (base + IVA): no resta la retención.
    pub importe_total: Eur,
    /// Lo que paga el cliente (importe − retención).
    pub total: Eur,
}

impl Factura {
    /// Fecha que cuenta para los impuestos: la de la operación si la hay.
    pub fn devengo(&self) -> Fecha {
        self.fecha_operacion.unwrap_or(self.fecha)
    }

    pub fn totales(&self) -> Totales {
        let mut grupos: Vec<GrupoIva> = Vec::new();
        let mut base = Eur::CERO;
        for l in &self.lineas {
            let iva = if self.operacion == Operacion::Nacional { l.iva } else { Iva::Cero };
            match grupos.iter_mut().find(|g| g.iva.pct() == iva.pct()) {
                Some(g) => g.base += l.base,
                None => grupos.push(GrupoIva { iva, base: l.base, cuota: Eur::CERO }),
            }
            base += l.base;
        }
        let mut cuota = Eur::CERO;
        for g in &mut grupos {
            g.cuota = g.base.por(g.iva.pct());
            cuota += g.cuota;
        }
        grupos.sort_by_key(|g| std::cmp::Reverse(g.iva.pct()));
        let retencion = base.por(self.retencion);
        let importe_total = base + cuota;
        Totales { desglose: grupos, base, cuota, retencion, importe_total, total: importe_total - retencion }
    }
}

/// Un gasto pagado.
#[derive(Clone, Debug)]
pub struct Gasto {
    /// Para saber de dónde sale cada casilla.
    pub id: String,
    pub proveedor: String,
    /// NIF del proveedor (para el 347).
    pub nif: String,
    pub concepto: String,
    pub categoria: Categoria,
    pub origen: Origen,
    pub base: Eur,
    pub iva: Iva,
    /// Cuota de IVA de la factura (`None`: se calcula con base × tipo).
    pub cuota: Option<Eur>,
    /// % del IVA que se deduce (`None`: el de la categoría).
    pub p_iva: Option<Pct>,
    /// % del gasto que cuenta en el IRPF (`None`: el de la categoría).
    pub p_irpf: Option<Pct>,
    /// Los % de una vivienda puestos a mano.
    pub p_manual: bool,
    pub dieta: Dieta,
    /// Tabla de amortización (`None`: la de la categoría).
    pub amort: Option<Tabla>,
    pub fecha: Fecha,
    /// Factura española cuyo IVA no te puedes deducir (tique sin tu NIF…).
    pub iva_no_deducible: bool,
    /// Un recibo de la Seguridad Social: cuenta entero y no se repite con una cuota apuntada a mano ese mes.
    pub recibo: bool,
}

impl Gasto {
    /// Un gasto con todo por defecto: de España, con el IVA y los % de su categoría.
    pub fn nuevo(id: &str, fecha: Fecha, categoria: Categoria, base: Eur) -> Gasto {
        let c = categoria.datos();
        Gasto {
            id: id.into(),
            proveedor: String::new(),
            nif: String::new(),
            concepto: String::new(),
            categoria,
            origen: c.origen,
            base,
            iva: c.iva,
            cuota: None,
            p_iva: None,
            p_irpf: None,
            p_manual: false,
            dieta: Dieta::default(),
            amort: None,
            fecha,
            iva_no_deducible: false,
            recibo: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;

    /// Como `totales` de gesshtor: 2 × 100 al 21 % y 1 × 50 al 10 %, con el 15 % de retención.
    #[test]
    fn totales() {
        let f = Factura {
            id: "f".into(),
            numero: "1".into(),
            fecha: Fecha::ymd(2026, 1, 1),
            fecha_operacion: None,
            cliente: Cliente::default(),
            operacion: Operacion::Nacional,
            lineas: vec![Linea::de("a", 2.0, 100.0, Iva::General), Linea::de("b", 1.0, 50.0, Iva::Reducido)],
            retencion: 15.pct(),
            rectifica: None,
        };
        let t = f.totales();
        assert_eq!((t.base, t.cuota, t.retencion, t.total), (Eur::from(250), Eur::from(47), Eur::de_f64(37.5), Eur::de_f64(259.5)));
        assert_eq!(t.desglose[0].iva, Iva::General);
    }

    #[test]
    fn paises() {
        assert!(Pais::new("fr").unwrap().en_la_ue());
        assert!(!Pais::new("US").unwrap().en_la_ue());
        assert!(Pais::new("ESP").is_none() && Pais::new("1A").is_none());
    }
}
