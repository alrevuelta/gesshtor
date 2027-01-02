//! La persona que declara: su perfil, sus opciones fiscales, lo que ha facturado y gastado, y lo que ya ha presentado.
//! Todo lo que el crate calcula sale de aquí; el crate no lee ni escribe nada fuera de la memoria.
use crate::casillas::Casillas;
use crate::eur::Eur;
use crate::fecha::{Fecha, Trimestre};
use crate::hechos::{Factura, Gasto};
use std::collections::{BTreeMap, BTreeSet};

/// Los modelos de los que se guarda algo.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Modelo {
    M130,
    M303,
    M347,
    M349,
    M390,
}

impl Modelo {
    pub fn codigo(self) -> &'static str {
        match self {
            Modelo::M130 => "130",
            Modelo::M303 => "303",
            Modelo::M347 => "347",
            Modelo::M349 => "349",
            Modelo::M390 => "390",
        }
    }
}

/// Qué se hace con un 303 negativo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Negativo {
    Devolver,
    Compensar,
}

/// Un cambio en tu situación censal (un 036): desde esa fecha estás de alta o de baja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CambioCenso {
    pub fecha: Fecha,
    pub alta: bool,
}

/// ¿Se libra del 130? «auto» (lo calcula), «si» o «no».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Exento130 {
    #[default]
    Auto,
    Si,
    No,
}

/// Las opciones fiscales de la persona (lo que gesshtor llama `Fiscal`). Los valores por defecto son los de gesshtor.
#[derive(Debug, Clone)]
pub struct Opciones {
    /// ¿Se aplica el 5 % (7 % en 2023, 10 % en 2026) de gastos de difícil justificación en la Renta?
    pub gdj: bool,
    /// ¿También en los 130? Por defecto no: solo en la Renta. Ojo: las instrucciones de la casilla 02 dicen que en la
    /// estimación directa simplificada «se incluirán en esta casilla los importes de las amortizaciones, de las
    /// provisiones deducibles y de los gastos de difícil justificación»; sin restarlo se paga algo más a cuenta, que
    /// se recupera en la Renta.
    pub gdj_en_130: bool,
    /// Rendimiento neto del año anterior escrito a mano, por año (el del año *siguiente* al que se dice: la clave es el
    /// año del 130).
    pub rn_anterior: BTreeMap<i32, Eur>,
    /// Metros cuadrados de la vivienda y del despacho (para los suministros de casa).
    pub m2_vivienda: f64,
    pub m2_despacho: f64,
    /// Personas cubiertas por el seguro de salud (500 € cada una).
    pub personas_salud: u32,
    /// IVA a compensar al empezar (de antes del primer año con datos).
    pub compensar_inicial: Eur,
    pub exento_130: Exento130,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones { gdj: true, gdj_en_130: false, rn_anterior: BTreeMap::new(), m2_vivienda: 0.0, m2_despacho: 0.0, personas_salud: 1, compensar_inicial: Eur::CERO, exento_130: Exento130::Auto }
    }
}

/// Lo que se sabe de un modelo que ya se presentó.
#[derive(Debug, Clone, Default)]
pub struct Presentado {
    /// Las casillas que se presentaron, si se leyeron de su PDF: entonces cuentan en lugar de las calculadas.
    pub casillas: Option<Casillas>,
    /// Si el 303 era negativo: si se pidió devolver o se dejó a compensar.
    pub negativo: Option<Negativo>,
}

/// El periodo de un modelo: un trimestre o el año entero (`None`).
pub type Periodo = Option<Trimestre>;

/// Una persona autónoma: lo que declara.
#[derive(Debug, Clone, Default)]
pub struct Autonomo {
    pub(crate) comunidad: String,
    pub(crate) alta: Option<Fecha>,
    pub(crate) baja: Option<Fecha>,
    pub(crate) censo: Vec<CambioCenso>,
    pub(crate) opciones: Opciones,
    pub(crate) facturas: Vec<Factura>,
    pub(crate) gastos: Vec<Gasto>,
    pub(crate) presentados: BTreeMap<(i32, Modelo, Periodo), Presentado>,
    /// Rendimiento neto de la actividad de la Renta presentada de cada año (casilla 0224).
    pub(crate) rentas: BTreeMap<i32, Eur>,
    /// (año, mes) de los recibos de la Seguridad Social.
    pub(crate) meses_con_recibo: BTreeSet<(i32, u32)>,
}

impl Autonomo {
    pub fn new() -> Autonomo {
        Autonomo::default()
    }

