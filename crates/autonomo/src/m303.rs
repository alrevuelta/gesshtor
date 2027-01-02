//! Modelo 303 · la autoliquidación trimestral del IVA (régimen general).
//!
//! Según las instrucciones del 303 (sede.agenciatributaria.gob.es → IVA → Modelo 303 → Instrucciones 2026):
//! - Facturas con IVA: 150-152 (0 %), 01-03 (4 %), 04-06 (10 %), 07-09 (21 %); otro tipo, en ninguna (`fuera`); la
//!   rectificativa de una factura de otro periodo, en «modificación de bases y cuotas» (14-15, art. 80 LIVA).
//! - A empresas de la UE (servicios o entregas intracomunitarias): 59. A clientes de fuera de la UE: 120, «operaciones no
//!   sujetas por reglas de localización» (art. 69 LIVA; la 60 es para exportaciones de bienes).
//! - Gastos de la UE: el IVA que autoliquidas, en 10-11 (adquisiciones intracomunitarias); de fuera de la UE, en 12-13
//!   («otras operaciones con inversión del sujeto pasivo», art. 84.Uno.2º LIVA).
//! - El IVA que te deduces: 28-31 los interiores (y los de fuera de la UE), 36-39 los de la UE; corrientes o bienes de
//!   inversión (más de 3.005,06 €, art. 108 LIVA). La base va entera («sin prorratear») cuando su cuota es deducible total
//!   o parcialmente; si no te deduces nada, no va.
use crate::autonomo::{Autonomo, Modelo, Negativo};
use crate::casillas::Casillas;
use crate::eur::Eur;
use crate::fecha::{Fecha, Trimestre};
use crate::gasto::GastoCalc;
use crate::hechos::{Factura, Gasto, Operacion};
use crate::categorias::Origen;
use crate::iva::Iva;
use crate::m130::Memo;

/// La casilla del resultado: a ingresar si es positiva; si es negativa, a compensar o a devolver.
pub const RESULTADO: u32 = 71;

/// Los tipos y porcentajes que salen en el modelo aunque valgan 0: (casilla, valor).
const TIPOS_DEL_REGIMEN_GENERAL: [(u32, i64); 3] = [(2, 400), (5, 1000), (8, 2100)];

/// Lo que sale por el periodo entero: en una complementaria (con algo en la 70, lo ya ingresado, o en la 109, lo ya
/// devuelto), la 69, que suma lo de antes y lo de ahora; si no, la del resultado (71).
pub fn resultado_del_periodo(c: &Casillas) -> Eur {
    if (!c.v(70).es_cero() || !c.v(109).es_cero()) && c.contiene(69) { c.v(69) } else { c.v(RESULTADO) }
}

/// Uno de tus documentos: una factura emitida o un gasto.
#[derive(Debug, Clone, Copy)]
pub enum Doc<'a> {
    Factura(&'a Factura),
    Gasto(&'a Gasto),
}

impl Doc<'_> {
    /// La fecha que cuenta para los impuestos (en una factura, la de la operación).
    pub fn fecha(&self) -> Fecha {
        match self {
            Doc::Factura(f) => f.devengo(),
            Doc::Gasto(g) => g.fecha,
        }
    }
    pub fn id(&self) -> &str {
        match self {
            Doc::Factura(f) => &f.id,
            Doc::Gasto(g) => &g.id,
        }
    }
}

/// Lo que pone un documento en el 303: su base en la casilla `kb` y su cuota en la `kc` (0: sin cuota), al tipo `tipo`. Un
/// gasto de la UE o de fuera da dos: el IVA que autoliquidas (devengado) y el que te deduces.
#[derive(Debug, Clone)]
pub struct Apunte<'a> {
    pub doc: Doc<'a>,
    pub kb: u32,
    pub kc: u32,
    pub base: Eur,
    pub cuota: Eur,
    pub tipo: Iva,
}

