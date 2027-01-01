//! «Inicio», en una columna y con poco color. Arriba, si los hay, lo que no se ha podido traer y tu certificado si
//! caduca pronto; y, en gris, unas líneas de ti: tu certificado (cuándo te caduca), tu alta de autónomo con su
//! actividad y tu empresa. Luego, lo que hay por presentar, como en Autónomo › Modelos (es el mismo componente, sin
//! «ya presentado»: Enter despliega sus casillas, `d` abre el trimestre entero en Modelos y `o` su PDF). Debajo, cómo
//! va tu año hasta hoy, en escalones como en Utilidades (lo que entró, − a dónde fue, = lo que te queda, sobre su
//! fondo), lo que conviene apartar para tu IRPF por lo que llevas ganado y cuánto pagas en impuestos y cotizaciones.
//! Abajo del todo, la carpeta de tus datos y la versión de la app (con su commit). Si no cabe todo, la lista de los
//! modelos se desplaza y se quita lo menos importante: cuánto pagas, lo de ti y, si ni así, la cuenta del año.
use crate::dominio::fmt::{self, eur, fecha_corta, DIF};
use crate::informe::inicio::{inicio, Inicio as Datos};
use crate::informe::prevision::{apartar, Apartar, Sueldo};
use crate::informe::reparto::{reparto, Reparto, ACTIVIDAD, AHORRO, OTRAS, SUELDO};
use crate::tui::impuestos_ahora::{Accion, Ahora};
use crate::tui::texto::{envolver, ruta_corta};
use crate::tui::widgets::{en_banda, escalon, guia, lo_que_pagas, tema, titulo_bloque};
use crate::tui::{cortar, Ctx, Pantalla};
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

#[derive(Default)]
pub struct Inicio {
    clave: Option<(u64, bool)>,
    i: Datos,
    /// El año en curso hasta hoy: lo generado, los impuestos y cotizaciones y lo que te queda.
    anio: Option<Reparto>,
    /// Lo que conviene apartar para el IRPF del año, por lo que llevas ganado.
    apartar: Option<Apartar>,
    /// El epígrafe del IAE de tu actividad, de tu última Renta con actividad.
    iae: String,
    /// Lo que hay por presentar y lo presentado del año en curso: lo mismo que en Autónomo › Modelos.
    modelos: Ahora,
}

/// Hasta dónde llegan las cifras, como en Utilidades: más lejos, quedan lejos de lo que son.
const FIN: u16 = 56;

/// Las filas que se le dejan como poco a la lista de los modelos (si tiene más).
const MIN_MODELOS: u16 = 6;

fn negrita() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// «hace 3 años y 7 meses», «dentro de 40 días»…
fn plazo_en_dias(dias: i64) -> String {
    let n = dias.abs();
    let txt = if n >= 365 {
        let (a, m) = (n / 365, (n % 365) / 30);
        let anios = if a == 1 { "1 año".to_string() } else { format!("{a} años") };
        if m > 0 { format!("{anios} y {m} {}", if m == 1 { "mes" } else { "meses" }) } else { anios }
    } else if n >= 60 {
        format!("{} meses", n / 30)
    } else if n == 1 {
        "1 día".into()
    } else {
        format!("{n} días")
    };
    if dias < 0 { format!("hace {txt}") } else { format!("dentro de {txt}") }
}

/// Lo de la fila de abajo en `ancho` columnas: «Tus datos: ~/Impuestos/ana» y «gesshtor 0.1.0 · 1a2b3c». Si no
/// cabe, la ruta se corta por delante (lo último es la carpeta de la persona) y, si ni así, sin la versión.
fn borde(ruta: &str, version: &str, ancho: usize) -> (String, Option<String>) {
    let version = format!("gesshtor {version}");
    let n = |s: &str| s.chars().count();
    // Con la versión, si a la ruta le quedan al menos 30 columnas (y 3 de aire entre las dos).
    let con_version = ancho.saturating_sub(3 + n(&version));
    let (libre, version) = if con_version >= 30 { (con_version, Some(version)) } else { (ancho, None) };
    let entera = format!("Tus datos: {ruta}");
    if n(&entera) <= libre {
        return (entera, version);
    }
    let cabe = libre.saturating_sub(n("Tus datos: …"));
    let cola: String = ruta.chars().skip(n(ruta).saturating_sub(cabe)).collect();
    (format!("Tus datos: …{cola}"), version)
}

/* ================= la cuenta del año ================= */

