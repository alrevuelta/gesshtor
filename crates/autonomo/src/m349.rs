//! Modelo 349 · declaración recapitulativa de operaciones intracomunitarias: lo que vendes a empresas de la UE y lo que les
//! compras, por periodo.
//!
//! Aquí va el **contenido** (con quién y cuánto) para copiarlo a la sede de la AEAT; el crate no presenta nada. Las reglas y sus
//! fuentes están en `docs/347-349.md` (§2); aquí solo se aplican las marcadas allí como VERIFICADO:
//!
//! * **Qué cuenta**: las facturas de operación `Ue` (empresas con NIF-IVA de otro Estado miembro; un particular de la UE es
//!   `Nacional`) por su fecha de devengo, y los gastos de origen `Ue`. Una línea por empresa y sentido, con la **base imponible
//!   sin IVA** de todas sus operaciones del periodo.
//! * **Clave**: depende de si es un bien o un servicio y el crate no lo sabe (`Linea` no lo dice), así que no la elige: da las
//!   **claves posibles** (`Sentido::claves_posibles`): si vendes, `E` (entregas de bienes) o `S` (prestaciones de servicios); si
//!   compras, `A` (bienes) o `I` (servicios con inversión del sujeto pasivo).
//! * **Periodicidad** (RIVA art. 81.2): trimestral solo si ni el trimestre ni cada uno de los cuatro anteriores pasan de 50.000 €
//!   de entregas y servicios que vendes (lo que compras no cuenta); si no, mensual. Lo que el texto no resuelve
//!   (`Periodicidad349::NoSe`: pasarse en el tercer mes) no se decide. El anual ya no existe (desde el 1-3-2020). Supone tres
//!   cosas no verificadas, que hay que saber: ver `SUPUESTOS_PERIODICIDAD`.
//!
//! **Periodo de cada operación**: su fecha de devengo (la de la operación si la hay, si no la de la factura; la del gasto). Para los
//! servicios prestados (clave S) la regla de devengo no está verificada: es una aproximación.
//!
//! No se sabe (y no se da): los servicios exentos en el país del cliente (quedan fuera del 349) ni si un cliente sin NIF-IVA debe
//! ir; las rectificaciones de periodos anteriores; las triangulares y las ventas en consigna (claves T, M, H, R, D, C).
use crate::autonomo::Autonomo;
use crate::categorias::Origen;
use crate::ejercicio::Mes;
use crate::eur::Eur;
use crate::fecha::{Fecha, Trimestre};
use crate::hechos::{Operacion, Pais};
use std::collections::{BTreeMap, BTreeSet};

/// Hacia dónde va la operación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sentido {
    /// Vendes (o prestas un servicio) a una empresa de la UE.
    Vendes,
    /// Compras a una empresa de la UE.
    Compras,
}

impl Sentido {
    /// Las claves del 349 que le caben: las dos son de la misma operación; cuál toca depende de si es un bien o un servicio.
    pub fn claves_posibles(self) -> [Clave349; 2] {
        match self {
            Sentido::Vendes => [Clave349::E, Clave349::S],
            Sentido::Compras => [Clave349::A, Clave349::I],
        }
    }
}

/// Las claves de operación del 349 que puede usar un autónomo (las otras, T, M, H, R, D y C, son de triangulares, consigna y
/// regímenes que este crate no contempla).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clave349 {
    /// Entregas intracomunitarias de bienes exentas (a una empresa con NIF-IVA).
    E,
    /// Adquisiciones intracomunitarias de bienes sujetas.
    A,
    /// Prestaciones intracomunitarias de servicios (tú eres el prestador; el cliente, el sujeto pasivo).
    S,
    /// Adquisiciones intracomunitarias de servicios (tú eres el destinatario y el sujeto pasivo).
    I,
}

impl Clave349 {
    pub fn letra(self) -> char {
        match self {
            Clave349::E => 'E',
            Clave349::A => 'A',
            Clave349::S => 'S',
            Clave349::I => 'I',
        }
    }
}

/// De qué periodo es la declaración.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Periodo349 {
    /// Un mes natural.
    Mes(Mes),
    Trimestre(Trimestre),
}

impl From<Trimestre> for Periodo349 {
    fn from(q: Trimestre) -> Periodo349 {
        Periodo349::Trimestre(q)
    }
}

