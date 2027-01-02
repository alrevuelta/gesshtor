//! Modelo 130 · el pago fraccionado del IRPF de la actividad, cada trimestre.
//!
//! Se calcula con lo acumulado desde el 1 de enero, y los trimestres se encadenan (casillas 05 y 15, con los 130
//! anteriores del año que tocaba presentar). Según las instrucciones oficiales del 130 (sede.agenciatributaria.gob.es →
//! IRPF → Modelo 130 → Instrucciones), que se citan en cada casilla. Quien factura casi todo con retención se libra
//! (`exento`).
use crate::autonomo::{Autonomo, Exento130, Modelo};
use crate::casillas::Casillas;
use crate::eur::{Eur, Pct};
use crate::fecha::Trimestre;
use crate::irpf::{gdj_reglas_130, Acumulado};
use std::collections::HashMap;

/// Lo que ya se sabe que cuenta de cada trimestre, para no repetir la cadena de trimestres: cada uno arrastra lo de los
/// anteriores (lo pendiente de compensar del 303, los pagos anteriores del 130).
#[derive(Debug, Default)]
pub(crate) struct Memo(HashMap<(Modelo, i32, Trimestre), Casillas>);

/// La casilla del resultado: lo que sale a ingresar.
pub const RESULTADO: u32 = 19;

/// Lo que sale por el trimestre entero: en una complementaria (con algo en la 18, lo ya ingresado), la 17, que suma lo
/// de antes y lo de ahora; si no, la del resultado (19).
pub fn resultado_del_trimestre(c: &Casillas) -> Eur {
    if !c.v(18).es_cero() && c.contiene(17) { c.v(17) } else { c.v(RESULTADO) }
}

/// Minoración de la casilla 13 según el rendimiento neto del año anterior (art. 110.3.c RIRPF): 100 € hasta 9.000 €, 75 €
/// hasta 10.000 €, 50 € hasta 11.000 € y 25 € hasta 12.000 €. Puede dejar la 14 en negativo, y ese negativo se resta en
/// los trimestres siguientes (casilla 15).
pub fn minoracion(rn: Option<Eur>) -> Eur {
    match rn {
        None => Eur::CERO,
        Some(x) if x <= Eur::de_euros(9000) => Eur::de_euros(100),
        Some(x) if x <= Eur::de_euros(10000) => Eur::de_euros(75),
        Some(x) if x <= Eur::de_euros(11000) => Eur::de_euros(50),
        Some(x) if x <= Eur::de_euros(12000) => Eur::de_euros(25),
        Some(_) => Eur::CERO,
    }
}

/// El rendimiento neto del año anterior (para la casilla 13) y de dónde sale.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RnAnterior {
    pub valor: Option<Eur>,
    pub origen: OrigenRn,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OrigenRn {
    /// Lo has escrito a mano.
    Escrito,
    /// De tu Renta del año anterior (casilla 0224).
    Renta,
    /// Empezaste la actividad ese año: el anterior cuenta como 0.
    Alta,
    /// Calculado con tus datos del año anterior.
    Calculado,
    /// No se sabe.
    #[default]
    NoSe,
}

/// Si se libra del 130: con el 70 % o más de los ingresos del año anterior con retención.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exento {
    pub exento: bool,
    /// % de ingresos con retención.
    pub pct: Pct,
    /// Con qué ingresos se ha mirado.
    pub por_que: PorQue,
    /// Sin datos del año anterior: lo que saldría con el trimestre.
    pub sugerido: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PorQue {
    /// Con los del año anterior.
    AnioAnterior,
    /// Con los del trimestre, por ser el primer año de actividad.
    Trimestre,
    /// Con los del trimestre, porque no hay datos del año anterior (y no es el primero).
    TrimestreSinAnterior,
    /// No hay ingresos con los que mirarlo.
    #[default]
    SinDatos,
}

/// `con` es al menos el 70 % de `ing`, en céntimos exactos.
fn al_menos_70(con: Eur, ing: Eur) -> bool {
    con.centimos() as i128 * 100 >= ing.centimos() as i128 * 70
}

