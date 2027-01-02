//! Lo que pasa en un año de la vida de un autónomo, contado con verbos:
//!
//! ```
//! use autonomo_es::prelude::*;
//!
//! let mut ana = Autonomo::new();
//! ana.vive_en("madrid");
//! let ejercicio = ana
//!     .en(2025)
//!     .emite_factura(15.de(Mes::Marzo), 10_000.eur()).a_empresa("Acme SL").retencion(15.pct())
//!     .emite_factura(2.de(Mes::Abril), 2_000.eur()).a_cliente_de(Pais::new("US").unwrap(), "Globex Inc")
//!     .paga_gasto(10.de(Mes::Febrero), Categoria::Software).importe(100.eur())
//!     .paga_cuota_mensual(300.eur()).meses(Mes::Enero..=Mes::Diciembre);
//! let t1 = ejercicio.modelo_130(Trimestre::T1).unwrap();
//! assert_eq!(t1.v(1), 10_000.eur()); // ingresos acumulados
//! ```
//!
//! Los verbos no fallan a mitad de la cadena: si algo está mal (un 31 de abril, una fecha de otro año, una retención de 0 %),
//! se guarda el error y sale al leer un resultado o al `termina()`.
use crate::autonomo::Autonomo;
use crate::casillas::Casillas;
use crate::categorias::{Categoria, Dieta, Origen, Tabla};
use crate::error::{Error, Errores};
use crate::eur::{Eur, Pct};
use crate::fecha::{Fecha, Trimestre};
use crate::hechos::{Cliente, Factura, Gasto, Linea, Operacion, Pais};
use crate::iva::Iva;
use crate::m390::Calculado;
use std::marker::PhantomData;
use std::ops::RangeInclusive;

/// Un mes del año.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Mes {
    Enero,
    Febrero,
    Marzo,
    Abril,
    Mayo,
    Junio,
    Julio,
    Agosto,
    Septiembre,
    Octubre,
    Noviembre,
    Diciembre,
}

impl Mes {
    pub const TODOS: [Mes; 12] = [Mes::Enero, Mes::Febrero, Mes::Marzo, Mes::Abril, Mes::Mayo, Mes::Junio, Mes::Julio, Mes::Agosto, Mes::Septiembre, Mes::Octubre, Mes::Noviembre, Mes::Diciembre];
    /// De 1 a 12.
    pub fn numero(self) -> u32 {
        self as u32 + 1
    }
}

/// Cuándo pasó algo: un día concreto, o un mes (y entonces cuenta el día 1 de ese mes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cuando {
    Dia(u32, Mes),
    Mes(Mes),
    Fecha(Fecha),
}

impl From<Mes> for Cuando {
    fn from(m: Mes) -> Cuando {
        Cuando::Mes(m)
    }
}
impl From<Fecha> for Cuando {
    fn from(f: Fecha) -> Cuando {
        Cuando::Fecha(f)
    }
}

/// `15.de(Mes::Marzo)`: el 15 de marzo.
pub trait DiaDe {
    fn de(self, mes: Mes) -> Cuando;
}
impl DiaDe for i32 {
    fn de(self, mes: Mes) -> Cuando {
        Cuando::Dia(self.max(0) as u32, mes)
    }
}
impl DiaDe for u32 {
    fn de(self, mes: Mes) -> Cuando {
        Cuando::Dia(self, mes)
    }
}

/// `10_000.eur()`, `12.5.eur()`: euros.
pub trait Euros {
    fn eur(self) -> Eur;
}
impl Euros for i32 {
    fn eur(self) -> Eur {
        Eur::de_euros(self as i64)
    }
}
impl Euros for f64 {
    fn eur(self) -> Eur {
        Eur::de_f64(self)
    }
}

/// Un ejercicio (un año) de un autónomo, para anotar lo que pasa y leer lo que sale.
pub struct Ejercicio<'a> {
    a: &'a mut Autonomo,
    anio: i32,
    errores: Vec<Error>,
}

