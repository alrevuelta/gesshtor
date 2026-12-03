//! Lo que saldría en la Renta del año en curso, que aún no tiene: solo con sueldo (por tus nóminas apuntadas, como
//! «¿Te retienen bien?»); se ve en «Años», al abrir ese año. Y lo que conviene apartar para el IRPF por lo que
//! llevas ganado, también con actividad (`apartar`); se ve en Inicio.
use super::anio::{self, Detalle};
use super::empleo;
use crate::dominio::Datos;
use crate::dominio::fmt;
use crate::hacienda;

/// Lo que saldría en la Renta del año.
#[derive(Debug, Clone, PartialEq)]
pub enum Prevision {
    /// > 0 a pagar, < 0 a devolver (redondeado a la decena), y con qué se ha calculado.
    Estimada { resultado: f64, supuestos: String },
    /// No se puede estimar: por qué.
    NoSe(String),
}

/// Lo que saldría en la Renta: solo con sueldo (por tus nóminas apuntadas, como «¿Te retienen bien?»).
pub fn prevision(d: &Datos, y: i32, det: &Detalle) -> Prevision {
    let (ini, fin) = hacienda::plazo_renta(y);
    let cuando = format!("la Renta de {y} se presenta del {} al {}", fmt::fecha_corta(&ini), fmt::fecha_corta(&fin));
    if det.anio.actividad.is_some() || det.cuota.is_some() || !anio::presentados130(d, y).is_empty() {
        return Prevision::NoSe(format!("Con actividad de autónomo la app aún no la estima: sale al hacerla ({cuando})."));
    }
    let meses = empleo::meses_sueldo(d, &empleo::empleo_anio(d, y));
    match empleo::retencion(d, &meses, y) {
        Some(r) => Prevision::Estimada { resultado: r.renta(), supuestos: r.supuestos(y) },
        None if det.nomina.as_ref().is_some_and(|n| n.con_nomina > 0) => {
            Prevision::NoSe("Para estimarla, apunta tus nóminas en Empleo: lo que te retienen solo viene en ellas.".into())
        }
        None => Prevision::NoSe(format!("Aún no hay ingresos de {y} con los que estimarla.")),
    }
}

/// Lo que te toca de IRPF por lo que llevas ganado este año, frente a lo que ya has adelantado (lo retenido en tus
/// nóminas y por tus clientes y tus 130 presentados): lo que te falta y conviene ir apartando.
#[derive(Debug, Clone, PartialEq)]
pub struct Apartar {
    /// Lo que te falta (< 0: llevas adelantado de más).
    pub falta: f64,
    /// Con nómina y actividad: sin las reducciones de cada una (la app no las cruza), así que es lo más que te
    /// tocaría.
    pub como_mucho: bool,
    /// Sin tus nóminas apuntadas no se sabe lo que te retiene tu empresa: se cuenta con que te retiene lo que le toca a
    /// tu sueldo solo (esto, hasta hoy), y lo que falta es lo que añade lo demás encima.
    pub retencion_supuesta: Option<f64>,
    /// El año de las reglas con que se ha calculado (si no tiene las del año, las del último que tiene).
    pub reglas: i32,
}

/// Tu sueldo del año hasta hoy, como sale en la cuenta del año (`Reparto`): el bruto, tu Seguridad Social y lo que te
/// han retenido (None: no se sabe, porque no están tus nóminas apuntadas; lo dice la Seguridad Social, sin él).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sueldo {
    pub bruto: f64,
    pub ss: f64,
    pub retenido: Option<f64>,
}

/// La parte del año que ha pasado a `hoy` (1 en un año acabado). En enero, como si hubiera pasado un mes entero: con
/// pocos días, una factura grande haría parecer el año enorme.
fn parte_del_anio(y: i32, hoy: &str) -> f64 {
    if fmt::anio_de(hoy) != y {
        return 1.0;
    }
    let ini = format!("{y}-01-01");
    let dias = (fmt::dias_entre(&ini, hoy) + 1) as f64;
    let total = fmt::dias_entre(&ini, &format!("{}-01-01", y + 1)) as f64;
    (dias / total).clamp(1.0 / 12.0, 1.0)
}

/// Lo que le toca retener a tu empresa por tu sueldo del año `y` hasta `hoy` (`bruto` y tu Seguridad Social `ss`,
/// lo de hasta hoy): el IRPF de ese sueldo llevado al año entero, en la parte del año que ha pasado (como lo cuenta
/// `apartar`). Para cuando no se sabe lo que te retiene, porque no están tus nóminas apuntadas.
pub fn retencion_justa(d: &Datos, y: i32, hoy: &str, bruto: f64, ss: f64) -> f64 {
    use crate::hacienda::irpf;
    let f = parte_del_anio(y, hoy);
    let reglas = irpf::reglas(y, empleo::comunidad(d, y).map_or("", |c| c.0));
    crate::dominio::fmt::r2(irpf::cuota_sueldo(&reglas, bruto / f, ss / f).total * f)
}