/// Una fila de Inicio: una línea o la de lo que te queda, sobre su fondo.
enum Fila {
    Linea(Line<'static>),
    Banda(Line<'static>, Color),
}

/// Un escalón de la cuenta del año: el signo («», «+», «−», «=»), qué es y la cifra.
type Escalon = (&'static str, String, f64);

/// La cuenta del año, como en Utilidades: lo que entró de cada sitio (sin el IVA, que es de Hacienda), los gastos
/// del negocio, la Seguridad Social y el IRPF, y lo que te queda. Lo de tu empresa por ti: si solo hay sueldo, como
/// en Utilidades (lo que le cuestas, − lo que paga ella = tu sueldo bruto); si hay más, ya fuera del sueldo bruto.
/// La primera fila, más las «+» y menos las «−», da lo que te queda (la última).
fn cuenta(r: &Reparto) -> Vec<Escalon> {
    let t = &r.total;
    let fuente = |n: &str| r.fuentes.iter().find(|f| f.nombre == n);
    let empresa = r.sueldo.map_or(0.0, |s| s.1);
    let solo = |n: &str| r.fuentes.len() == 1 && fuente(n).is_some();
    let mut v: Vec<Escalon> = Vec::new();
    let entra = |et: &str, x: f64, v: &mut Vec<Escalon>| {
        let signo = if v.is_empty() { "" } else { "+" };
        v.push((signo, et.to_string(), x));
    };
    for f in &r.fuentes {
        let x = fmt::r2(f.generado - f.iva);
        match f.nombre {
            SUELDO if solo(SUELDO) && empresa.abs() > DIF => {
                v.push(("", "coste para tu empresa".into(), x));
                v.push(("−", "Seguridad Social pagada por la empresa".into(), empresa));
                v.push(("=", "tu sueldo bruto".into(), fmt::r2(x - empresa)));
            }
            SUELDO => entra("tu sueldo bruto", fmt::r2(x - empresa), &mut v),
            ACTIVIDAD => entra("lo que has facturado", x, &mut v),
            OTRAS => entra("alquileres y otras", x, &mut v),
            AHORRO => entra("intereses, dividendos y ventas", x, &mut v),
            otra => entra(otra, x, &mut v),
        }
    }
    if t.gastos.abs() > DIF {
        v.push(("−", "gastos del negocio".into(), t.gastos));
        if solo(ACTIVIDAD) {
            v.push(("=", "lo que ganas".into(), fmt::r2(t.generado - t.iva - t.gastos)));
        }
    }
    let ss = fmt::r2(t.seguridad_social - empresa);
    // Con Renta, el IRPF de verdad; sin ella, lo adelantado (lo retenido en tu nómina, como en Utilidades).
    let et_ss = if solo(ACTIVIDAD) { "tu cuota de autónomo" } else { "Seguridad Social pagada por ti" };
    let et_irpf = if r.con_renta {
        "IRPF"
    } else if solo(SUELDO) {
        "IRPF pagado por ti"
    } else {
        "IRPF adelantado"
    };
    v.push(("−", et_ss.into(), ss));
    v.push(("−", et_irpf.into(), t.irpf));
    v.push(("=", "te queda".into(), t.queda));
    v
}

/// Cómo va el año en `fin` columnas: su título, los escalones (con tu cuota al mes debajo de la de autónomo), lo que
/// te queda, sobre su fondo (verde; rojo si es menos que nada), y lo que conviene apartar de ello para tu IRPF.
fn tu_anio(r: &Reparto, i: &Datos, ap: Option<&Apartar>, fin: u16) -> Vec<Fila> {
    let gris = tema::apagado();
    let mut v = vec![Fila::Linea(titulo_bloque(format!("tu {}, hasta hoy", r.y)))];
    let pasos = cuenta(r);
    let ultimo = pasos.len() - 1;
    for (k, (signo, et, x)) in pasos.into_iter().enumerate() {
        let fuerte = matches!(signo, "" | "=");
        if k == ultimo {
            let (c, fondo) = if x < -DIF { (tema::MAL, tema::mezcla(tema::MAL, tema::FONDO, 0.13)) } else { (tema::BIEN, tema::SUAVE_BIEN) };
            let mut l = en_banda(&et, eur(x), negrita().fg(c), fin);
            l.spans[0] = Span::styled("= ", gris);
            v.push(Fila::Banda(l, fondo));
            continue;
        }
        v.push(Fila::Linea(escalon(signo, &et, x, if fuerte { negrita() } else { Style::new() }, fin)));
        // Sin tus nóminas apuntadas, lo que te retiene tu empresa no está: se dice, con lo que sería más o menos.
        if et.starts_with("IRPF")
            && let Some(x) = ap.and_then(|a| a.retencion_supuesta)
        {
            v.push(Fila::Linea(Line::styled(format!("    sin lo retenido en tu nómina (≈ {}, si es lo justo)", eur(x)), gris)));
        }
        // Con solo algunas apuntadas, los demás meses van estimados.
        if et.starts_with("IRPF") && r.sin_apuntar.meses > 0 {
            v.push(Fila::Linea(Line::styled(format!("    estimado en parte: {} sin nómina apuntada", r.sin_apuntar.texto_meses()), gris)));
        }
        if et == "tu cuota de autónomo"
            && let Some((cuota, _)) = i.autonomo.as_ref().and_then(|a| a.cuota.as_ref())
        {
            let base = i.autonomo.as_ref().and_then(|a| a.cotizacion.base).map(|b| format!(" (base {})", eur(b))).unwrap_or_default();
            v.push(Fila::Linea(Line::styled(format!("    {} al mes{base}", eur(*cuota)), gris)));
        }
    }
    // Lo que te queda no es todo tuyo si lo adelantado no llega a lo que te tocará: eso, aparte.
    if let Some(a) = ap {
        let l = if a.falta > DIF {
            let et = if a.como_mucho { "  de ello, aparta para tu IRPF (como mucho)" } else { "  de ello, aparta para tu IRPF" };
            guia(Span::raw(et), format!("≈ {}", eur(a.falta)), Style::new().fg(tema::AVISO), fin)
        } else {
            Line::styled("  lo adelantado cubre el IRPF de lo que llevas ganado", gris)
        };
        v.push(Fila::Linea(l));
    }
    v
}

/// «pagas el 31 % en impuestos (12 %) y cotizaciones (19 %)», de lo que entró menos los gastos (si es algo y pagas
/// algo). Con lo que conviene apartar, con el IRPF que te tocará por lo ganado (no solo lo adelantado), y con «≈».
fn pagas(r: &Reparto, ap: Option<&Apartar>) -> Option<Line<'static>> {
    let t = &r.total;
    let irpf = ap.map_or(t.irpf, |a| (t.irpf + a.falta).max(0.0));
    if t.base() <= DIF || irpf + t.seguridad_social <= DIF {
        return None;
    }
    let mut l = lo_que_pagas(irpf, t.seguridad_social, t.base());
    if ap.is_some() {
        l.spans.insert(0, Span::styled("≈ ", tema::apagado()));
    }
    Some(l)
}

/* ================= lo de ti y lo que urge ================= */

/// Unas líneas de ti, en gris y cada una en una fila: tu certificado (si no caduca pronto: entonces va arriba), tu
/// alta de autónomo con su actividad (el IAE de tu última Renta o, si no, la de la Seguridad Social) y tu empresa.
fn de_ti(s: &Inicio, ctx: &Ctx, w: usize) -> Vec<Line<'static>> {
    let gris = tema::apagado();
    let mut v = Vec::new();
    if let Some(c) = ctx.certificado.as_deref().filter(|c| c.dias_para_caducar() >= 60) {
        v.push(format!("certificado de {} · te caduca el {}", c.nombre_completo(), fecha_corta(&c.caduca)));
    }
    if let Some(a) = s.i.autonomo.as_ref().filter(|a| !a.alta.is_empty() && a.baja.is_empty()) {
        let mut t = format!("de alta en autónomos desde el {}", fecha_corta(&a.alta));
        if !s.iae.is_empty() {
            t.push_str(&format!(" · IAE {}", s.iae));
        } else if let Some(x) = a.actividades.first().filter(|x| !x.cnae.trim().is_empty()) {
            t.push_str(&format!(" · CNAE {}", x.cnae.trim()));
        }
        v.push(t);
    }
    if let Some(n) = s.i.empleo.as_ref().filter(|n| s.i.empleo_ahora && !n.empresas.is_empty()) {
        v.push(format!("por cuenta ajena en {}", n.empresas.join(" y ")));
    }
    v.into_iter().map(|t| Line::styled(cortar(&t, w), gris)).collect()
}

/// Lo que no se ha podido traer la última vez (hasta 4 cosas), en MAL. Con poco sitio (`cortos`), cada una en una
/// fila, cortada si no cabe (lo de Hacienda y la Seguridad Social, entero, también está con «!», en los fallos).
fn errores(ctx: &Ctx, w: usize, cortos: bool) -> Vec<Line<'static>> {
    let Some((_, _, errores)) = ctx.sincronizado.as_ref().filter(|_| ctx.sincronizando.is_none()) else { return Vec::new() };
    if errores.is_empty() {
        return Vec::new();
    }
    let mal = Style::new().fg(tema::MAL);
    let mut v = vec![titulo_bloque("no se ha podido traer")];
    for e in errores.iter().take(4) {
        if cortos {
            v.push(Line::from(vec![Span::styled("✗ ", negrita().fg(tema::MAL)), Span::styled(cortar(e, w.saturating_sub(2)), mal)]));
        } else {
            v.extend(envolver(&[("✗".into(), negrita().fg(tema::MAL)), (e.clone(), mal)], w, 2));
        }
    }
    v
}