impl Autonomo {
    /// Lo que pasa en un año. Anota con los verbos (`emite_factura`, `paga_gasto`…) y lee los modelos de ese año.
    pub fn en(&mut self, anio: i32) -> Ejercicio<'_> {
        let errores = if anio < crate::PRIMER_ANIO { vec![Error::AnioNoSoportado(anio)] } else { vec![] };
        Ejercicio { a: self, anio, errores }
    }
}

impl<'a> Ejercicio<'a> {
    pub fn anio(&self) -> i32 {
        self.anio
    }

    fn falla(&mut self, e: Error) {
        self.errores.push(e);
    }

    fn fecha(&mut self, c: Cuando) -> Fecha {
        let (mes, dia) = match c {
            Cuando::Fecha(f) => {
                if f.anio() != self.anio {
                    self.falla(Error::FechaDeOtroAnio { esperado: self.anio, recibido: f.anio() });
                }
                return f;
            }
            Cuando::Dia(d, m) => (m.numero(), d),
            Cuando::Mes(m) => (m.numero(), 1),
        };
        Fecha::new(self.anio, mes, dia).unwrap_or_else(|| {
            self.falla(Error::FechaInexistente { anio: self.anio, mes, dia });
            Fecha::ymd(self.anio, mes, 1)
        })
    }

    /// Los errores que hay ahora mismo.
    pub fn errores(&self) -> &[Error] {
        &self.errores
    }

    fn comprobado(&self) -> Result<(), Errores> {
        if self.errores.is_empty() { Ok(()) } else { Err(Errores(self.errores.clone())) }
    }

    /// Cierra el ejercicio: `Err` con todo lo que salió mal, o `Ok`.
    pub fn termina(self) -> Result<(), Errores> {
        self.comprobado()
    }

    /// Te das de alta en la actividad ese día.
    pub fn se_da_de_alta(mut self, cuando: impl Into<Cuando>) -> Self {
        let f = self.fecha(cuando.into());
        self.a.alta = Some(f);
        self
    }

    /// Te das de baja en la actividad ese día.
    pub fn se_da_de_baja(mut self, cuando: impl Into<Cuando>) -> Self {
        let f = self.fecha(cuando.into());
        self.a.baja = Some(f);
        self
    }

