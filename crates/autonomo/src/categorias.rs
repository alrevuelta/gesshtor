//! Las categorías de gasto, con su línea de la Renta, su IVA y su % deducible por defecto; las líneas de gastos de la
//! Renta, las tablas de amortización simplificada y los límites de las dietas.
//!
//! Copiado de las de gesshtor (`crates/impuestos/src/dominio/gasto.rs`): copiadas, no
//! reescritas.
use crate::eur::{Eur, Pct};
use crate::iva::Iva;

/// Una línea de gastos de la Renta (estimación directa).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LineaRenta {
    Compras,
    Consumos,
    Sueldos,
    SsEmpresa,
    SsTitular,
    Manutencion,
    Arrendamientos,
    Reparaciones,
    Suministros,
    Profesionales,
    Seguros,
    OtrosServicios,
    Financieros,
    Tributos,
    Amortizaciones,
    OtrosConceptos,
    Provisiones,
}

impl LineaRenta {
    pub const TODAS: [LineaRenta; 17] = [LineaRenta::Compras, LineaRenta::Consumos, LineaRenta::Sueldos, LineaRenta::SsEmpresa, LineaRenta::SsTitular, LineaRenta::Manutencion, LineaRenta::Arrendamientos, LineaRenta::Reparaciones, LineaRenta::Suministros, LineaRenta::Profesionales, LineaRenta::Seguros, LineaRenta::OtrosServicios, LineaRenta::Financieros, LineaRenta::Tributos, LineaRenta::Amortizaciones, LineaRenta::OtrosConceptos, LineaRenta::Provisiones];
    /// La clave de gesshtor (`compras`, `ss_titular`…).
    pub const fn clave(self) -> &'static str {
        match self {
            LineaRenta::Compras => "compras",
            LineaRenta::Consumos => "consumos",
            LineaRenta::Sueldos => "sueldos",
            LineaRenta::SsEmpresa => "ss_empresa",
            LineaRenta::SsTitular => "ss_titular",
            LineaRenta::Manutencion => "manutencion",
            LineaRenta::Arrendamientos => "arrendamientos",
            LineaRenta::Reparaciones => "reparaciones",
            LineaRenta::Suministros => "suministros",
            LineaRenta::Profesionales => "profesionales",
            LineaRenta::Seguros => "seguros",
            LineaRenta::OtrosServicios => "otros_servicios",
            LineaRenta::Financieros => "financieros",
            LineaRenta::Tributos => "tributos",
            LineaRenta::Amortizaciones => "amortizaciones",
            LineaRenta::OtrosConceptos => "otros_conceptos",
            LineaRenta::Provisiones => "provisiones",
        }
    }
    /// La casilla de la Renta (`"0181"`…).
    pub const fn casilla(self) -> &'static str {
        match self {
            LineaRenta::Compras => "0181",
            LineaRenta::Consumos => "0183",
            LineaRenta::Sueldos => "0184",
            LineaRenta::SsEmpresa => "0185",
            LineaRenta::SsTitular => "0186",
            LineaRenta::Manutencion => "0191",
            LineaRenta::Arrendamientos => "0192",
            LineaRenta::Reparaciones => "0193",
            LineaRenta::Suministros => "0194",
            LineaRenta::Profesionales => "0199",
            LineaRenta::Seguros => "0200",
            LineaRenta::OtrosServicios => "0202",
            LineaRenta::Financieros => "0203",
            LineaRenta::Tributos => "0206",
            LineaRenta::Amortizaciones => "0208",
            LineaRenta::OtrosConceptos => "0217",
            LineaRenta::Provisiones => "0222",
        }
    }
    pub const fn nombre(self) -> &'static str {
        match self {
            LineaRenta::Compras => "Compra de existencias",
            LineaRenta::Consumos => "Otros consumos de explotación",
            LineaRenta::Sueldos => "Sueldos y salarios",
            LineaRenta::SsEmpresa => "Seguridad Social a cargo de la empresa",
            LineaRenta::SsTitular => "Seguridad Social del titular de la actividad",
            LineaRenta::Manutencion => "Gastos de manutención del contribuyente",
            LineaRenta::Arrendamientos => "Arrendamientos y cánones",
            LineaRenta::Reparaciones => "Reparaciones y conservación",
            LineaRenta::Suministros => "Suministros (electricidad, agua, gas, telefonía e internet)",
            LineaRenta::Profesionales => "Servicios de profesionales independientes",
            LineaRenta::Seguros => "Primas de seguros",
            LineaRenta::OtrosServicios => "Otros servicios exteriores",
            LineaRenta::Financieros => "Gastos financieros",
            LineaRenta::Tributos => "Otros tributos fiscalmente deducibles",
            LineaRenta::Amortizaciones => "Amortización del inmovilizado material",
            LineaRenta::OtrosConceptos => "Otros conceptos fiscalmente deducibles",
            LineaRenta::Provisiones => "Provisiones y gastos de difícil justificación",
        }
    }
    pub fn de_clave(clave: &str) -> Option<LineaRenta> {
        LineaRenta::TODAS.into_iter().find(|l| l.clave() == clave)
    }
}