    /// La comunidad por su clave (`madrid`, `castilla-leon`…; ver `irpf::COMUNIDADES`); vacío si no se sabe.
    pub fn vive_en(&mut self, comunidad: &str) -> &mut Self {
        self.comunidad = comunidad.into();
        self
    }
    /// Fechas de alta y baja de la actividad (las de tu perfil; tras una baja y un alta nueva, la del alta nueva).
    pub fn actividad(&mut self, alta: Option<Fecha>, baja: Option<Fecha>) -> &mut Self {
        (self.alta, self.baja) = (alta, baja);
        self
    }
    /// Lo que dicen tus 036, por orden de fecha.
    pub fn censo(&mut self, censo: Vec<CambioCenso>) -> &mut Self {
        self.censo = censo;
        self
    }
    pub fn comunidad(&self) -> &str {
        &self.comunidad
    }
    pub fn alta(&self) -> Option<Fecha> {
        self.alta
    }
    pub fn baja(&self) -> Option<Fecha> {
        self.baja
    }
    pub fn cambios_de_censo(&self) -> &[CambioCenso] {
        &self.censo
    }
    /// Lo presentado: (año, modelo, periodo) → lo que se sabe.
    pub fn presentados(&self) -> &BTreeMap<(i32, Modelo, Periodo), Presentado> {
        &self.presentados
    }
    /// El rendimiento neto de la actividad de cada Renta presentada.
    pub fn rentas_presentadas(&self) -> &BTreeMap<i32, Eur> {
        &self.rentas
    }
    pub fn opciones(&self) -> &Opciones {
        &self.opciones
    }
    pub fn opciones_mut(&mut self) -> &mut Opciones {
        &mut self.opciones
    }
    pub fn agrega_factura(&mut self, f: Factura) -> &mut Self {
        self.facturas.push(f);
        self
    }
    pub fn agrega_gasto(&mut self, g: Gasto) -> &mut Self {
        if g.recibo {
            self.meses_con_recibo.insert((g.fecha.anio(), g.fecha.mes()));
        }
        self.gastos.push(g);
        self
    }
    pub fn facturas(&self) -> &[Factura] {
        &self.facturas
    }
    pub fn gastos(&self) -> &[Gasto] {
        &self.gastos
    }
    /// Un modelo que ya se presentó (`periodo`: el trimestre, o `None` para el año).
    pub fn presentado(&mut self, modelo: Modelo, anio: i32, periodo: Periodo, p: Presentado) -> &mut Self {
        self.presentados.insert((anio, modelo, periodo), p);
        self
    }
    /// El rendimiento neto de la actividad de la Renta de un año (casilla 0224 de la declaración presentada).
    pub fn renta_presentada(&mut self, anio: i32, rendimiento_neto: Eur) -> &mut Self {
        self.rentas.insert(anio, rendimiento_neto);
        self
    }

    /// ¿Consta presentado ese modelo?
    pub fn consta(&self, modelo: Modelo, anio: i32, periodo: Periodo) -> bool {
        self.presentados.contains_key(&(anio, modelo, periodo))
    }
    pub(crate) fn leido(&self, modelo: Modelo, anio: i32, q: Trimestre) -> Option<&Casillas> {
        self.presentados.get(&(anio, modelo, Some(q))).and_then(|p| p.casillas.as_ref())
    }

    /// ¿Estabas de alta en Hacienda en algún momento entre esas fechas según tus 036? Sin ninguno, no se sabe y cuenta
    /// como que sí.
    pub fn en_censo(&self, ini: Fecha, fin: Fecha) -> bool {
        let Some(primero) = self.censo.first() else { return true };
        // Antes del primer cambio estabas al revés de lo que dice: si es un alta, de baja.
        let mut dentro = !primero.alta;
        for x in &self.censo {
            if x.fecha <= ini {
                dentro = x.alta;
            } else if x.alta && x.fecha <= fin {
                return true;
            }
        }
        dentro
    }

    /// ¿Estabas de baja en Hacienda todo ese periodo (según tus 036) y sin emitir ninguna factura? Entonces no toca
    /// presentar, aunque sigas pagando la cuota de autónomo.
    pub fn de_baja(&self, ini: Fecha, fin: Fecha) -> bool {
        !self.en_censo(ini, fin) && !self.facturas.iter().any(|f| (ini..=fin).contains(&f.devengo()))
    }

    /// ¿Estabas de alta en la actividad ese trimestre? Según las fechas de tu perfil: no antes del alta ni después de
    /// la baja (salvo que te hayas vuelto a dar de alta).
    pub fn en_actividad(&self, anio: i32, q: Trimestre) -> bool {
        let (ini, fin) = q.periodo(anio);
        let antes_del_alta = self.alta.is_some_and(|a| a > fin);
        let de_baja = self.baja.is_some_and(|b| b < ini && self.alta.is_none_or(|a| a <= b));
        !antes_del_alta && !de_baja
    }

    /// El primer año con facturas o gastos apuntados (sin los recibos de la Seguridad Social).
    pub fn primer_anio_con_apuntes(&self) -> Option<i32> {
        let f = self.facturas.iter().map(|f| f.fecha.anio());
        let g = self.gastos.iter().filter(|g| !g.recibo).map(|g| g.fecha.anio());
        f.chain(g).min()
    }
}