/// Tu certificado, si caduca en menos de 60 días (o ya caducó): cuándo y que lo renueves.
fn certificado(ctx: &Ctx, w: usize) -> Vec<Line<'static>> {
    let Some(c) = ctx.certificado.as_deref() else { return Vec::new() };
    let dias = c.dias_para_caducar();
    if dias >= 60 {
        return Vec::new();
    }
    let st = negrita().fg(if dias < 0 { tema::MAL } else { tema::AVISO });
    let verbo = if dias < 0 { "caducó" } else { "caduca" };
    let t = format!("El certificado te {verbo} el {} ({}): renuévalo en la web de la FNMT.", fecha_corta(&c.caduca), plazo_en_dias(dias));
    envolver(&[(t, st)], w, 0)
}

/// Pinta las filas desde arriba de `area` (lo que no quepa, fuera). Devuelve la fila siguiente.
fn pintar(f: &mut Frame, area: Rect, y: u16, filas: Vec<Fila>, fin: u16) -> u16 {
    let mut y = y;
    for fila in filas {
        let r = Rect { y, height: 1, ..area }.intersection(area);
        match fila {
            Fila::Linea(l) => f.render_widget(Paragraph::new(l), r),
            Fila::Banda(l, fondo) => {
                f.buffer_mut().set_style(Rect { width: (fin + 2).min(area.width), ..r }, Style::new().bg(fondo));
                f.render_widget(Paragraph::new(l), r);
            }
        }
        y += 1;
    }
    y
}