/// Qué % es `con` de `ing`, a la centésima.
fn porcentaje(con: Eur, ing: Eur) -> Pct {
    Pct::de_centesimas(crate::eur::divide_redondeando(con.centimos() as i128 * 10_000, ing.centimos() as i128).clamp(0, u32::MAX as i64) as u32)
}

impl Autonomo {
    /// Lo acumulado desde el 1 de enero hasta el final del trimestre `q`, con los gastos de difícil justificación que lleva
    /// el 130 de ese trimestre (`gdj_reglas_130`).
    pub fn acumulado_130(&self, anio: i32, q: Trimestre) -> Acumulado {
        self.acumulado_con(anio, q.periodo(anio).1, gdj_reglas_130(anio, q))
    }

    /// ¿El de difícil justificación se resta también en los 130? Por defecto no (ver `Opciones::gdj_en_130`).
    pub fn gdj_en_130(&self) -> bool {
        self.opciones.gdj && self.opciones.gdj_en_130
    }

    /// El que cuenta de un trimestre: el presentado si se ha leído su PDF; si no, el calculado.
    pub(crate) fn cuenta(&self, modelo: Modelo, anio: i32, q: Trimestre, memo: &mut Memo) -> Casillas {
        if let Some(c) = memo.0.get(&(modelo, anio, q)) {
            return c.clone();
        }
        let c = match self.leido(modelo, anio, q) {
            Some(l) => l.clone(),
            None => match modelo {
                Modelo::M303 => self.calcula_303(anio, q, memo),
                _ => self.calcula_130(anio, q, memo),
            },
        };
        memo.0.insert((modelo, anio, q), c.clone());
        c
    }

    /// El de un trimestre que cuenta para encadenar los siguientes: el presentado si se ha dado su PDF (`Presentado::casillas`);
    /// si no, el calculado con tus facturas y gastos.
    pub fn que_cuenta(&self, modelo: Modelo, anio: i32, q: Trimestre) -> Casillas {
        self.cuenta(modelo, anio, q, &mut Memo::default())
    }

    /// El 130 calculado con tus facturas y gastos.
    pub fn modelo_130(&self, anio: i32, q: Trimestre) -> Casillas {
        self.calcula_130(anio, q, &mut Memo::default())
    }

    pub(crate) fn calcula_130(&self, anio: i32, q: Trimestre, memo: &mut Memo) -> Casillas {
        let a = self.acumulado_130(anio, q);
        let c1 = a.ingresos;
        let c2 = if self.gdj_en_130() { a.gastos } else { a.gastos - a.gdj };
        let c3 = c1 - c2;
        // 04: «el 20 por 100 del importe de la casilla 03»; si es negativa, cero.
        let c4 = if c3.es_positivo() { c3.por(Pct::de_centesimas(2000)) } else { Eur::CERO };
        // 05: «la suma de las cantidades positivas consignadas en la casilla 07» de los 130 anteriores del año, «minorada
        // en el importe de la suma de las cantidades consignadas en la casilla 16».
        // 15: los negativos de la casilla 19 de los 130 anteriores del año «que no hubieran sido deducidos», como mucho lo
        // positivo de la 14. Solo cuentan los 130 que tocaba presentar (`obligado_130`): uno calculado de antes del alta o
        // de cuando estabas de baja no se presentó y no deja nada.
        let (mut c5, mut pendiente) = (Eur::CERO, Eur::CERO);
        for k in q.previos().filter(|&k| self.obligado_130(anio, k)) {
            let p = self.cuenta(Modelo::M130, anio, k, memo);
            if p.v(7).es_positivo() {
                c5 += p.v(7) - p.v(16);
            }
            if p.v(19).es_negativo() {
                pendiente -= p.v(19);
            }
            pendiente -= p.v(15);
        }
        // 06: las retenciones de tus facturas, también desde el 1 de enero.
        let c6 = a.retenciones;
        let c7 = c4 - c5 - c6;
        let (c8, c9, c10, c11) = (Eur::CERO, Eur::CERO, Eur::CERO, Eur::CERO);
        // 12: 07 + 11; «de obtenerse una cantidad negativa, consigne el número cero».
        let c12 = (c7 + c11).max(Eur::CERO);
        let c13 = minoracion(self.rn_anterior(anio).valor);
        let c14 = c12 - c13;
        let c15 = if c14.es_positivo() { c14.min(pendiente.max(Eur::CERO)) } else { Eur::CERO };
        let c16 = Eur::CERO;
        let c17 = c14 - c15 - c16;
        let c18 = Eur::CERO;
        let c19 = c17 - c18;
        [c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19].into_iter().zip(1..).map(|(v, k)| (k, v)).collect()
    }