/// Dónde va el IVA que te deduces de un gasto (base y cuota): interiores (y de fuera de la UE) o de la UE, corrientes o
/// bienes de inversión.
pub fn casillas_deducible(gc: &GastoCalc) -> (u32, u32) {
    match (gc.origen == Origen::Ue, gc.inversion_iva) {
        (false, false) => (28, 29),
        (false, true) => (30, 31),
        (true, false) => (36, 37),
        (true, true) => (38, 39),
    }
}

/// Lo que el 303 no sabe hacer con algo de tus datos: no va a ninguna casilla y hay que decirlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    /// Una línea con un tipo de IVA que no es de hoy (el 5 % de la luz de 2023, por ejemplo).
    TipoSinCasilla { factura: String, iva: Iva },
    /// Una factura sin decidir si es nacional, de la UE, de fuera o exenta.
    OperacionSinClasificar { factura: String },
}

impl Autonomo {
    /// Lo que no va al 303 de [desde, hasta] y hay que mirar a mano.
    pub fn avisos_303(&self, desde: Fecha, hasta: Fecha) -> Vec<Aviso> {
        let tipos = self.fuera(desde, hasta).into_iter().map(|(f, iva)| Aviso::TipoSinCasilla { factura: f.id.clone(), iva });
        let sin = self.facturas.iter().filter(|f| f.operacion == Operacion::SinClasificar && (desde..=hasta).contains(&f.devengo())).map(|f| Aviso::OperacionSinClasificar { factura: f.id.clone() });
        tipos.chain(sin).collect()
    }

    /// Las líneas de tus facturas nacionales de [desde, hasta] con un tipo de IVA que no es de hoy (`Iva::Otro`): no van al
    /// 303, y hay que decirlo. (la factura, el tipo)
    pub fn fuera(&self, desde: Fecha, hasta: Fecha) -> Vec<(&Factura, Iva)> {
        // (la rectificativa de una de otro periodo va entera a «modificación de bases y cuotas», con su tipo que sea)
        let nacionales = self.facturas.iter().filter(|f| f.operacion == Operacion::Nacional && (desde..=hasta).contains(&f.devengo()) && f.rectifica.as_ref().is_none_or(|r| (desde..=hasta).contains(&r.fecha)));
        nacionales.flat_map(|f| f.totales().desglose.into_iter().filter(|g| g.iva.casillas().is_none()).map(move |g| (f, g.iva))).collect()
    }