impl Periodo349 {
    /// Primer y último día.
    pub fn fechas(self, anio: i32) -> (Fecha, Fecha) {
        match self {
            Periodo349::Mes(m) => (Fecha::ymd(anio, m.numero(), 1), Fecha::fin_de_mes(anio, m.numero())),
            Periodo349::Trimestre(q) => q.periodo(anio),
        }
    }
}

/// Lo que se presenta: cada mes o cada trimestre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Periodicidad349 {
    Trimestral,
    Mensual,
    /// El texto no lo resuelve (la superación del límite en el tercer mes del trimestre).
    NoSe,
}

/// Hasta esto (sin IVA) de entregas y servicios que vendes en un trimestre y en los cuatro anteriores se presenta cada trimestre.
pub const UMBRAL_TRIMESTRAL: Eur = Eur::de_centimos(5_000_000);

/// Lo que `periodicidad_349` da por bueno sin que el informe (`docs/347-349.md` §2.2) lo tenga verificado. Para enseñarlo junto al
/// resultado.
pub const SUPUESTOS_PERIODICIDAD: [&str; 3] = [
    "«En cada uno de los cuatro trimestres anteriores» se lee como que ninguno pasa de 50.000 €, no que suman más de 50.000 €.",
    "Lo que falta de historia (antes del alta, o sin datos apuntados) cuenta como 0 € de ventas: para quien lleva menos de cuatro trimestres no hay norma.",
    "Se vuelve a trimestral en cuanto los cuatro trimestres anteriores y el actual no pasan: no hay regla expresa de permanencia en mensual.",
];

/// Una operación con una empresa de la UE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operacion349 {
    /// La id de la factura o del gasto.
    pub id: String,
    pub fecha: Fecha,
    pub sentido: Sentido,
    /// El NIF-IVA comunitario de la otra parte (lo apuntado; vacío si no se apuntó).
    pub nif: String,
    pub nombre: String,
    pub pais: Option<Pais>,
    /// La base imponible (sin IVA).
    pub base: Eur,
}

/// Lo que se declara de una empresa de la UE en un periodo: una línea del 349.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operador349 {
    pub nif: String,
    pub nombre: String,
    pub pais: Option<Pais>,
    pub sentido: Sentido,
    /// La base imponible de todas sus operaciones del periodo.
    pub base: Eur,
    /// Las operaciones que la suman.
    pub operaciones: Vec<Operacion349>,
}

impl Operador349 {
    /// Las claves que le caben (ver `Sentido::claves_posibles`).
    pub fn claves_posibles(&self) -> [Clave349; 2] {
        self.sentido.claves_posibles()
    }
}

/// Lo que hay que declarar en el 349 de un periodo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modelo349 {
    pub anio: i32,
    pub periodo: Periodo349,
    /// Una línea por empresa y sentido, por orden de NIF.
    pub operadores: Vec<Operador349>,
    /// Operaciones sin NIF comunitario de la otra parte: no se pueden declarar hasta apuntarlo.
    pub sin_nif: Vec<Operacion349>,
}

impl Modelo349 {
    /// ¿Hay algo que declarar en el periodo?
    pub fn toca(&self) -> bool {
        !self.operadores.is_empty() || !self.sin_nif.is_empty()
    }
}

impl Autonomo {
    /// Las operaciones con empresas de la UE entre dos fechas (ambas incluidas), por orden de fecha.
    pub fn operaciones_349(&self, desde: Fecha, hasta: Fecha) -> Vec<Operacion349> {
        let ventas = self.facturas.iter().filter(|f| f.operacion == Operacion::Ue && (desde..=hasta).contains(&f.devengo())).map(|f| Operacion349 {
            id: f.id.clone(),
            fecha: f.devengo(),
            sentido: Sentido::Vendes,
            nif: f.cliente.nif.to_uppercase(),
            nombre: f.cliente.nombre.clone(),
            pais: f.cliente.pais,
            base: f.totales().base,
        });
        let compras = self.gastos.iter().filter(|g| !g.recibo && g.origen == Origen::Ue && (desde..=hasta).contains(&g.fecha)).map(|g| Operacion349 {
            id: g.id.clone(),
            fecha: g.fecha,
            sentido: Sentido::Compras,
            nif: g.nif.to_uppercase(),
            nombre: g.proveedor.clone(),
            pais: None,
            base: self.calcula_gasto(g).base,
        });
        let mut v: Vec<Operacion349> = ventas.chain(compras).collect();
        v.sort_by(|a, b| (a.fecha, &a.id).cmp(&(b.fecha, &b.id)));
        v
    }