    /// Pagas la cuota de autónomos cada mes (se anota el último día de cada mes).
    pub fn paga_cuota_mensual(self, importe: Eur) -> Paso<'a, Cuota, SinMeses> {
        Paso::nuevo(self, Cuota { importe })
    }

    fn positivo(&mut self, e: Eur) {
        if !e.es_positivo() {
            self.falla(Error::ImporteNoPositivo(e));
        }
    }

    /// Emites una factura (de un solo tipo de IVA, el general; `.iva(..)` lo cambia y `.y_linea(..)` añade más líneas).
    /// Se cierra diciendo a quién: `a_particular`, `a_empresa` (y su retención), `a_cliente_de` (otro país) o `exenta`.
    pub fn emite_factura(mut self, cuando: impl Into<Cuando>, base: Eur) -> Paso<'a, FacturaEnCurso, SinCliente> {
        let fecha = self.fecha(cuando.into());
        self.positivo(base);
        Paso::nuevo(self, FacturaEnCurso { fecha, lineas: vec![(base, Iva::General)], nif: String::new(), id: None, numero: String::new(), cliente: String::new() })
    }

    /// Pagas un gasto. Se cierra con `.importe(base)`.
    pub fn paga_gasto(mut self, cuando: impl Into<Cuando>, categoria: Categoria) -> Paso<'a, GastoEnCurso, SinImporte> {
        let fecha = self.fecha(cuando.into());
        Paso::nuevo(self, GastoEnCurso { gasto: Gasto::nuevo("", fecha, categoria, Eur::CERO) })
    }

    /* ---- lo que sale ---- */

    /// El 130 de un trimestre.
    pub fn modelo_130(&self, q: Trimestre) -> Result<Casillas, Errores> {
        self.comprobado().map(|_| self.a.modelo_130(self.anio, q))
    }
    /// El 303 de un trimestre.
    pub fn modelo_303(&self, q: Trimestre) -> Result<Casillas, Errores> {
        self.comprobado().map(|_| self.a.modelo_303(self.anio, q))
    }
    /// El IRPF de la actividad del año, sin otras rentas.
    pub fn irpf(&self) -> Result<crate::irpf::CuotaActividad, Errores> {
        self.comprobado().map(|_| self.a.irpf_actividad(self.anio))
    }
    /// La actividad de la Renta del año (casillas 180 a 224).
    pub fn renta_actividad(&self) -> Result<Casillas, Errores> {
        self.comprobado().map(|_| self.a.renta_actividad(self.anio))
    }
    /// El 347 del año: con quién pasas del umbral.
    pub fn modelo_347(&self) -> Result<crate::m347::Modelo347, Errores> {
        self.comprobado().map(|_| self.a.modelo_347(self.anio))
    }
    /// El 349 de un trimestre o de un mes.
    pub fn modelo_349(&self, periodo: impl Into<crate::m349::Periodo349>) -> Result<crate::m349::Modelo349, Errores> {
        self.comprobado().map(|_| self.a.modelo_349(self.anio, periodo))
    }
    /// Si el 349 de un trimestre se presenta por trimestres o por meses.
    pub fn periodicidad_349(&self, q: Trimestre) -> Result<crate::m349::Periodicidad349, Errores> {
        self.comprobado().map(|_| self.a.periodicidad_349(self.anio, q))
    }
    /// Las operaciones con empresas de la UE del año (para el 349), por orden de fecha.
    pub fn operaciones_349(&self) -> Result<Vec<crate::m349::Operacion349>, Errores> {
        self.comprobado().map(|_| self.a.operaciones_349(Fecha::ymd(self.anio, 1, 1), Fecha::ymd(self.anio, 12, 31)))
    }
    /// El 390 del año.
    pub fn modelo_390(&self) -> Result<Calculado, Errores> {
        self.comprobado().map(|_| self.a.modelo_390(self.anio))
    }
}

/* ================= los pasos: lo que falta para cerrar una anotación ================= */

/// Una anotación a medias: el ejercicio, lo que llevas y (en `E`) lo que falta. Lo que falta es un error de compilación:
///
/// ```compile_fail,E0599
/// use autonomo_es::prelude::*;
/// let mut ana = Autonomo::new();
/// // Una empresa de España tiene que decir si retiene: sin `.retencion(..)` o `.sin_retencion()`, no se puede seguir.
/// ana.en(2025).emite_factura(1.de(Mes::Marzo), 100.eur()).a_empresa("Acme SL").paga_gasto(2.de(Mes::Marzo), Categoria::Software);
/// ```
///
/// ```compile_fail,E0599
/// use autonomo_es::prelude::*;
/// let mut ana = Autonomo::new();
/// // Un cliente de la UE no lleva IVA: tras `.iva(..)` ya no vale `a_cliente_de`.
/// ana.en(2025).emite_factura(1.de(Mes::Marzo), 100.eur()).iva(Iva::Reducido).a_cliente_de(Pais::new("FR").unwrap(), "Société");
/// ```
pub struct Paso<'a, D, E> {
    e: Ejercicio<'a>,
    d: D,
    _falta: PhantomData<E>,
}

impl<'a, D, E> Paso<'a, D, E> {
    fn nuevo(e: Ejercicio<'a>, d: D) -> Self {
        Paso { e, d, _falta: PhantomData }
    }
    fn a<F>(self) -> Paso<'a, D, F> {
        Paso { e: self.e, d: self.d, _falta: PhantomData }
    }
}

/// Falta decir a quién se factura.
pub struct SinCliente;
/// Falta decir a quién se factura (ya hay un IVA o más de una línea: solo en España).
pub struct SinClienteDeEspana;
/// Falta decir si hay retención.
pub struct SinRetencion;
/// Falta el importe.
pub struct SinImporte;
/// Faltan los meses.
pub struct SinMeses;

pub struct FacturaEnCurso {
    fecha: Fecha,
    lineas: Vec<(Eur, Iva)>,
    nif: String,
    id: Option<String>,
    numero: String,
    cliente: String,
}