impl Inicio {
    /// Rehace lo calculado si han cambiado los datos o el certificado.
    fn preparar(&mut self, ctx: &Ctx) {
        let clave = (ctx.generacion, ctx.certificado.is_some());
        if self.clave.as_ref() != Some(&clave) {
            let d = &ctx.datos;
            let y = fmt::anio_actual();
            self.i = inicio(d, ctx.certificado.as_deref());
            let det = crate::informe::anio::detalle(d, y);
            let r = reparto(d, &det, None);
            // Tu sueldo, el de la cuenta; lo retenido, si están tus nóminas apuntadas (si no, no se sabe).
            let retenido = (!det.irpf.falta_nomina).then(|| det.irpf.nomina.unwrap_or(0.0));
            let sueldo = r.sueldo.map(|(bruto, _)| Sueldo { bruto, ss: r.tu_ss.0, retenido });
            self.apartar = apartar(d, y, &fmt::hoy(), sueldo);
            self.anio = (r.total.generado.abs() > 0.005).then_some(r);
            self.iae = d.lecturas.rentas.values().rev().find_map(|r| r.actividad.as_ref().map(|a| a.iae.trim().to_string()).filter(|x| !x.is_empty())).unwrap_or_default();
            // Los modelos del año en curso; sin la sección de Autónomo, solo lo de cualquiera.
            self.modelos.fijo = Some(y);
            self.modelos.solo_comunes = !crate::informe::situacion(d).autonomo;
            self.modelos.sin_presentado = true;
            self.clave = Some(clave);
        }
        self.modelos.preparar(ctx, &fmt::hoy());
    }
}