    /// ¿Empezó la actividad ese año (o después)? Con la fecha de tu perfil.
    fn primer_anio_de_actividad(&self, anio: i32) -> bool {
        self.alta.is_some_and(|a| a.anio() >= anio)
    }

    /// El rendimiento neto del año anterior, el de la casilla 13: «los rendimientos netos [...] de la declaración de IRPF
    /// del ejercicio anterior (casillas 0224, 1479, 1553 y/o 1577)», y «si en el ejercicio anterior no se hubiese ejercido
    /// actividad económica alguna, [...] cero». Por orden: 1º lo escrito a mano; 2º tu Renta del año anterior, si tiene
    /// actividad; 3º si empezaste este año, 0; 4º lo que salga con tus datos del año pasado.
    pub fn rn_anterior(&self, anio: i32) -> RnAnterior {
        if let Some(&valor) = self.opciones.rn_anterior.get(&anio) {
            return RnAnterior { valor: Some(valor), origen: OrigenRn::Escrito };
        }
        if let Some(&neto) = self.rentas.get(&(anio - 1)) {
            return RnAnterior { valor: Some(neto), origen: OrigenRn::Renta };
        }
        if self.primer_anio_de_actividad(anio) {
            return RnAnterior { valor: Some(Eur::CERO), origen: OrigenRn::Alta };
        }
        let ant = self.acumulado(anio - 1, crate::fecha::Fecha::ymd(anio - 1, 12, 31));
        if ant.ingresos.es_positivo() {
            return RnAnterior { valor: Some(ant.rn), origen: OrigenRn::Calculado };
        }
        RnAnterior { valor: None, origen: OrigenRn::NoSe }
    }

    /// ¿Tocaba presentar el 130 de ese trimestre? Sí si consta presentado; si no, no antes del alta ni después de la baja
    /// (las fechas de tu perfil), ni de baja en tus 036, ni si te libras (`se_libra_130`).
    pub fn obligado_130(&self, anio: i32, q: Trimestre) -> bool {
        if self.consta(Modelo::M130, anio, Some(q)) {
            return true;
        }
        let (ini, fin) = q.periodo(anio);
        self.en_actividad(anio, q) && !self.de_baja(ini, fin) && !self.se_libra_130(anio, Some(q))
    }

    /// ¿Exento del 130? (70 % o más de los ingresos del año anterior con retención). En el primer año de actividad se mira
    /// el propio trimestre (`q` = `None`: sin trimestre).
    pub fn exento_130(&self, anio: i32, q: Option<Trimestre>) -> Exento {
        let primer = self.primer_anio_de_actividad(anio);
        let ant = self.acumulado(anio - 1, crate::fecha::Fecha::ymd(anio - 1, 12, 31));
        let (mut pct, mut por_que) = (None, PorQue::SinDatos);
        let mut cumple = false;
        if !primer && ant.ingresos.es_positivo() {
            pct = Some(porcentaje(ant.ingresos_con_ret, ant.ingresos));
            cumple = al_menos_70(ant.ingresos_con_ret, ant.ingresos);
            por_que = PorQue::AnioAnterior;
        } else if let Some(q) = q {
            let (desde, hasta) = q.periodo(anio);
            let (mut ing, mut con) = (Eur::CERO, Eur::CERO);
            for f in self.facturas.iter().filter(|f| (desde..=hasta).contains(&f.devengo())) {
                let t = f.totales();
                ing += t.base;
                if t.retencion.es_positivo() {
                    con += t.base;
                }
            }
            if ing.es_positivo() {
                pct = Some(porcentaje(con, ing));
                cumple = al_menos_70(con, ing);
                por_que = if primer { PorQue::Trimestre } else { PorQue::TrimestreSinAnterior };
            }
        }
        match pct {
            None => Exento { exento: false, pct: Pct::CERO, por_que: PorQue::SinDatos, sugerido: None },
            // Sin datos del año anterior (y no es el primer año) no se da por exento: mejor presentarlo de más.
            Some(pct) if por_que == PorQue::TrimestreSinAnterior => Exento { exento: false, pct, por_que, sugerido: Some(cumple) },
            Some(pct) => Exento { exento: cumple, pct, por_que, sugerido: None },
        }
    }