pub struct GastoEnCurso {
    gasto: Gasto,
}

pub struct Cuota {
    importe: Eur,
}

impl<'a, E> Paso<'a, FacturaEnCurso, E> {
    /// El NIF del cliente (para el 347 y el 349).
    pub fn nif(mut self, nif: &str) -> Self {
        self.d.nif = nif.into();
        self
    }
    /// Una id tuya, para saber de dónde sale cada casilla (si no, `f1`, `f2`…).
    pub fn id(mut self, id: &str) -> Self {
        self.d.id = Some(id.into());
        self
    }
    /// El número de la factura.
    pub fn numero(mut self, numero: &str) -> Self {
        self.d.numero = numero.into();
        self
    }

    fn cierra(self, cliente: Cliente, operacion: Operacion, retencion: Pct) -> Ejercicio<'a> {
        let n = self.e.a.facturas.len() + 1;
        let id = self.d.id.unwrap_or_else(|| format!("f{n}"));
        let lineas = self.d.lineas.iter().map(|(base, iva)| Linea { concepto: String::new(), base: *base, iva: *iva }).collect();
        let cliente = Cliente { nif: self.d.nif, ..cliente };
        self.e.a.agrega_factura(Factura { id, numero: self.d.numero, fecha: self.d.fecha, fecha_operacion: None, cliente, operacion, lineas, retencion, rectifica: None });
        self.e
    }
}

impl<'a> Paso<'a, FacturaEnCurso, SinCliente> {
    /// El IVA de la última línea (el general si no dices nada). Solo vale para clientes de España.
    pub fn iva(mut self, iva: Iva) -> Paso<'a, FacturaEnCurso, SinClienteDeEspana> {
        if let Some(l) = self.d.lineas.last_mut() {
            l.1 = iva;
        }
        self.a()
    }
    /// Otra línea de la factura (con el IVA general; cámbialo con `.iva(..)`).
    pub fn y_linea(mut self, base: Eur) -> Paso<'a, FacturaEnCurso, SinClienteDeEspana> {
        self.e.positivo(base);
        self.d.lineas.push((base, Iva::General));
        self.a()
    }
    /// A un cliente de otro país: de la UE (empresa, sin IVA, con inversión del sujeto pasivo) o de fuera (no sujeta).
    pub fn a_cliente_de(mut self, pais: Pais, nombre: &str) -> Ejercicio<'a> {
        let operacion = if pais == Pais::ES {
            self.e.falla(Error::ClienteDeEspana);
            Operacion::Nacional
        } else if pais.en_la_ue() {
            Operacion::Ue
        } else {
            Operacion::Fuera
        };
        self.cierra(Cliente { nombre: nombre.into(), nif: String::new(), pais: Some(pais) }, operacion, Pct::CERO)
    }
    /// Una operación exenta de IVA (art. 20 LIVA: sanidad, enseñanza…).
    pub fn exenta(self, nombre: &str) -> Ejercicio<'a> {
        self.cierra(Cliente { nombre: nombre.into(), nif: String::new(), pais: Some(Pais::ES) }, Operacion::Exenta, Pct::CERO)
    }
}

impl<'a> Paso<'a, FacturaEnCurso, SinClienteDeEspana> {
    pub fn iva(mut self, iva: Iva) -> Self {
        if let Some(l) = self.d.lineas.last_mut() {
            l.1 = iva;
        }
        self
    }
    pub fn y_linea(mut self, base: Eur) -> Self {
        self.e.positivo(base);
        self.d.lineas.push((base, Iva::General));
        self
    }
}