impl Pantalla for Inicio {
    fn titulo(&self) -> &'static str {
        "Inicio"
    }

    fn dibujar(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        self.preparar(ctx);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let hoy = fmt::hoy();
        let fin = area.width.saturating_sub(2).min(FIN);
        let w = fin as usize + 2;
        // Debajo de todo, la fila de tus datos, con una de aire encima.
        let alto = area.height.saturating_sub(2);
        let mut urge = errores(ctx, w, false);
        urge.extend(certificado(ctx, w));
        let modelos = self.modelos.alto(area.width, &hoy);
        // Arriba, lo urgente y unas líneas de ti; luego, los modelos; debajo, la cuenta del año y cuánto pagas. Si a
        // los modelos no les queda su sitio, se quita (de lo que menos importa a lo que más) cuánto pagas, lo de ti
        // y la cuenta; y si ni así, lo que no se ha podido traer va en una fila cada cosa.
        let mut ti = de_ti(self, ctx, w);
        let (mut cuenta, mut pagas) = match &self.anio {
            Some(r) => (tu_anio(r, &self.i, self.apartar.as_ref(), fin), pagas(r, self.apartar.as_ref()).into_iter().collect()),
            None => (Vec::new(), Vec::new()),
        };
        let bloque = |n: usize| if n > 0 { n as u16 + 1 } else { 0 };
        let falta = |urge: &[Line], ti: &[Line], cuenta: &[Fila], pagas: &[Line]| {
            let ocupa = bloque(urge.len()) + bloque(ti.len()) + bloque(cuenta.len()) + bloque(pagas.len());
            alto.saturating_sub(ocupa) < modelos.min(MIN_MODELOS)
        };
        if falta(&urge, &ti, &cuenta, &pagas) {
            pagas.clear();
        }
        if falta(&urge, &ti, &cuenta, &pagas) {
            ti.clear();
        }
        if falta(&urge, &ti, &cuenta, &pagas) {
            cuenta.clear();
        }
        if falta(&urge, &ti, &cuenta, &pagas) {
            urge = errores(ctx, w, true);
            urge.extend(certificado(ctx, w));
        }

        let zona = Rect { height: alto, ..area };
        let mut y = area.y;
        for arriba in [urge, ti] {
            if !arriba.is_empty() {
                y = pintar(f, zona, y, arriba.into_iter().map(Fila::Linea).collect(), fin) + 1;
            }
        }
        let para_modelos = alto.saturating_sub(y - area.y).saturating_sub(bloque(cuenta.len()) + bloque(pagas.len()));
        let h = modelos.min(para_modelos);
        self.modelos.dibujar(f, Rect { y, height: h, ..area }.intersection(zona), &hoy);
        y += h;
        if !cuenta.is_empty() {
            y = pintar(f, zona, y + 1, cuenta, fin);
        }
        if !pagas.is_empty() {
            pintar(f, zona, y + 1, pagas.into_iter().map(Fila::Linea).collect(), fin);
        }

        // Abajo del todo, siempre a la vista: dónde están tus datos y qué versión es.
        let ultima = Rect { y: area.bottom() - 1, height: 1, ..area };
        let (datos, version) = borde(&ruta_corta(&ctx.dir), crate::VERSION, area.width as usize);
        f.render_widget(Paragraph::new(Line::styled(datos, tema::apagado())), ultima);
        if let Some(v) = version {
            f.render_widget(Paragraph::new(Line::styled(v, tema::apagado()).right_aligned()), ultima);
        }
    }

    /// Las de la lista de los modelos, como en Modelos; `d` lleva a Modelos con ese trimestre abierto.
    fn tecla(&mut self, k: KeyEvent, ctx: &mut Ctx) -> bool {
        self.preparar(ctx);
        match self.modelos.tecla(k, ctx) {
            Accion::Usada => true,
            Accion::VerTodo(_) if self.modelos.solo_comunes => true,
            Accion::VerTodo(c) => {
                ctx.ver_modelo = Some(c);
                ctx.ir_a = Some(crate::tui::impuestos::TITULO);
                true
            }
            Accion::Nada => false,
        }
    }

    fn usa_anio(&self) -> bool {
        false
    }

    fn atajos(&self) -> Vec<(&'static str, &'static str)> {
        let mut v = self.modelos.atajos();
        // Sin la sección de Autónomo, no hay a dónde ir con `d`.
        if self.modelos.solo_comunes {
            v.retain(|x| x.0 != "d");
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::informe::reparto::Fuente;
    use crate::tui::prueba::{app_con, cargar, caso, ir, pantalla};

    #[test]
    fn el_borde_de_abajo() {
        let (d, v) = borde("~/Impuestos/ana", "0.1.0 · 1a2b3c4d5e6f", 100);
        assert_eq!((d.as_str(), v.as_deref()), ("Tus datos: ~/Impuestos/ana", Some("gesshtor 0.1.0 · 1a2b3c4d5e6f")));
        // Si no cabe, se ve el final de la ruta: la carpeta de la persona.
        let (d, v) = borde("~/Documentos/mis papeles/Impuestos/ana-perez", "0.1.0 · 1a2b3c4d5e6f", 70);
        assert!(d.ends_with("Impuestos/ana-perez") && d.contains('…') && v.is_some(), "{d}");
        assert!(d.chars().count() + 3 + v.unwrap().chars().count() <= 70);
        // Muy estrecho: solo la ruta.
        let (d, v) = borde("~/Impuestos/ana-perez", "0.1.0 · 1a2b3c4d5e6f", 40);
        assert!(v.is_none() && d.ends_with("ana-perez") && d.chars().count() <= 40, "{d}");
    }

    /// Un reparto inventado con esas fuentes (lo de tu empresa por ti, en el sueldo) y su total, como lo suma la app.
    fn reparto_de(fuentes: Vec<Fuente>, empresa: f64, con_renta: bool) -> Reparto {
        let mut t = Fuente { nombre: "Total", ..Default::default() };
        for f in &fuentes {
            t.generado += f.generado;
            t.gastos += f.gastos;
            t.iva += f.iva;
            t.seguridad_social += f.seguridad_social;
            t.irpf += f.irpf;
        }
        // Con Renta, las deducciones van solo en el IRPF del total.
        if con_renta {
            t.irpf -= 321.0;
        }
        t.queda = fmt::r2(t.generado - t.gastos - t.iva - t.seguridad_social - t.irpf);
        // Como `reparto`: el sueldo lleva lo de tu empresa por ti (y su Seguridad Social, también).
        let sueldo = fuentes.iter().find(|f| f.nombre == SUELDO).map(|f| (f.generado - empresa, empresa));
        let ss = |n: &str| fuentes.iter().find(|f| f.nombre == n).map_or(0.0, |f| f.seguridad_social);
        let tu_ss = (ss(SUELDO) - empresa, ss(ACTIVIDAD));
        Reparto { y: 2026, fuentes, total: t, sueldo, tu_ss, con_renta, ..Default::default() }
    }

    fn sueldo() -> Fuente {
        Fuente { nombre: SUELDO, generado: 39_960.0, seguridad_social: 11_865.0, irpf: 4_500.0, ..Default::default() }
    }
    fn actividad() -> Fuente {
        Fuente { nombre: ACTIVIDAD, generado: 24_200.0, iva: 4_200.0, gastos: 3_000.0, seguridad_social: 3_600.0, irpf: 2_100.0, ..Default::default() }
    }
    fn ahorro() -> Fuente {
        Fuente { nombre: AHORRO, generado: 800.0, irpf: 152.0, ..Default::default() }
    }

    /// La cuenta cuadra al céntimo: la primera fila, más las «+» y menos las «−», da lo que te queda; y cada «=» de
    /// en medio, lo de hasta ahí. Solo autónomo, solo sueldo, las dos cosas, con ahorro y con Renta.
    #[test]
    fn la_cuenta_cuadra() {
        let casos = [
            (reparto_de(vec![actividad()], 0.0, false), vec!["lo que has facturado", "gastos del negocio", "lo que ganas", "tu cuota de autónomo", "IRPF adelantado", "te queda"]),
            (reparto_de(vec![sueldo()], 9_960.0, false), vec!["coste para tu empresa", "Seguridad Social pagada por la empresa", "tu sueldo bruto", "Seguridad Social pagada por ti", "IRPF pagado por ti", "te queda"]),
            (reparto_de(vec![sueldo(), actividad()], 9_960.0, false), vec!["tu sueldo bruto", "lo que has facturado", "gastos del negocio", "Seguridad Social pagada por ti", "IRPF adelantado", "te queda"]),
            (reparto_de(vec![sueldo(), actividad(), ahorro()], 9_960.0, true), vec!["tu sueldo bruto", "lo que has facturado", "intereses, dividendos y ventas", "gastos del negocio", "Seguridad Social pagada por ti", "IRPF", "te queda"]),
        ];
        for (r, etiquetas) in casos {
            let v = cuenta(&r);
            assert_eq!(v.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), etiquetas);
            let mut suma = 0.0;
            for (signo, et, x) in &v {
                match *signo {
                    "" | "+" => suma += x,
                    "−" => suma -= x,
                    _ => assert!((suma - x).abs() < 0.005, "«= {et}» es {x} y la cuenta da {suma}"),
                }
            }
            assert!((v.last().unwrap().2 - r.total.queda).abs() < 0.005);
            // Tu sueldo bruto es el de tu nómina, y tu Seguridad Social, la tuya (sin la de tu empresa).
            let fila = |et: &str| v.iter().find(|x| x.1 == et).map(|x| x.2);
            if let Some((bruto, _)) = r.sueldo {
                assert!((fila("tu sueldo bruto").unwrap() - bruto).abs() < 0.005);
            }
            let tuya = fila("Seguridad Social pagada por ti").or(fila("tu cuota de autónomo")).unwrap();
            assert!((tuya - r.tu_ss.0 - r.tu_ss.1).abs() < 0.005);
        }
        // Sin base (con más gastos que ingresos), sin el porcentaje.
        let mut a = actividad();
        a.gastos = 30_000.0;
        assert!(pagas(&reparto_de(vec![a], 0.0, false), None).is_none());
        assert!(pagas(&reparto_de(vec![actividad()], 0.0, false), None).is_some_and(|l| l.to_string().starts_with("pagas el ")));
        // Con lo que falta por apartar, cuenta en el IRPF: 2.100 adelantados y 1.900 que faltan son 4.000, de 17.000
        // que ganas (24.200 − 4.200 de IVA − 3.000 de gastos): el 24 %.
        let ap = Apartar { falta: 1_900.0, como_mucho: false, retencion_supuesta: None, reglas: 2026 };
        let l = pagas(&reparto_de(vec![actividad()], 0.0, false), Some(&ap)).unwrap().to_string();
        assert!(l.starts_with("≈ pagas el ") && l.contains("en impuestos (24 %)"), "{l}");
    }

    /// Una persona con todo: alta de autónoma (con su cuota y su base), nómina, lo presentado en Hacienda y su
    /// certificado (que caduca `en` días), con lo traído (y lo que no).
    fn con_todo(en: i64, errores: &[&str]) -> crate::tui::App {
        use crate::dominio::hacienda::{Consulta, Decl, Modelo};
        use crate::dominio::tgss::{Alta, Cotizacion, Liquidacion};
        let mut a = crate::tui::prueba::app();
        let mut c = crate::red::certificado::Certificado::de_prueba("00000000T", "ANA", "PRUEBA");
        c.caduca = fmt::sumar_dias(&fmt::hoy(), en);
        a.ctx.certificado = Some(std::sync::Arc::new(c));
        let resumen = "Hacienda: 2 años · Seguridad Social: al día · 3 meses de nómina · 5 PDF nuevos";
        a.ctx.sincronizado = Some((fmt::ahora(), resumen.into(), errores.iter().map(|e| e.to_string()).collect()));
        let d = &mut a.ctx.datos;
        let y = fmt::anio_actual();
        d.nominas.push(crate::dominio::Nomina { id: "n1".into(), anio: y, mes: 1, dinerario: 2000.0, ..Default::default() });
        let t = &mut d.tgss;
        t.reta = true;
        t.alta = Alta { fecha: "2023-03-01".into(), ..Default::default() };
        t.cotizacion = Cotizacion { base: Some(1150.0), ultima_cuota: Some(294.0), ultima_cuota_mes: "octubre".into(), ..Default::default() };
        for n in 1..=2 {
            t.nomina.meses.insert(fmt::mes_mas(fmt::ym(&fmt::hoy()), -n), vec![Liquidacion { empresa: "Empresa de Prueba SL".into(), ..Default::default() }]);
        }
        let decl = |m: &str| Decl { modelo: m.into(), ejercicio: y - 1, periodo: "4T".into(), justificante: format!("{m}0000000001"), fecha: format!("{y}-01-28T10:00:00"), ..Default::default() };
        let modelos = ["130", "303"].map(|m| (m.to_string(), Modelo { fecha: fmt::ahora(), decl: vec![decl(m)] }));
        d.hacienda.insert(y - 1, Consulta { fecha: fmt::ahora(), modelos: modelos.into_iter().collect(), ..Default::default() });
        ir(&mut a, "Inicio");
        a
    }

    fn ver(p: &str) {
        if std::env::var("VER").is_ok() {
            println!("{p}");
        }
    }

    /// Con todo y sin prisa, a 120×36: la lista de Modelos, la cuenta del año (con lo que conviene apartar para el
    /// IRPF) y unas líneas de ti. Nada de lo de antes (tu nómina, quién emitió tu certificado, la cajita).
    #[test]
    fn con_todo_y_poco() {
        let mut a = con_todo(400, &[]);
        let p = pantalla(&mut a, 120, 36);
        ver(&p);
        for t in [
            "por presentar",
            "con tus datos",
            "vencido",
            "hasta hoy",
            "tu sueldo bruto",
            "+ lo que has facturado",
            "= te queda",
            "certificado de Ana Prueba · te caduca el",
            "de alta en autónomos desde el 1 mar 2023",
            "por cuenta ajena en Empresa de Prueba SL",
            "Tus datos:",
        ] {
            assert!(p.contains(t), "falta «{t}»:\n{p}");
        }
        assert!(p.contains("aparta para tu IRPF") || p.contains("lo adelantado cubre"), "{p}");
        // Lo de ti, antes que los modelos.
        assert!(p.find("de alta en autónomos").unwrap() < p.find("por presentar").unwrap(), "{p}");
        for t in ["Así va tu", "Tu última nómina", "Emitido por", "próximo plazo", "┌", "último presentado", "ya presentado"] {
            assert!(!p.contains(t), "sobra «{t}»:\n{p}");
        }
        // A 80×24 no cabe todo, pero sí lo que hay por presentar y la cuenta.
        let p = pantalla(&mut a, 80, 24);
        ver(&p);
        for t in ["por presentar", "vencido", "= te queda", "Tus datos:"] {
            assert!(p.contains(t), "falta «{t}»:\n{p}");
        }
    }

    /// Lo que no se ha podido traer y el certificado que caduca pronto se ven siempre, también a 80×24.
    #[test]
    fn lo_que_falla_y_el_certificado_se_ven() {
        let errores = [
            "Seguridad Social: no se ha podido conectar con el servidor (tiempo agotado)",
            "Hacienda (2026): la sede electrónica no responde, inténtalo más tarde",
            "PDF del 303 3T de 2026: no se ha podido descargar",
            "Seguridad Social (nóminas): la sesión ha caducado",
        ];
        let mut a = con_todo(30, &errores);
        for (w, h) in [(120, 36), (80, 24)] {
            let p = pantalla(&mut a, w, h);
            ver(&p);
            for e in ["no se ha podido traer", "✗ Seguridad Social:", "✗ Hacienda (2026):", "✗ PDF del 303", "✗ Seguridad Social (nóminas):"] {
                assert!(p.contains(e), "{w}x{h}: falta «{e}»:\n{p}");
            }
            assert!(p.contains("El certificado te caduca el") && p.contains("renuévalo"), "{w}x{h}:\n{p}");
            assert!(p.contains("por presentar") && p.contains("vencido"), "{w}x{h}:\n{p}");
        }
    }

    /// Sin nada del año: lo que hay por presentar, desde arriba. Solo por cuenta ajena: la cuenta como en Utilidades.
    #[test]
    fn sin_el_anio_y_solo_por_cuenta_ajena() {
        let dir = caso("b-hacienda");
        let mut a = app_con(cargar(&dir), &dir);
        ir(&mut a, "Inicio");
        let p = pantalla(&mut a, 120, 36);
        ver(&p);
        // Lo primero del contenido (tras la cabecera y una fila de aire).
        let contenido = crate::tui::prueba::sin_menu(&p);
        let primera = contenido.lines().skip_while(|l| !l.contains('▀')).skip(1).find(|l| !l.trim().is_empty()).unwrap_or_default().to_string();
        assert!(primera.trim_start().starts_with("por presentar") && p.contains("vencido") && !p.contains("hasta hoy"), "«{primera}»\n{p}");

        let dir = caso("a-de-todo");
        let mut d = cargar(&dir);
        d.facturas.clear();
        d.gastos.clear();
        d.perfil.fecha_alta.clear();
        d.nominas.push(crate::dominio::Nomina { id: "n1".into(), anio: fmt::anio_actual(), mes: 1, dinerario: 2000.0, ..Default::default() });
        let mut a = app_con(d, &dir);
        ir(&mut a, "Inicio");
        let p = pantalla(&mut a, 120, 36);
        ver(&p);
        assert!(p.contains("tu sueldo bruto") && !p.contains("lo que has facturado") && !p.contains("gastos del negocio"), "{p}");
        // Sin lo de autónomo: ni sus modelos ni `d`, que llevaría a una sección que no tienes.
        assert!(!p.contains("303 ") && !p.contains("130 ") && !p.contains("390 ") && !a.pantalla().atajos().iter().any(|x| x.0 == "d"), "{p}");
    }

    /// La lista es la de Modelos: Enter despliega las casillas de la elegida (y otra vez, las pliega) y `d` lleva a
    /// Modelos con ese trimestre abierto entero.
    #[test]
    fn la_lista_es_la_de_modelos() {
        let mut a = con_todo(400, &[]);
        crate::tui::prueba::teclas(&mut a, "<enter>");
        assert!(a.pantalla().atajos().iter().any(|x| x.1 == "plegar"), "{:?}", a.pantalla().atajos());
        let p = pantalla(&mut a, 120, 36);
        ver(&p);
        assert!(p.contains("01 ") || p.contains("07 ") || p.contains("Ninguna casilla"), "las casillas, debajo de la fila:\n{p}");
        crate::tui::prueba::teclas(&mut a, "<enter>d");
        assert_eq!(a.titulo_activa(), "Modelos");
        let p = pantalla(&mut a, 120, 36);
        assert!(p.contains("IVA · modelo 303"), "el trimestre entero:\n{p}");
    }
}