    /// ¿Se libra del 130 este trimestre? Respeta lo elegido a mano (`Opciones::exento_130`).
    pub fn se_libra_130(&self, anio: i32, q: Option<Trimestre>) -> bool {
        match self.opciones.exento_130 {
            Exento130::Si => true,
            Exento130::No => false,
            Exento130::Auto => self.exento_130(anio, q).exento,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autonomo::CambioCenso;
    use crate::eur::Porcentaje;
    use crate::fecha::Fecha;
    use crate::hechos::Operacion;
    use crate::pruebas::{factura, fecha};

    const T2: Trimestre = Trimestre::T2;
    const T3: Trimestre = Trimestre::T3;
    const T4: Trimestre = Trimestre::T4;

    /// Una factura sin IVA ni retención de 10.000 € en agosto de 2026.
    fn con_alta_en_agosto() -> Autonomo {
        let mut a = Autonomo::new();
        a.actividad(Some(fecha("2026-08-01")), None);
        a.agrega_factura(factura("2026-08-20", Operacion::Fuera, 10000, 0));
        a
    }

    /// Los trimestres de antes del alta no se presentan: no dejan negativos (la minoración) para el 3T.
    #[test]
    fn antes_del_alta_no_cuenta() {
        let a = con_alta_en_agosto();
        assert!(!a.obligado_130(2026, T2) && a.obligado_130(2026, T3));
        let c = a.modelo_130(2026, T3);
        let e = Eur::from;
        // Primer año: el anterior cuenta como 0 → 100 € de minoración; nada de 05 ni 15.
        assert_eq!((c.v(4), c.v(5), c.v(13), c.v(15), c.v(19)), (e(2000), e(0), e(100), e(0), e(1900)));
    }

    /// Los negativos solo vienen de 130 presentados: de baja en el 036 no se presentó nada y no deja nada en la 15.
    #[test]
    fn de_baja_no_deja_negativos() {
        let mut a = con_alta_en_agosto();
        a.actividad(Some(fecha("2023-01-01")), None);
        a.censo(vec![CambioCenso { fecha: fecha("2025-02-25"), alta: false }, CambioCenso { fecha: fecha("2026-08-01"), alta: true }]);
        a.opciones_mut().rn_anterior.insert(2026, Eur::from(8000));
        assert!(!a.obligado_130(2026, Trimestre::T1) && !a.obligado_130(2026, T2) && a.obligado_130(2026, T3));
        let c = a.modelo_130(2026, T4);
        assert_eq!((c.v(13), c.v(15)), (Eur::from(100), Eur::CERO));
    }

    /// La 02 cuadra con Gastos: el de difícil justificación se aplica solo en la Renta.
    #[test]
    fn la_02_va_sin_la_dificil_justificacion() {
        let mut a = con_alta_en_agosto();
        let e = Eur::from;
        let sin = a.modelo_130(2026, T3);
        assert_eq!((sin.v(2), sin.v(3), sin.v(4)), (e(0), e(10000), e(2000)));
        // La Renta de 2026 lleva el 10 % (DA 67.ª del RDL 43/2026); los 130 del 1T al 3T, el 5 % con que se presentaron.
        assert_eq!(a.acumulado(2026, Fecha::ymd(2026, 9, 30)).gdj, e(1000));
        assert_eq!(a.acumulado_130(2026, T3).gdj, e(500));
        // Quien lo tenga pedido para los 130 lo sigue teniendo.
        a.opciones_mut().gdj_en_130 = true;
        let con = a.modelo_130(2026, T3);
        assert_eq!((con.v(2), con.v(3), con.v(4)), (e(500), e(9500), e(1900)));
        // El del 4T, acumulado desde el 1 de enero, ya con el 10 %: «se tendrá en cuenta […] en el pago fraccionado
        // correspondiente al cuarto trimestre de 2026».
        let cuarto = a.modelo_130(2026, T4);
        assert_eq!((cuarto.v(2), cuarto.v(3), cuarto.v(4)), (e(1000), e(9000), e(1800)));
    }

    /// La casilla 13 sale de la Renta del año anterior (0224) antes que de la fecha de alta.
    #[test]
    fn minoracion_con_la_renta_anterior() {
        let mut a = con_alta_en_agosto();
        a.renta_presentada(2025, Eur::from(15000));
        let rn = a.rn_anterior(2026);
        assert_eq!((rn.valor, rn.origen), (Some(Eur::from(15000)), OrigenRn::Renta));
        assert_eq!(a.modelo_130(2026, T3).v(13), Eur::CERO);
        a.renta_presentada(2025, Eur::from(9500));
        assert_eq!(a.modelo_130(2026, T3).v(13), Eur::from(75));
    }

    #[test]
    fn minoracion_por_rendimiento() {
        assert_eq!(minoracion(None), Eur::CERO);
        assert_eq!(minoracion(Some(Eur::from(-5))), Eur::from(100));
        assert_eq!(minoracion(Some(Eur::from(10000))), Eur::from(75));
        assert_eq!(minoracion(Some(Eur::de_f64(12000.01))), Eur::CERO);
    }

    /// Quien factura el 70 % o más del año anterior con retención se libra; lo escrito a mano manda.
    #[test]
    fn exento_por_las_retenciones() {
        let mut a = Autonomo::new();
        a.actividad(Some(fecha("2020-01-01")), None);
        let mut f = factura("2025-03-01", Operacion::Nacional, 7000, 21);
        f.retencion = 15.pct();
        a.agrega_factura(f);
        a.agrega_factura(factura("2025-04-01", Operacion::Nacional, 3000, 21));
        let x = a.exento_130(2026, Some(T2));
        assert!(x.exento && x.pct == 70.pct() && x.por_que == PorQue::AnioAnterior);
        assert!(a.se_libra_130(2026, Some(T2)));
        a.opciones_mut().exento_130 = Exento130::No;
        assert!(!a.se_libra_130(2026, Some(T2)));
        // Con 6.999 de 10.000 con retención, no.
        let mut b = Autonomo::new();
        b.actividad(Some(fecha("2020-01-01")), None);
        let mut f = factura("2025-03-01", Operacion::Nacional, 6999, 21);
        f.retencion = 15.pct();
        b.agrega_factura(f);
        b.agrega_factura(factura("2025-04-01", Operacion::Nacional, 3001, 21));
        assert!(!b.exento_130(2026, Some(T2)).exento);
    }

    /// Los trimestres se encadenan: la 05 suma lo positivo de la 07 de los anteriores, y la 15 usa los negativos.
    #[test]
    fn los_trimestres_se_encadenan() {
        let mut a = Autonomo::new();
        a.actividad(Some(fecha("2020-01-01")), None);
        a.opciones_mut().rn_anterior.insert(2026, Eur::from(50000));
        a.agrega_factura(factura("2026-02-01", Operacion::Fuera, 10000, 0));
        a.agrega_factura(factura("2026-05-01", Operacion::Fuera, 10000, 0));
        let e = Eur::from;
        let q1 = a.modelo_130(2026, Trimestre::T1);
        assert_eq!((q1.v(4), q1.v(5), q1.v(7), q1.v(19)), (e(2000), e(0), e(2000), e(2000)));
        // 2T: acumulado 20.000 → 4.000 menos los 2.000 del 1T.
        let q2 = a.modelo_130(2026, T2);
        assert_eq!((q2.v(3), q2.v(4), q2.v(5), q2.v(7), q2.v(19)), (e(20000), e(4000), e(2000), e(2000), e(2000)));
    }
}