/// A un cliente de España: particular (sin retención) o empresa o profesional (que tiene que decir si retiene).
macro_rules! clientes_de_espana {
    ($($estado:ty),*) => {$(
        impl<'a> Paso<'a, FacturaEnCurso, $estado> {
            /// Un particular: no retiene.
            pub fn a_particular(self, nombre: &str) -> Ejercicio<'a> {
                self.cierra(Cliente { nombre: nombre.into(), nif: String::new(), pais: Some(Pais::ES) }, Operacion::Nacional, Pct::CERO)
            }
            /// Una empresa o profesional de España: hay que decir `.retencion(..)` o `.sin_retencion()`.
            pub fn a_empresa(mut self, nombre: &str) -> Paso<'a, FacturaEnCurso, SinRetencion> {
                self.d.cliente = nombre.into();
                self.a()
            }
        }
    )*};
}
clientes_de_espana!(SinCliente, SinClienteDeEspana);

impl<'a> Paso<'a, FacturaEnCurso, SinRetencion> {
    /// La empresa retiene ese % de IRPF (más de 0 % y como mucho 100 %).
    pub fn retencion(mut self, pct: Pct) -> Ejercicio<'a> {
        if pct.es_cero() || pct > Pct::CIEN {
            self.e.falla(Error::RetencionInvalida);
        }
        let nombre = self.d.cliente.clone();
        self.cierra(Cliente { nombre, nif: String::new(), pais: Some(Pais::ES) }, Operacion::Nacional, pct)
    }
    /// La empresa no retiene.
    pub fn sin_retencion(self) -> Ejercicio<'a> {
        let nombre = self.d.cliente.clone();
        self.cierra(Cliente { nombre, nif: String::new(), pais: Some(Pais::ES) }, Operacion::Nacional, Pct::CERO)
    }
}

impl<'a> Paso<'a, GastoEnCurso, SinImporte> {
    /// El IVA de la factura (el de la categoría si no dices nada).
    pub fn iva(mut self, iva: Iva) -> Self {
        self.d.gasto.iva = iva;
        self
    }
    /// De una empresa de otro país: de la UE (adquisición intracomunitaria) o de fuera (inversión del sujeto pasivo).
    pub fn de(mut self, pais: Pais) -> Self {
        self.d.gasto.origen = if pais == Pais::ES { Origen::Espana } else if pais.en_la_ue() { Origen::Ue } else { Origen::Fuera };
        self
    }
    /// Sin IVA: exento o no sujeto.
    pub fn sin_iva(mut self) -> Self {
        self.d.gasto.origen = Origen::Sin;
        self
    }
    /// La cuota de IVA que pone la factura, si no es base × tipo.
    pub fn con_cuota(mut self, cuota: Eur) -> Self {
        self.d.gasto.cuota = Some(cuota);
        self
    }
    /// Qué parte se deduce del IVA y del IRPF (por defecto, la de la categoría).
    pub fn deduce(mut self, del_iva: Pct, del_irpf: Pct) -> Self {
        if del_iva > Pct::CIEN || del_irpf > Pct::CIEN {
            self.e.falla(Error::PorcentajeInvalido);
        }
        self.d.gasto.p_iva = Some(del_iva);
        self.d.gasto.p_irpf = Some(del_irpf);
        self.d.gasto.p_manual = true;
        self
    }
    /// Factura española cuyo IVA no te puedes deducir (un tique sin tu NIF).
    pub fn sin_iva_deducible(mut self) -> Self {
        self.d.gasto.iva_no_deducible = true;
        self
    }
    /// Una dieta, de qué tipo.
    pub fn dieta(mut self, dieta: Dieta) -> Self {
        self.d.gasto.dieta = dieta;
        self
    }
    /// Se amortiza con esta tabla (si no, la de la categoría).
    pub fn amortiza_con(mut self, tabla: Tabla) -> Self {
        self.d.gasto.amort = Some(tabla);
        self
    }
    /// Quién lo vende (con su NIF, para el 347).
    pub fn proveedor(mut self, nombre: &str, nif: &str) -> Self {
        self.d.gasto.proveedor = nombre.into();
        self.d.gasto.nif = nif.into();
        self
    }
    /// La base del gasto (sin IVA). Cierra la anotación.
    pub fn importe(mut self, base: Eur) -> Ejercicio<'a> {
        self.e.positivo(base);
        let n = self.e.a.gastos.len() + 1;
        let mut g = self.d.gasto;
        g.base = base;
        g.id = format!("g{n}");
        self.e.a.agrega_gasto(g);
        self.e
    }
}