/// Una tabla de amortización simplificada.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tabla {
    Informatica,
    Mobiliario,
    Maquinaria,
    Transporte,
    Herramientas,
}

impl Tabla {
    /// % anual.
    pub const fn pct(self) -> Pct {
        match self {
            Tabla::Informatica => Pct::de_centesimas(2600),
            Tabla::Mobiliario => Pct::de_centesimas(1000),
            Tabla::Maquinaria => Pct::de_centesimas(1200),
            Tabla::Transporte => Pct::de_centesimas(1600),
            Tabla::Herramientas => Pct::de_centesimas(3000),
        }
    }
    pub const fn nombre(self) -> &'static str {
        match self {
            Tabla::Informatica => "Equipos informáticos",
            Tabla::Mobiliario => "Mobiliario y enseres",
            Tabla::Maquinaria => "Maquinaria",
            Tabla::Transporte => "Elementos de transporte",
            Tabla::Herramientas => "Útiles y herramientas",
        }
    }
    pub fn de_clave(clave: &str) -> Option<Tabla> {
        match clave {
            "informatica" => Some(Tabla::Informatica),
            "mobiliario" => Some(Tabla::Mobiliario),
            "maquinaria" => Some(Tabla::Maquinaria),
            "transporte" => Some(Tabla::Transporte),
            "herramientas" => Some(Tabla::Herramientas),
            _ => None,
        }
    }
}

/// Una dieta: su límite diario.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dieta {
    #[default]
    Es,
    EsP,
    Ex,
    ExP,
}

impl Dieta {
    pub const fn limite(self) -> Eur {
        match self {
            Dieta::Es => Eur::de_centimos(2667),
            Dieta::EsP => Eur::de_centimos(5334),
            Dieta::Ex => Eur::de_centimos(4808),
            Dieta::ExP => Eur::de_centimos(9135),
        }
    }
    pub const fn nombre(self) -> &'static str {
        match self {
            Dieta::Es => "España, sin pernoctar",
            Dieta::EsP => "España, pernoctando",
            Dieta::Ex => "Extranjero, sin pernoctar",
            Dieta::ExP => "Extranjero, pernoctando",
        }
    }
    pub fn de_clave(clave: &str) -> Option<Dieta> {
        match clave {
            "es" => Some(Dieta::Es),
            "es_p" => Some(Dieta::EsP),
            "ex" => Some(Dieta::Ex),
            "ex_p" => Some(Dieta::ExP),
            _ => None,
        }
    }
}