    /// Los trimestres de un año en que hubo alguna operación con la UE: en los que toca el 349.
    pub fn trimestres_349(&self, anio: i32) -> BTreeSet<Trimestre> {
        self.operaciones_349(Fecha::ymd(anio, 1, 1), Fecha::ymd(anio, 12, 31)).into_iter().map(|o| o.fecha.trimestre()).collect()
    }

    /// Lo que vendes a empresas de la UE (base sin IVA) entre dos fechas: lo que cuenta para los 50.000 €.
    fn ventas_349(&self, desde: Fecha, hasta: Fecha) -> Eur {
        self.operaciones_349(desde, hasta).iter().filter(|o| o.sentido == Sentido::Vendes).map(|o| o.base).sum()
    }

    /// Si el 349 de un trimestre se presenta por trimestres o por meses. Lleva tres supuestos no verificados: ver
    /// `SUPUESTOS_PERIODICIDAD` (el segundo, el de la historia que falta, es el que más puede pesar a quien acaba de darse de alta).
    pub fn periodicidad_349(&self, anio: i32, q: Trimestre) -> Periodicidad349 {
        let (mut y, mut t) = (anio, q);
        for _ in 0..4 {
            (y, t) = t.anterior(y);
            let (desde, hasta) = t.periodo(y);
            if self.ventas_349(desde, hasta) > UMBRAL_TRIMESTRAL {
                return Periodicidad349::Mensual;
            }
        }
        // Dentro del trimestre: si al acabar el primer o el segundo mes se pasa, es mensual; si se pasa en el tercero, el texto no dice.
        let (desde, _) = q.periodo(anio);
        let acumulado = |meses_mas: u32| self.ventas_349(desde, Fecha::fin_de_mes(anio, desde.mes() + meses_mas));
        if acumulado(0) > UMBRAL_TRIMESTRAL || acumulado(1) > UMBRAL_TRIMESTRAL {
            Periodicidad349::Mensual
        } else if acumulado(2) > UMBRAL_TRIMESTRAL {
            Periodicidad349::NoSe
        } else {
            Periodicidad349::Trimestral
        }
    }