impl<'a> Paso<'a, Cuota, SinMeses> {
    /// Los meses que pagas esa cuota (de enero a diciembre: `Mes::Enero..=Mes::Diciembre`).
    pub fn meses(mut self, meses: RangeInclusive<Mes>) -> Ejercicio<'a> {
        self.e.positivo(self.d.importe);
        if meses.start() > meses.end() {
            self.e.falla(Error::MesesAlReves);
        }
        for m in Mes::TODOS.into_iter().filter(|m| meses.contains(m)) {
            let fin = Fecha::fin_de_mes(self.e.anio, m.numero());
            let n = self.e.a.gastos.len() + 1;
            self.e.a.agrega_gasto(Gasto::nuevo(&format!("g{n}"), fin, Categoria::CuotaAutonomo, self.d.importe));
        }
        self.e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;
    use crate::fecha::Trimestre::{T1, T2};

    fn us() -> Pais {
        Pais::new("US").unwrap()
    }

    /// Un año de una autónoma de Madrid, contado con verbos y comprobado a mano.
    fn ana() -> Autonomo {
        let mut ana = Autonomo::new();
        ana.vive_en("madrid").actividad(Some(Fecha::ymd(2020, 1, 1)), None);
        ana.opciones_mut().rn_anterior.insert(2025, 20_000.eur());
        ana.en(2025)
            .emite_factura(15.de(Mes::Marzo), 10_000.eur()).a_empresa("Acme SL").retencion(15.pct())
            .emite_factura(2.de(Mes::Abril), 2_000.eur()).a_cliente_de(us(), "Globex Inc")
            .paga_gasto(10.de(Mes::Febrero), Categoria::Software).importe(100.eur())
            .paga_cuota_mensual(300.eur()).meses(Mes::Enero..=Mes::Diciembre)
            .termina()
            .unwrap();
        ana
    }

    #[test]
    fn un_anio_con_verbos() {
        let mut ana = ana();
        let e = ana.en(2025);
        // 130 del 1T: ingresos 10.000; gastos 100 + 3 cuotas de 300 = 1.000; rendimiento 9.000; 20 % = 1.800; retenciones 1.500.
        let c = e.modelo_130(T1).unwrap();
        let v = |n| c.v(n);
        assert_eq!((v(1), v(2), v(3), v(4), v(5), v(6), v(7), v(13), v(19)), (10_000.eur(), 1_000.eur(), 9_000.eur(), 1_800.eur(), 0.eur(), 1_500.eur(), 300.eur(), 0.eur(), 300.eur()));
        // 2T: ingresos 12.000; gastos 1.000 + 100… (no hay más gastos que las 3 cuotas del 2T): 1.900; el 20 % de 10.100 = 2.020;
        // menos lo del 1T (300 de la 07) y las retenciones (1.500): 220.
        let c = e.modelo_130(T2).unwrap();
        assert_eq!((c.v(2), c.v(4), c.v(5), c.v(6), c.v(7)), (1_900.eur(), 2_020.eur(), 300.eur(), 1_500.eur(), 220.eur()));
        // 303 del 1T: 21 % de 10.000 devengado (9); lo de EE. UU., no sujeto (120); 21 € de IVA del software deducible.
        let c = e.modelo_303(T1).unwrap();
        assert_eq!((c.v(7), c.v(9), c.v(120), c.v(29), c.v(27), c.v(45), c.v(71)), (10_000.eur(), 2_100.eur(), 0.eur(), 21.eur(), 2_100.eur(), 21.eur(), 2_079.eur()));
        let c = e.modelo_303(T2).unwrap();
        assert_eq!((c.v(120), c.v(71)), (2_000.eur(), 0.eur()));
        // La actividad de la Renta: ingresos 12.000; gastos 100 + 3.600 de cuotas = 3.700; difícil justificación del 5 % de 8.300.
        let renta = e.renta_actividad().unwrap();
        assert_eq!((renta.v(180), renta.v(186), renta.v(202), renta.v(222), renta.v(223), renta.v(224)), (12_000.eur(), 3_600.eur(), 100.eur(), 415.eur(), 4_115.eur(), 7_885.eur()));
        // El IRPF: 8.300 de rendimiento, 415 de difícil justificación, 1.620 de reducción por rentas bajas (7.885 ≤ 8.000).
        let irpf = e.irpf().unwrap();
        assert_eq!((irpf.gdj, irpf.reduccion, irpf.base), (415.eur(), 1_620.eur(), 6_265.eur()));
        assert_eq!(irpf.total, irpf.estatal + irpf.autonomica);
    }