    /// Lo que ponen tus facturas y gastos de [desde, hasta] en el 303, documento a documento.
    pub fn apuntes_303(&self, desde: Fecha, hasta: Fecha) -> Vec<Apunte<'_>> {
        let mut v = Vec::new();
        for f in self.facturas.iter().filter(|f| (desde..=hasta).contains(&f.devengo())) {
            let doc = Doc::Factura(f);
            let t = f.totales();
            let mut apunte = |kb, kc, base, cuota, tipo| v.push(Apunte { doc, kb, kc, base, cuota, tipo });
            match f.operacion {
                Operacion::Nacional if f.rectifica.as_ref().is_some_and(|r| !(desde..=hasta).contains(&r.fecha)) => apunte(14, 15, t.base, t.cuota, Iva::Cero),
                Operacion::Nacional => {
                    for g in &t.desglose {
                        if let Some((kb, kc)) = g.iva.casillas() {
                            apunte(kb, kc, g.base, g.cuota, g.iva);
                        }
                    }
                }
                Operacion::Ue => apunte(59, 0, t.base, Eur::CERO, Iva::Cero),
                Operacion::Fuera => apunte(120, 0, t.base, Eur::CERO, Iva::Cero),
                Operacion::Exenta | Operacion::SinClasificar => {}
            }
        }
        for g in self.gastos.iter().filter(|g| (desde..=hasta).contains(&g.fecha)) {
            let doc = Doc::Gasto(g);
            let gc = self.calcula_gasto(g);
            let devengado = match gc.origen {
                Origen::Espana if !gc.cuota.es_cero() => None,
                Origen::Ue => Some((10, 11)),
                Origen::Fuera => Some((12, 13)),
                _ => continue,
            };
            if let Some((kb, kc)) = devengado {
                v.push(Apunte { doc, kb, kc, base: gc.base, cuota: gc.cuota, tipo: gc.iva });
            }
            if !gc.iva_ded.es_cero() {
                let (kb, kc) = casillas_deducible(&gc);
                v.push(Apunte { doc, kb, kc, base: gc.base, cuota: gc.iva_ded, tipo: gc.iva });
            }
        }
        v
    }

    /// Las casillas de IVA de [desde, hasta]: lo devengado de tus facturas y lo deducible de tus gastos.
    pub fn iva_periodo(&self, desde: Fecha, hasta: Fecha) -> Casillas {
        let mut c: Casillas = [1, 3, 4, 6, 7, 9, 10, 11, 12, 13, 14, 15, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 59, 60, 120, 122].into_iter().map(|k| (k, Eur::CERO)).collect();
        for (k, v) in TIPOS_DEL_REGIMEN_GENERAL {
            c.pon(k, Eur::de_centimos(v));
        }
        for a in self.apuntes_303(desde, hasta) {
            c.suma(a.kb, a.base);
            if a.kc > 0 {
                c.suma(a.kc, a.cuota);
            }
        }
        // Si una rectificativa deja negativa la base de un tipo, va a «modificación de bases y cuotas» (14-15): las casillas
        // de cada tipo no admiten negativos.
        for (b, q) in [(150, 152), (1, 3), (4, 6), (7, 9)] {
            let (vb, vq) = (c.v(b), c.v(q));
            if vb.es_negativo() || vq.es_negativo() {
                c.suma(14, vb);
                c.suma(15, vq);
                c.pon(b, Eur::CERO);
                c.pon(q, Eur::CERO);
            }
        }
        let c27: Eur = [152, 3, 6, 9, 11, 13, 15].into_iter().map(|k| c.v(k)).sum();
        c.pon(27, c27);
        let c45: Eur = [29, 31, 33, 35, 37, 39, 41, 42, 43, 44].into_iter().map(|k| c.v(k)).sum();
        c.pon(45, c45);
        c.pon(46, c27 - c45);
        c
    }

    /// Si un 303 negativo se pidió devolver o se dejó a compensar: según lo presentado o, si no, lo normal (devolver en el
    /// 4T, compensar en los demás).
    pub fn negativo_303(&self, anio: i32, q: Trimestre) -> Negativo {
        match self.presentados.get(&(anio, Modelo::M303, Some(q))).and_then(|p| p.negativo) {
            Some(n) => n,
            None if q == Trimestre::T4 => Negativo::Devolver,
            None => Negativo::Compensar,
        }
    }

    /// IVA pendiente de compensar al empezar el trimestre (casilla 110).
    pub(crate) fn pendiente_compensar(&self, anio: i32, q: Trimestre, memo: &mut Memo) -> Eur {
        let (py, pq) = q.anterior(anio);
        if self.primer_anio_con_apuntes().is_none_or(|p| py < p) && self.leido(Modelo::M303, py, pq).is_none() {
            return self.opciones.compensar_inicial;
        }
        let p = self.cuenta(Modelo::M303, py, pq, memo);
        let mut arrastre = p.v(87);
        let c71 = p.v(71);
        if c71.es_negativo() && self.negativo_303(py, pq) != Negativo::Devolver {
            arrastre -= c71;
        }
        arrastre
    }

    /// El 303 calculado con tus facturas y gastos.
    pub fn modelo_303(&self, anio: i32, q: Trimestre) -> Casillas {
        self.calcula_303(anio, q, &mut Memo::default())
    }

    pub(crate) fn calcula_303(&self, anio: i32, q: Trimestre, memo: &mut Memo) -> Casillas {
        let (desde, hasta) = q.periodo(anio);
        let mut c = self.iva_periodo(desde, hasta);
        let c64 = c.v(46);
        let c65 = Eur::from(100); // un porcentaje: 100,00
        // 65: el % de la cuota atribuible a la Administración del Estado (100,00); 66: la cuota atribuible.
        let c66 = c64.por(crate::eur::Pct::CIEN);
        let c77 = Eur::CERO;
        let c110 = self.pendiente_compensar(anio, q, memo);
        // 78: al compensar, como mucho 66 + 77 («la cuantía máxima posible»); si sale negativo y se pide devolver (en el 4T),
        // entero: «se consignará la totalidad del saldo a su favor, que deberá incluir el importe total de la casilla 110»
        // (instrucciones del 303, apartados 6 «Compensación» y 8 «Devolución»).
        let saldo = c66 + c77;
        let c78 = if saldo < c110 && self.negativo_303(anio, q) == Negativo::Devolver { c110 } else { c110.min(saldo.max(Eur::CERO)) };
        let c87 = c110 - c78;
        let c68 = Eur::CERO;
        let c69 = c66 + c77 - c78 + c68;
        let c70 = Eur::CERO;
        let c71 = c69 - c70;
        for (k, v) in [(64, c64), (65, c65), (66, c66), (77, c77), (110, c110), (78, c78), (87, c87), (68, c68), (69, c69), (70, c70), (71, c71)] {
            c.pon(k, v);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eur::Porcentaje;
    use crate::hechos::Linea;
    use crate::pruebas::{factura, fecha, gasto};
    use crate::categorias::Categoria;

    const T1: Trimestre = Trimestre::T1;

    /// Cada documento, en su casilla: los de la UE y de fuera, con su IVA autoliquidado; la base deducible, entera.
    #[test]
    fn cada_documento_en_su_casilla() {
        let mut a = Autonomo::new();
        a.agrega_factura(factura("2026-04-10", Operacion::Nacional, 1000, 21));
        a.agrega_factura(factura("2026-05-10", Operacion::Ue, 500, 21));
        a.agrega_factura(factura("2026-06-10", Operacion::Fuera, 300, 21));
        a.agrega_gasto(gasto("2026-04-02", Origen::Espana, 100, 21));
        a.agrega_gasto(Gasto { categoria: Categoria::Vehiculo, ..gasto("2026-04-03", Origen::Espana, 200, 21) });
        a.agrega_gasto(Gasto { iva_no_deducible: true, ..gasto("2026-04-04", Origen::Espana, 10, 21) });
        a.agrega_gasto(gasto("2026-05-02", Origen::Ue, 50, 21));
        a.agrega_gasto(gasto("2026-05-03", Origen::Fuera, 20, 21));
        let c = a.iva_periodo(fecha("2026-04-01"), fecha("2026-06-30"));
        let e = |x: f64| Eur::de_f64(x);
        assert_eq!((c.v(7), c.v(9), c.v(59), c.v(120)), (e(1000.0), e(210.0), e(500.0), e(300.0)));
        assert_eq!((c.v(10), c.v(11), c.v(12), c.v(13)), (e(50.0), e(10.5), e(20.0), e(4.2)));
        assert_eq!(c.v(27), e(224.7));
        // El coche, al 50 %: su base entera y la mitad de la cuota; el tique sin tu NIF no entra; el de fuera de la UE, como
        // interior.
        assert_eq!((c.v(28), c.v(29)), (e(320.0), e(21.0 + 21.0 + 4.2)));
        assert_eq!((c.v(36), c.v(37)), (e(50.0), e(10.5)));
        assert_eq!(c.v(46), e(224.7 - 46.2 - 10.5));
    }

    /// Cada tipo de IVA, en sus casillas: el 0 % en la 150-152 (como dicen las instrucciones); un tipo que no existe hoy (el
    /// 5 %) no va a ninguna, ni a la del 21 %, y se dice.
    #[test]
    fn cada_tipo_en_sus_casillas() {
        let l = |p: i32, iva: i32| Linea { concepto: "x".into(), base: Eur::from(p), iva: Iva::de_pct(iva.pct()) };
        let mut a = Autonomo::new();
        let mut f = factura("2026-02-01", Operacion::Nacional, 0, 21);
        f.lineas = vec![l(1000, 21), l(500, 0), l(200, 10), l(100, 4)];
        a.agrega_factura(f);
        let (d, h) = (fecha("2026-01-01"), fecha("2026-03-31"));
        let c = a.iva_periodo(d, h);
        let e = |x: i32| Eur::from(x);
        assert_eq!((c.v(7), c.v(9), c.v(150), c.v(152), c.v(4), c.v(6), c.v(1), c.v(3)), (e(1000), e(210), e(500), e(0), e(200), e(20), e(100), e(4)));
        assert!(a.fuera(d, h).is_empty());
        let mut f = factura("2026-03-01", Operacion::Nacional, 0, 21);
        f.lineas = vec![l(1000, 5)];
        a.agrega_factura(f);
        let c = a.iva_periodo(d, h);
        assert_eq!((c.v(7), c.v(9), c.v(27)), (e(1000), e(210), e(234)), "el 5 % no va al 21 %");
        let fuera = a.fuera(d, h);
        assert_eq!(fuera.iter().map(|(f, t)| (f.fecha.to_string(), *t)).collect::<Vec<_>>(), [("2026-03-01".to_string(), Iva::Otro(5.pct()))]);
    }

    /// Lo pendiente de compensar: se aplica como mucho lo que sale a ingresar; en el 4T, si se pide devolver, entero.
    #[test]
    fn compensar_y_devolver() {
        let mut a = Autonomo::new();
        let e = |x: f64| Eur::de_f64(x);
        let (q2, q3, q4) = (Trimestre::T2, Trimestre::T3, Trimestre::T4);
        // 1T: 210 € de IVA de gastos → −210, a compensar.
        a.agrega_gasto(gasto("2026-02-01", Origen::Espana, 1000, 21));
        assert_eq!(a.modelo_303(2026, T1).v(71), e(-210.0));
        // 2T: 21 € a ingresar: se aplican 21 de los 210.
        a.agrega_factura(factura("2026-05-01", Operacion::Nacional, 100, 21));
        let c = a.modelo_303(2026, q2);
        assert_eq!((c.v(110), c.v(78), c.v(87), c.v(71)), (e(210.0), e(21.0), e(189.0), e(0.0)));
        // 3T: sale negativo: no se aplica nada y pasa entero.
        a.agrega_gasto(gasto("2026-08-01", Origen::Espana, 100, 21));
        let c = a.modelo_303(2026, q3);
        assert_eq!((c.v(110), c.v(78), c.v(87), c.v(71)), (e(189.0), e(0.0), e(189.0), e(-21.0)));
        // 4T: −10,50 y se pide devolver: con los 210 pendientes.
        a.agrega_gasto(gasto("2026-11-01", Origen::Espana, 50, 21));
        let c = a.modelo_303(2026, q4);
        assert_eq!((c.v(110), c.v(78), c.v(87), c.v(71)), (e(210.0), e(210.0), e(0.0), e(-220.5)));
        assert_eq!(a.negativo_303(2026, q4), Negativo::Devolver);
    }

    /// Una rectificativa de otro periodo va a «modificación de bases y cuotas» (14-15).
    #[test]
    fn rectificativa_de_otro_periodo() {
        use crate::hechos::Rectifica;
        let mut a = Autonomo::new();
        let mut r = factura("2026-05-10", Operacion::Nacional, -100, 21);
        r.rectifica = Some(Rectifica { numero: "1".into(), fecha: fecha("2026-01-15") });
        a.agrega_factura(r);
        let c = a.iva_periodo(fecha("2026-04-01"), fecha("2026-06-30"));
        assert_eq!((c.v(14), c.v(15), c.v(7), c.v(9)), (Eur::from(-100), Eur::from(-21), Eur::CERO, Eur::CERO));
        assert_eq!(c.v(27), Eur::from(-21));
    }

    #[test]
    fn el_resultado_de_una_complementaria() {
        let c: Casillas = [(69, Eur::from(50)), (70, Eur::from(30)), (71, Eur::from(20))].into_iter().collect();
        assert_eq!(resultado_del_periodo(&c), Eur::from(50));
        let c: Casillas = [(69, Eur::from(20)), (71, Eur::from(20))].into_iter().collect();
        assert_eq!(resultado_del_periodo(&c), Eur::from(20));
    }
}