/// Lo que conviene apartar para el IRPF del año `y` a fecha de `hoy`, por lo que llevas ganado (tu actividad, de tus
/// facturas y gastos hasta hoy; tu `sueldo`, el de la cuenta del año): el IRPF de todo el año si sigues así (lo de
/// hasta hoy, llevado al año entero), en la parte del año que ha pasado, menos lo adelantado. Así el tipo es el de tu
/// año y no el de unos pocos meses (con menos ingresos, el mínimo personal y los tramos bajos lo harían parecer
/// menor).
/// - Solo actividad: su IRPF, como en la calculadora.
/// - Nómina y actividad: todo a la escala, sin las reducciones de cada una («como mucho»). Si no se sabe lo que te
///   retiene tu empresa, se cuenta con que te retiene lo que le toca a tu sueldo solo.
/// - Solo sueldo: lo que dice «¿Te retienen bien?» (`prevision`, con tus nóminas apuntadas), en esa parte del año; sin
///   ellas, nada (no se sabe lo retenido, y tu empresa ya lo hace).
///
/// Sin el ahorro, los alquileres ni tus mínimos y deducciones familiares. Nada si ese año ya tiene Renta o si no hay
/// ingresos.
pub fn apartar(d: &Datos, y: i32, hoy: &str, sueldo: Option<Sueldo>) -> Option<Apartar> {
    use crate::dominio::fmt::{r2, DIF};
    use crate::hacienda::irpf;
    if super::renta_de(d, y).is_some() {
        return None;
    }
    let f = parte_del_anio(y, hoy);
    let comunidad = empleo::comunidad(d, y).map_or("", |c| c.0);
    let reglas = irpf::reglas(y, comunidad);
    let a = irpf::irpf_acumulado(d, y, hoy);
    let sueldo = sueldo.filter(|s| s.bruto > DIF);
    let nada = Apartar { falta: 0.0, como_mucho: false, retencion_supuesta: None, reglas: reglas.anio };
    if a.ingresos.abs() <= DIF {
        // Solo con sueldo (o nada): con tus nóminas apuntadas, lo de «¿Te retienen bien?».
        return match (sueldo, prevision(d, y, &anio::detalle(d, y))) {
            (Some(s), Prevision::Estimada { resultado, .. }) if s.retenido.is_some() => Some(Apartar { falta: r2(resultado * f), ..nada }),
            _ => None,
        };
    }
    // El rendimiento de la actividad, con tu cuota de autónomo y sin la difícil justificación (va aparte, una vez).
    let rendimiento = r2(a.ingresos - a.gastos + a.gdj);
    let fracc: f64 = anio::presentados130(d, y).iter().filter_map(|x| x.1).filter(|x| *x > DIF).sum();
    let Some(s) = sueldo else {
        let anual = irpf::cuota_actividad_con(&reglas, rendimiento / f, d.fiscal.gdj).3.total;
        return Some(Apartar { falta: r2(anual * f - fracc - a.retenciones), ..nada });
    };
    // Las dos cosas: todo a la escala, sin las reducciones del trabajo ni la de la actividad.
    let act = rendimiento / f;
    let (pct, max) = irpf::gdj_reglas(reglas.anio);
    let gdj = if d.fiscal.gdj && act > 0.0 { (act * pct / 100.0).min(max) } else { 0.0 };
    let base = ((s.bruto - s.ss) / f + act - gdj).max(0.0);
    let (estatal, autonomica) = irpf::cuota_general(&reglas, base);
    let supuesta = s.retenido.is_none().then(|| retencion_justa(d, y, hoy, s.bruto, s.ss));
    let retenido = s.retenido.or(supuesta).unwrap_or(0.0);
    let falta = r2((estatal + autonomica) * f - retenido - fracc - a.retenciones);
    Some(Apartar { falta, como_mucho: true, retencion_supuesta: supuesta, ..nada })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dominio::{Gasto, Nomina};

    #[test]
    fn con_nominas_se_estima_y_con_actividad_no() {
        let y = fmt::anio_actual();
        let mut d = Datos::default();
        let prev = |d: &Datos| prevision(d, y, &anio::detalle(d, y));
        assert!(matches!(prev(&d), Prevision::NoSe(t) if t.starts_with("Aún no hay ingresos")));
        // Solo nóminas apuntadas: la Renta se estima.
        for mes in 1..=2 {
            d.nominas.push(Nomina { id: format!("n{mes}"), anio: y, empresa: "Una".into(), mes, dinerario: 2500.0, retenciones: 300.0, ss: 160.0, ..Default::default() });
        }
        let Prevision::Estimada { supuestos, .. } = prev(&d) else { panic!("{:?}", prev(&d)) };
        assert!(supuestos.starts_with("Calculado para"), "{supuestos}");
        // Con actividad de autónomo no se estima.
        d.gastos.push(Gasto { id: "g".into(), fecha: format!("{y}-01-15"), categoria: "ss".into(), base: crate::dominio::Num::de(300.0), ..Default::default() });
        assert!(matches!(prev(&d), Prevision::NoSe(t) if t.starts_with("Con actividad de autónomo")), "{:?}", prev(&d));
    }

    /// Con lo mismo cada mes, lo que conviene apartar crece con el año: el 31 de diciembre, justo el IRPF del año (el
    /// de la calculadora) menos lo adelantado; a finales de marzo, en torno a la cuarta parte (como si el año acabara
    /// entonces sería mucho menos: el mínimo personal y los tramos bajos se lo comerían). Con nómina y actividad, «como
    /// mucho». Con Renta, nada.
    #[test]
    fn apartar_crece_con_el_anio() {
        use crate::dominio::{Factura, Linea, Num};
        use crate::informe::Renta;
        use crate::hacienda::irpf;
        let mut d = Datos::default();
        d.fiscal.gdj = true;
        let facturas = |d: &mut Datos, retencion: f64| {
            d.facturas.clear();
            for mes in 1..=12 {
                let linea = Linea { concepto: "x".into(), cantidad: Num::de(1.0), precio: Num::de(3000.0), iva: Num::de(21.0) };
                d.facturas.push(crate::dominio::Factura { estado: "emitida".into(), numero: format!("F-{mes}"), fecha: format!("2025-{mes:02}-15"), operacion: "nacional".into(), lineas: vec![linea], retencion: Num::de(retencion), ..Factura::default() });
            }
        };
        facturas(&mut d, 0.0);
        let falta = |d: &Datos, hoy: &str| apartar(d, 2025, hoy, None).unwrap().falta;
        let reglas = irpf::reglas(2025, "");
        let anual = irpf::cuota_actividad_con(&reglas, 36000.0, true).3.total;
        assert!((falta(&d, "2025-12-31") - anual).abs() < 0.01, "{} {anual}", falta(&d, "2025-12-31"));
        let marzo = falta(&d, "2025-03-31");
        let si_acabara = irpf::cuota_actividad_con(&reglas, 9000.0, true).3.total;
        assert!(marzo > 0.2 * anual && marzo < 0.3 * anual && marzo > 3.0 * si_acabara, "{marzo} {anual} {si_acabara}");
        assert!(!apartar(&d, 2025, "2025-03-31", None).unwrap().como_mucho);
        // Lo que te retienen tus clientes ya está adelantado.
        facturas(&mut d, 15.0);
        assert!((falta(&d, "2025-12-31") - (anual - 5400.0)).abs() < 0.01);
        // Con nómina también: lo más que te tocaría, con lo que te han retenido en ella.
        let sueldo = Sueldo { bruto: 2000.0, ss: 130.0, retenido: Some(200.0) };
        let x = apartar(&d, 2025, "2025-12-31", Some(sueldo)).unwrap();
        assert!(x.como_mucho && x.retencion_supuesta.is_none() && x.falta > anual - 5400.0, "con más ingresos, falta más: {x:?}");
        // Con la Renta de ese año, ya no hace falta.
        d.lecturas.rentas.insert(2025, Renta::default());
        assert!(apartar(&d, 2025, "2025-12-31", Some(sueldo)).is_none());
    }

    /// Con un buen sueldo (sin las nóminas apuntadas: lo retenido no se sabe) y una actividad encima, la actividad va a
    /// los tramos altos: falta mucho más que con la actividad sola, contando con que tu empresa te retiene lo que le
    /// toca a tu sueldo solo. Como en el caso que lo destapó: unos 37.700 € de sueldo y 34.200 € facturados.
    #[test]
    fn con_sueldo_la_actividad_paga_mas() {
        use crate::dominio::{Factura, Linea, Num};
        use crate::hacienda::irpf;
        let mut d = Datos::default();
        for mes in 1..=11 {
            let linea = Linea { concepto: "x".into(), cantidad: Num::de(1.0), precio: Num::de(3108.0), iva: Num::de(21.0) };
            d.facturas.push(Factura { estado: "emitida".into(), numero: format!("F-{mes}"), fecha: format!("2025-{mes:02}-15"), operacion: "nacional".into(), lineas: vec![linea], ..Factura::default() });
        }
        let hoy = "2025-12-03";
        let sola = apartar(&d, 2025, hoy, None).unwrap();
        let sueldo = Sueldo { bruto: 37_662.24, ss: 2_400.0, retenido: None };
        let x = apartar(&d, 2025, hoy, Some(sueldo)).unwrap();
        // Lo que se supone retenido: el IRPF de tu sueldo solo, en la parte del año que ha pasado.
        let f = parte_del_anio(2025, hoy);
        let solo_sueldo = irpf::cuota_sueldo(&irpf::reglas(2025, ""), sueldo.bruto / f, sueldo.ss / f).total * f;
        assert!((x.retencion_supuesta.unwrap() - solo_sueldo).abs() < 0.01, "{x:?}");
        assert!(x.como_mucho && x.falta > sola.falta + 3000.0 && x.falta > 10_000.0, "con sueldo, {x:?}; sola, {sola:?}");
    }
}