    #[test]
    fn los_errores_salen_al_leer() {
        let mut a = Autonomo::new();
        // Un 31 de abril, un día de otro año, una retención de 0 % y un importe negativo: todo se guarda y sale junto.
        let e = a
            .en(2025)
            .paga_gasto(31.de(Mes::Abril), Categoria::Software).importe(10.eur())
            .emite_factura(Fecha::ymd(2024, 5, 1), 100.eur()).a_empresa("X").retencion(0.pct())
            .emite_factura(1.de(Mes::Mayo), (-5).eur()).a_particular("Y")
            .emite_factura(1.de(Mes::Mayo), 5.eur()).a_cliente_de(Pais::ES, "Z");
        assert_eq!(
            e.errores(),
            [
                Error::FechaInexistente { anio: 2025, mes: 4, dia: 31 },
                Error::FechaDeOtroAnio { esperado: 2025, recibido: 2024 },
                Error::RetencionInvalida,
                Error::ImporteNoPositivo((-5).eur()),
                Error::ClienteDeEspana,
            ]
        );
        assert_eq!(e.modelo_130(T1).unwrap_err().0.len(), 5);
        assert!(e.termina().is_err());
        assert_eq!(a.en(2019).modelo_303(T1).unwrap_err().0, [Error::AnioNoSoportado(2019)]);
        // Un mes que va al revés.
        assert!(a.en(2025).paga_cuota_mensual(300.eur()).meses(Mes::Junio..=Mes::Enero).termina().is_err());
    }

    /// Una factura con líneas de varios IVA, el NIF del cliente y una id propia.
    #[test]
    fn facturas_con_varias_lineas() {
        let mut a = Autonomo::new();
        a.en(2026)
            .emite_factura(5.de(Mes::Febrero), 1_000.eur()).y_linea(500.eur()).iva(Iva::Reducido).nif("B12345678").id("2026-001").a_empresa("Acme SL").sin_retencion()
            .termina()
            .unwrap();
        let f = &a.facturas()[0];
        assert_eq!((f.id.as_str(), f.cliente.nif.as_str(), f.operacion), ("2026-001", "B12345678", Operacion::Nacional));
        let c = a.modelo_303(2026, T1);
        assert_eq!((c.v(7), c.v(9), c.v(4), c.v(6)), (1_000.eur(), 210.eur(), 500.eur(), 50.eur()));
    }

    /// Un cliente de la UE: sin IVA (casilla 59) y aviso en el 349 cuando se haga.
    #[test]
    fn cliente_de_la_ue() {
        let mut a = Autonomo::new();
        a.en(2026).emite_factura(5.de(Mes::Febrero), 1_000.eur()).nif("FR12345678901").a_cliente_de(Pais::new("FR").unwrap(), "Société").termina().unwrap();
        assert_eq!(a.facturas()[0].operacion, Operacion::Ue);
        assert_eq!(a.modelo_303(2026, T1).v(59), 1_000.eur());
        // Y va al 349 del trimestre, con sus claves posibles; el 347 no lo cuenta como cliente de España.
        let e = a.en(2026);
        let m = e.modelo_349(T1).unwrap();
        assert_eq!((m.operadores.len(), m.operadores[0].nif.as_str(), m.operadores[0].base), (1, "FR12345678901", 1_000.eur()));
        assert_eq!(e.periodicidad_349(T1).unwrap(), crate::m349::Periodicidad349::Trimestral);
        assert!(e.modelo_347().unwrap().clientes.is_empty());
    }
}