    /// El 349 de un periodo (un trimestre o un mes): una línea por empresa y sentido, con la base de todas sus operaciones.
    pub fn modelo_349(&self, anio: i32, periodo: impl Into<Periodo349>) -> Modelo349 {
        let periodo = periodo.into();
        let (desde, hasta) = periodo.fechas(anio);
        let mut operadores: BTreeMap<(String, Sentido), Operador349> = BTreeMap::new();
        let mut sin_nif = Vec::new();
        for o in self.operaciones_349(desde, hasta) {
            if o.nif.is_empty() {
                sin_nif.push(o);
                continue;
            }
            let x = operadores.entry((o.nif.clone(), o.sentido)).or_insert_with(|| Operador349 { nif: o.nif.clone(), nombre: o.nombre.clone(), pais: o.pais, sentido: o.sentido, base: Eur::CERO, operaciones: vec![] });
            x.base += o.base;
            if x.nombre.is_empty() {
                x.nombre = o.nombre.clone();
            }
            x.pais = x.pais.or(o.pais);
            x.operaciones.push(o);
        }
        Modelo349 { anio, periodo, operadores: operadores.into_values().collect(), sin_nif }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hechos::{Factura, Gasto};
    use crate::pruebas::{factura, gasto};

    fn con_cliente(mut f: Factura, nif: &str) -> Factura {
        f.cliente.nif = nif.into();
        f
    }

    #[test]
    fn operaciones_con_la_ue() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Ue, 1000, 21), "FR12345678901"));
        a.agrega_factura(factura("2026-02-11", Operacion::Nacional, 5000, 21));
        a.agrega_factura(factura("2026-03-11", Operacion::Fuera, 5000, 21));
        a.agrega_gasto(Gasto { nif: "IE1".into(), ..gasto("2026-08-05", Origen::Ue, 200, 21) });
        a.agrega_gasto(gasto("2026-08-06", Origen::Fuera, 200, 21));
        // Los recibos de la Seguridad Social no cuentan, ni aunque vengan con origen UE.
        a.agrega_gasto(Gasto { recibo: true, ..gasto("2026-08-07", Origen::Ue, 200, 21) });
        let v = a.operaciones_349(Fecha::ymd(2026, 1, 1), Fecha::ymd(2026, 12, 31));
        assert_eq!(v.iter().map(|o| (o.sentido, o.base)).collect::<Vec<_>>(), [(Sentido::Vendes, Eur::from(1000)), (Sentido::Compras, Eur::from(200))]);
        assert_eq!(v[0].nif, "FR12345678901");
        assert_eq!(a.trimestres_349(2026), BTreeSet::from([Trimestre::T1, Trimestre::T3]));
        assert!(a.trimestres_349(2025).is_empty());
    }

    /// Una línea por empresa y sentido, sumando sus operaciones; lo que no lleva NIF comunitario va aparte.
    #[test]
    fn un_trimestre_por_empresas() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-01-10", Operacion::Ue, 1000, 0), "fr1"));
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Ue, 500, 0), "FR1"));
        a.agrega_factura(con_cliente(factura("2026-03-10", Operacion::Ue, 300, 0), "DE2"));
        a.agrega_factura(factura("2026-03-11", Operacion::Ue, 100, 0));
        a.agrega_factura(con_cliente(factura("2026-04-10", Operacion::Ue, 700, 0), "FR1"));
        a.agrega_gasto(Gasto { nif: "FR1".into(), ..gasto("2026-03-05", Origen::Ue, 40, 0) });
        let m = a.modelo_349(2026, Trimestre::T1);
        assert_eq!(m.operadores.iter().map(|o| (o.nif.as_str(), o.sentido, o.base, o.operaciones.len())).collect::<Vec<_>>(), [("DE2", Sentido::Vendes, Eur::from(300), 1), ("FR1", Sentido::Vendes, Eur::from(1500), 2), ("FR1", Sentido::Compras, Eur::from(40), 1)]);
        assert_eq!(m.sin_nif.len(), 1);
        assert_eq!(a.modelo_349(2026, Trimestre::T2).operadores[0].base, Eur::from(700));
        assert!(!a.modelo_349(2026, Trimestre::T3).toca());
        // Por meses: enero y febrero.
        assert_eq!(a.modelo_349(2026, Periodo349::Mes(Mes::Febrero)).operadores.iter().map(|o| o.base).collect::<Vec<_>>(), [Eur::from(500)]);
        assert_eq!(m.operadores[0].claves_posibles().map(Clave349::letra), ['E', 'S']);
        assert_eq!(m.operadores[2].claves_posibles().map(Clave349::letra), ['A', 'I']);
    }

    /// Trimestral mientras ni el trimestre ni los cuatro anteriores pasen de 50.000 € de ventas; lo que compras no cuenta.
    #[test]
    fn periodicidad() {
        let venta = |a: &mut Autonomo, f: &str, base: i32| {
            a.agrega_factura(con_cliente(factura(f, Operacion::Ue, base, 0), "FR1"));
        };
        let mut a = Autonomo::new();
        venta(&mut a, "2026-02-10", 50_000);
        // Justo 50.000 €: no se pasa. Las compras no cuentan.
        a.agrega_gasto(Gasto { nif: "IE1".into(), ..gasto("2026-02-11", Origen::Ue, 90_000, 0) });
        assert_eq!(a.periodicidad_349(2026, Trimestre::T1), Periodicidad349::Trimestral);
        // Un céntimo más en el tercer mes: el texto no lo resuelve.
        a.agrega_factura(Factura { lineas: vec![crate::hechos::Linea { concepto: String::new(), base: Eur::de_centimos(1), iva: crate::iva::Iva::Cero }], ..con_cliente(factura("2026-03-10", Operacion::Ue, 0, 0), "FR1") });
        assert_eq!(a.periodicidad_349(2026, Trimestre::T1), Periodicidad349::NoSe);
        // Si se pasa al acabar el segundo mes (o el primero), mensual.
        let mut b = Autonomo::new();
        venta(&mut b, "2026-02-10", 50_001);
        assert_eq!(b.periodicidad_349(2026, Trimestre::T1), Periodicidad349::Mensual);
        // Un trimestre de los cuatro anteriores que pasó: los siguientes hasta que salga de la ventana son mensuales.
        assert_eq!(b.periodicidad_349(2026, Trimestre::T2), Periodicidad349::Mensual);
        assert_eq!(b.periodicidad_349(2026, Trimestre::T4), Periodicidad349::Mensual);
        assert_eq!(b.periodicidad_349(2027, Trimestre::T1), Periodicidad349::Mensual);
        assert_eq!(b.periodicidad_349(2027, Trimestre::T2), Periodicidad349::Trimestral);
    }
}