/// De dónde viene un gasto, para el IVA.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Origen {
    /// España: factura con IVA.
    #[default]
    Espana,
    /// Empresa de la UE: factura sin IVA (adquisición intracomunitaria).
    Ue,
    /// Empresa de fuera de la UE, Canarias, Ceuta o Melilla: sin IVA.
    Fuera,
    /// Sin IVA: exento o no sujeto.
    Sin,
}

/// Lo que tiene de especial una categoría.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Especial {
    Ninguno,
    Vivienda,
    Dietas,
    Salud,
}

/// Lo que se sabe de una categoría.
#[derive(Debug, Clone, Copy)]
pub struct Cat {
    pub id: &'static str,
    pub grupo: &'static str,
    pub label: &'static str,
    /// Línea de la Renta.
    pub renta: LineaRenta,
    /// IVA por defecto.
    pub iva: Iva,
    /// % deducible por defecto del IVA y del IRPF.
    pub p_iva: Pct,
    pub p_irpf: Pct,
    /// Origen por defecto: España o sin IVA.
    pub origen: Origen,
    pub especial: Especial,
    /// Tabla de amortización (se amortiza si cuesta más de 300 €).
    pub amort: Option<Tabla>,
    pub ayuda: &'static str,
}

/// Una categoría de gasto.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Categoria {
    Software,
    Publicidad,
    Material,
    Profesionales,
    Formacion,
    Suministros,
    Vivienda,
    Alquiler,
    Reparaciones,
    Equipo,
    Mobiliario,
    Viajes,
    Dietas,
    Vehiculo,
    Seguros,
    Salud,
    CuotaAutonomo,
    Banco,
    Intereses,
    Tributos,
    Compras,
    Otros,
}

impl Categoria {
    pub const TODAS: [Categoria; 22] = [Categoria::Software, Categoria::Publicidad, Categoria::Material, Categoria::Profesionales, Categoria::Formacion, Categoria::Suministros, Categoria::Vivienda, Categoria::Alquiler, Categoria::Reparaciones, Categoria::Equipo, Categoria::Mobiliario, Categoria::Viajes, Categoria::Dietas, Categoria::Vehiculo, Categoria::Seguros, Categoria::Salud, Categoria::CuotaAutonomo, Categoria::Banco, Categoria::Intereses, Categoria::Tributos, Categoria::Compras, Categoria::Otros];
    pub fn datos(self) -> &'static Cat {
        &CATS[self as usize]
    }
    pub fn id(self) -> &'static str {
        self.datos().id
    }
    /// La categoría de un id; si no se conoce, «Otros gastos deducibles».
    pub fn de_id(id: &str) -> Categoria {
        Categoria::TODAS.into_iter().find(|c| c.id() == id).unwrap_or(Categoria::Otros)
    }
}

pub const CATS: [Cat; 22] = [
    Cat { id: "software", grupo: "Habituales", label: "Software, apps y suscripciones", renta: LineaRenta::OtrosServicios, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "Hosting, dominios, herramientas online… Sin IVA de una empresa de la UE: origen «UE»; de fuera de la UE: «fuera de la UE»." },
    Cat { id: "publicidad", grupo: "Habituales", label: "Publicidad y marketing", renta: LineaRenta::OtrosServicios, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "material", grupo: "Habituales", label: "Material de oficina", renta: LineaRenta::Consumos, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "profesionales", grupo: "Habituales", label: "Gestoría, asesoría, abogados…", renta: LineaRenta::Profesionales, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "formacion", grupo: "Habituales", label: "Formación, cursos y libros", renta: LineaRenta::OtrosServicios, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "Los libros en papel o digitales llevan IVA del 4 %." },
    Cat { id: "suministros", grupo: "Oficina y casa", label: "Luz, internet y teléfono del negocio", renta: LineaRenta::Suministros, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "Para un local o una línea solo profesional. Si es de uso mixto, baja el % deducible." },
    Cat { id: "vivienda", grupo: "Oficina y casa", label: "Suministros de casa (trabajo desde casa)", renta: LineaRenta::Suministros, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Vivienda, amort: None, ayuda: "Se deduce el 30 % de la parte de la casa afecta (m² del despacho ÷ m² totales)." },
    Cat { id: "alquiler", grupo: "Oficina y casa", label: "Alquiler de local, oficina o coworking", renta: LineaRenta::Arrendamientos, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "Si alquilas un local a un particular o empresa, normalmente tienes que retener el 19 % (modelo 115)." },
    Cat { id: "reparaciones", grupo: "Oficina y casa", label: "Reparaciones y mantenimiento", renta: LineaRenta::Reparaciones, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "equipo", grupo: "Equipos (se amortizan)", label: "Ordenador, móvil, tablet y equipos informáticos", renta: LineaRenta::Amortizaciones, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: Some(Tabla::Informatica), ayuda: "Hasta 300 € (sin IVA) se deduce entero; si cuesta más, se amortiza un 26 % al año." },
    Cat { id: "mobiliario", grupo: "Equipos (se amortizan)", label: "Mobiliario, maquinaria y otros bienes duraderos", renta: LineaRenta::Amortizaciones, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: Some(Tabla::Mobiliario), ayuda: "Hasta 300 € (sin IVA) se deduce entero; si no, se amortiza (10 % mobiliario, 12 % maquinaria)." },
    Cat { id: "viajes", grupo: "Viajes y vehículo", label: "Viajes, transporte y alojamiento", renta: LineaRenta::OtrosServicios, iva: Iva::Reducido, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "dietas", grupo: "Viajes y vehículo", label: "Comidas de trabajo (dietas)", renta: LineaRenta::Manutencion, iva: Iva::Reducido, p_iva: Pct::CERO, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Dietas, amort: None, ayuda: "Con límite diario, pagando con tarjeta en un restaurante y por tu trabajo. El IVA, solo con factura completa a tu nombre." },
    Cat { id: "vehiculo", grupo: "Viajes y vehículo", label: "Vehículo (gasolina, parking, taller…)", renta: LineaRenta::Consumos, iva: Iva::General, p_iva: Pct::de_centesimas(5000), p_irpf: Pct::CERO, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "Por defecto: 50 % del IVA y nada en IRPF (solo si el coche es de uso exclusivo profesional)." },
    Cat { id: "seguros", grupo: "Sin IVA", label: "Seguros del negocio (RC, local…)", renta: LineaRenta::Seguros, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "salud", grupo: "Sin IVA", label: "Seguro de salud (tú, pareja e hijos)", renta: LineaRenta::Seguros, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Salud, amort: None, ayuda: "Deducible hasta 500 € al año por persona cubierta." },
    Cat { id: "ss", grupo: "Sin IVA", label: "Cuota de autónomos (RETA / mutualidad)", renta: LineaRenta::SsTitular, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Ninguno, amort: None, ayuda: "Tu cuota mensual a la Seguridad Social." },
    Cat { id: "banco", grupo: "Sin IVA", label: "Comisiones bancarias", renta: LineaRenta::OtrosServicios, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "intereses", grupo: "Sin IVA", label: "Intereses de préstamos del negocio", renta: LineaRenta::Financieros, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "tributos", grupo: "Sin IVA", label: "Impuestos y tasas (IBI, IAE, tasas…)", renta: LineaRenta::Tributos, iva: Iva::Cero, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Sin, especial: Especial::Ninguno, amort: None, ayuda: "No son deducibles las multas, recargos ni el propio IRPF." },
    Cat { id: "compras", grupo: "Otros", label: "Compras y mercaderías", renta: LineaRenta::Compras, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
    Cat { id: "otros", grupo: "Otros", label: "Otros gastos deducibles", renta: LineaRenta::OtrosConceptos, iva: Iva::General, p_iva: Pct::CIEN, p_irpf: Pct::CIEN, origen: Origen::Espana, especial: Especial::Ninguno, amort: None, ayuda: "" },
];
