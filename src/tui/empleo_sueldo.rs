//! «Sueldo»: tu sueldo del año que miras, en una pantalla (estilo C2, sin cajas).
//!
//! - Arriba, de dónde sale; y lo que pasó con tu sueldo, como en la calculadora de Utilidades pero con lo de verdad:
//!   en escalera, de lo que le costaste a tu empresa a lo que te quedó, lo que te quedó al mes de media (en verde) y
//!   cuánto se fue en impuestos y cotizaciones. Las cifras, las de la cuenta del año (`informe::reparto`, como en
//!   Inicio y en Años). Sin Renta ni nóminas apuntadas no se sabe lo que te retienen: va, con «≈», lo que le toca a tu
//!   sueldo (`prevision::retencion_justa`). Con solo algunas nóminas apuntadas, los demás meses liquidados van,
//!   también con «≈», con lo cotizado y el mismo % de IRPF (`informe::empleo::sin_apuntar`). Al lado, si te
//!   retienen bien: con la Renta, lo que salió; sin ella, lo que te tocaría por tus nóminas apuntadas
//!   (`informe::empleo::retencion`).
//! - Debajo, mes a mes: de tus nóminas apuntadas o, si no, de la Seguridad Social (≈, lo cotizado).
//!
//! «d» abre el detalle: lo cotizado por grupos, cada uno con lo que supone de tu base de cotización. Enter abre un mes
//! (tu nómina y lo liquidado a la Seguridad Social, concepto a concepto); «n» apunta (o cambia) la nómina del mes.
use crate::dominio::fmt::DIF;
use super::empleo_nominas::{formulario, guardar, mes, mes_nuevo};
use super::empleo_mes as ventana_mes;
use super::anios_reparto;
use super::empleo::{col, col_der, con_importes, eur_duro, filas, parrafo, pct1, pintar_filas, tabla, Cache, Col, Fila, FilaT, Tabla, RESTO};
use crate::dominio::fmt;
use crate::dominio::fmt::{nombre_mes, r2};
use crate::informe::empleo::{camino, meses_sueldo, retencion, Camino, Fuente, MesSueldo, Retencion, Veredicto};
use crate::informe::reparto::{reparto, Reparto, SUELDO};
use crate::tui::widgets::{en_banda, filas_partidas, guia, linea_atajos, lo_que_pagas, pie_ventana, sello, tema, titulo_bloque, ventana, Formulario, Resultado};
use crate::tui::{Ctx, Pantalla};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

/// La columna en la que acaban las cifras de la escalera, como en la calculadora; y lo menos (con un punto guía en
/// «− Seguridad Social pagada por la empresa ·· 12.345,67 €»). El fondo verde del mes llega dos más allá.
const FIN: u16 = 56;
const FIN_MIN: u16 = 54;
/// Lo menos y lo más ancho de la columna de «¿te retienen bien?», y el hueco hasta ella desde el fondo verde.
const DERECHA_MIN: u16 = 36;
const DERECHA: u16 = 56;
const HUECO: u16 = 2;
/// Lo más ancha que se hace la tabla de los meses.
const ANCHO_TABLA: u16 = 106;

#[derive(Default)]
pub struct Sueldo {
    cache: Cache,
    meses: Vec<MesSueldo>,
    retencion: Option<Retencion>,
    camino: Option<Camino>,
    /// La cuenta del año (la de Inicio y Años), si hay sueldo.
    reparto: Option<Reparto>,
    /// Sin Renta ni nóminas apuntadas: lo que le toca retener a tu sueldo (no se sabe lo que te retienen).
    irpf_supuesto: Option<f64>,
    /// Los meses de los que sale el bruto (para lo de al mes); 0 si no se sabe (con la Renta, salvo los 12).
    meses_bruto: usize,
    /// El mes elegido (índice en `meses`) y la primera fila que se ve.
    sel: usize,
    desde: usize,
    modo: Modo,
}

/// Lo que hay abierto encima de la tabla.
#[derive(Default)]
enum Modo {
    #[default]
    Tabla,
    /// Un mes (índice en `meses`).
    Mes(usize, Ventana),
    /// El detalle del año: lo cotizado por grupos, con sus %.
    Detalle(Ventana),
    /// El formulario de la nómina, con el id de la que se cambia (None: nueva).
    Form(Box<Formulario>, Option<String>),
}

/// Una ventana de solo leer, que se desplaza.
#[derive(Default)]
struct Ventana {
    desplaza: u16,
    alto: u16,
    /// Las líneas ya hechas, y con qué datos y ancho se hicieron.
    hechas: Option<(u64, u16)>,
    lineas: Vec<Fila>,
}

impl Ventana {
    /// Pinta en `area` (lo de dentro de la ventana) las líneas que da `hacer(ancho)` (solo si ha cambiado algo).
    fn dibujar(&mut self, f: &mut Frame, area: Rect, generacion: u64, hacer: impl FnOnce(usize) -> Vec<Fila>) {
        if self.hechas != Some((generacion, area.width)) {
            self.hechas = Some((generacion, area.width));
            self.lineas = hacer(area.width as usize);
        }
        self.alto = area.height;
        self.desplaza = self.desplaza.min((self.lineas.len() as u16).saturating_sub(area.height));
        pintar_filas(f, area, &self.lineas, self.desplaza as usize);
    }

    /// Las teclas de desplazar. Devuelve false si no es una de ellas.
    fn tecla(&mut self, k: KeyEvent) -> bool {
        let pagina = (self.alto / 2).max(1);
        match k.code {
            KeyCode::Up => self.desplaza = self.desplaza.saturating_sub(1),
            KeyCode::Down => self.desplaza = self.desplaza.saturating_add(1),
            KeyCode::PageUp => self.desplaza = self.desplaza.saturating_sub(pagina),
            KeyCode::PageDown => self.desplaza = self.desplaza.saturating_add(pagina),
            KeyCode::Home => self.desplaza = 0,
            _ => return false,
        }
        true
    }
}

/// Lo que queda de `r` quitando sus `n` primeras filas.
fn debajo(r: Rect, n: u16) -> Rect {
    let n = n.min(r.height);
    Rect { y: r.y + n, height: r.height - n, ..r }
}

/// Cómo se dice lo que salió en la Renta (> 0 a pagar, < 0 a devolver), con el veredicto y su color.
fn veredicto_renta(r: f64, irpf: f64) -> (&'static str, Color) {
    if r.abs() <= irpf * 0.05 {
        ("✓ casi lo justo", tema::BIEN)
    } else if r > 0.0 {
        ("te retuvieron poco", tema::AVISO)
    } else {
        ("te retuvieron de más", tema::AVISO)
    }
}

/// El veredicto en un sello: «▕ TE RETIENEN POCO ▏» (sin el ✓: ya lo dice el color).
fn sello_veredicto(texto: &str, color: Color) -> Line<'static> {
    let fondo = if color == tema::BIEN { tema::SUAVE_BIEN } else { tema::SUAVE_AVISO };
    sello(&texto.trim_start_matches('✓').trim().to_uppercase(), color, fondo)
}

/// «¿Te retienen bien?» con tus nóminas apuntadas: el veredicto, lo que te retienen y lo que te tocaría (con puntos
/// guía acabando en `fin`) y lo que saldría en la Renta. Aparte, con qué se ha calculado. `compacto`: sin filas de
/// aire.
fn lineas_estimacion(r: &Retencion, y: i32, w: usize, fin: u16, compacto: bool) -> (Vec<Line<'static>>, String) {
    let (etiqueta, color) = match r.veredicto() {
        Veredicto::Bien => ("✓ vas bien", tema::BIEN),
        Veredicto::Poco => ("te retienen poco", tema::AVISO),
        Veredicto::Mucho => ("te retienen de más", tema::AVISO),
    };
    let mut v = vec![titulo_bloque("¿te retienen bien?"), sello_veredicto(etiqueta, color)];
    if !compacto {
        v.push(Line::from(""));
    }
    v.push(guia("te retienen el", pct1(r.retenido_pct()), Style::new(), fin));
    v.push(guia("te tocaría, en torno al", pct1(r.toca_pct()), Style::new(), fin));
    let x = r.renta();
    let s = match r.veredicto() {
        Veredicto::Bien => String::new(),
        Veredicto::Poco => format!("Si sigue así, en la Renta saldrá a pagar unos {}.", eur_duro0(x)),
        Veredicto::Mucho => format!("Si sigue así, en la Renta te devolverán unos {}.", eur_duro0(-x)),
    };
    if !s.is_empty() {
        v.extend(con_importes(&s, w, Style::new()));
    }
    (v, r.supuestos(y))
}

/// «12.345 €» con espacio duro (para `con_importes`).
fn eur_duro0(x: f64) -> String {
    fmt::eur0(x).replace(' ', "\u{a0}")
}

impl Sueldo {
    /// Recalcula si han cambiado los datos o el año; con otro año se elige el último mes y se cierra lo abierto.
    fn al_dia(&mut self, ctx: &Ctx) {
        let antes = self.cache.clave.map(|c| c.1);
        if !self.cache.al_dia(ctx) {
            return;
        }
        let a = &self.cache.anio;
        self.meses = meses_sueldo(&ctx.datos, a);
        self.retencion = retencion(&ctx.datos, &self.meses, a.anio);
        self.camino = camino(&ctx.datos, a);
        let d = &ctx.datos;
        let det = crate::informe::anio::detalle(d, a.anio);
        let r = reparto(d, &det, crate::informe::renta_de(d, a.anio));
        self.irpf_supuesto = match r.sueldo {
            Some((bruto, _)) if det.irpf.falta_nomina && !r.con_renta => Some(crate::informe::prevision::retencion_justa(d, a.anio, &fmt::hoy(), bruto, r.tu_ss.0)),
            _ => None,
        };
        self.reparto = r.sueldo.is_some().then_some(r);
        let con_nomina = a.ss.as_ref().map_or(0, |n| n.con_nomina);
        self.meses_bruto = match a.bruto.map(|b| b.de) {
            Some(Fuente::Nominas) => self.meses.iter().filter(|m| m.nomina.is_some()).count() + a.sin_apuntar.meses,
            Some(Fuente::Cotizado | Fuente::SeguridadSocial) => con_nomina,
            Some(Fuente::Renta(_)) if con_nomina == 12 => 12,
            _ => 0,
        };
        if antes != Some(ctx.anio) {
            self.sel = self.meses.len().saturating_sub(1);
            self.desde = 0;
            if !matches!(self.modo, Modo::Form(..)) {
                self.modo = Modo::Tabla;
            }
        }
        self.sel = self.sel.min(self.meses.len().saturating_sub(1));
        if matches!(self.modo, Modo::Mes(i, _) if i >= self.meses.len()) {
            self.modo = Modo::Tabla;
        }
    }

    /// ¿Hay algo que enseñar mes a mes?
    fn hay_meses(&self) -> bool {
        self.meses.iter().any(|m| !m.vacio())
    }

    /// De dónde sale lo del año: «en Empresa Inventada SL, según tus nóminas apuntadas (9 meses)».
    fn fuente(&self) -> String {
        let a = &self.cache.anio;
        let fuente = match a.bruto.map(|b| b.de) {
            Some(Fuente::Nominas) => {
                let n = self.meses.iter().filter(|m| m.nomina.is_some()).count();
                let apuntadas = format!("tus nóminas apuntadas ({n} {})", if n == 1 { "mes" } else { "meses" });
                match a.sin_apuntar.meses {
                    0 => apuntadas,
                    k => format!("{apuntadas} y la Seguridad Social ({k} más, aprox.)"),
                }
            }
            Some(Fuente::Cotizado) => "la Seguridad Social: el bruto es lo cotizado, aproximado".into(),
            Some(de) => format!("{}{}", de.texto(), if a.empresa.is_some() { " y la Seguridad Social" } else { "" }),
            None => "la Seguridad Social".into(),
        };
        let donde = match a.empresas.as_slice() {
            [] => String::new(),
            [e] => format!("en {e}, según "),
            [e1, e2] => format!("en {e1} y {e2}, según "),
            v => format!("en {} empresas, según ", v.len()),
        };
        if donde.is_empty() { format!("según {fuente}") } else { format!("{donde}{fuente}") }
    }

    /// La cuenta del año y lo de tu sueldo en ella. Si la Seguridad Social no tiene tus nóminas, tu Seguridad Social
    /// sale de tu Renta (la cuenta del año no la suma, ver Años): se resta aquí.
    fn cuenta(&self) -> Option<(Reparto, crate::informe::reparto::Fuente)> {
        let mut r = self.reparto.clone()?;
        let mut f = r.fuentes.iter().find(|f| f.nombre == SUELDO)?.clone();
        if r.tu_ss.0.abs() <= DIF
            && let Some(c) = self.cache.anio.tu_ss.filter(|c| c.v > DIF)
        {
            r.tu_ss.0 = c.v;
            f.seguridad_social = r2(f.seguridad_social + c.v);
            f.queda = r2(f.queda - c.v);
        }
        Some((r, f))
    }

    /// Lo que pasó con tu sueldo, en escalera como en la calculadora (cifras acabando en `fin`): de lo que le costaste
    /// a tu empresa (si lo dice la Seguridad Social) a lo que te quedó; lo que te quedó al mes de media (si se sabe en
    /// cuántos meses); y cuánto se fue en impuestos y cotizaciones. Con «≈» lo aproximado: el bruto, si es lo cotizado;
    /// el IRPF (y lo que te quedó), si es lo que le toca a tu sueldo; los dos, si hay meses sin nómina apuntada.
    /// Devuelve las líneas y cuál es la del mes.
    fn escalera(&self, fin: u16, compacto: bool) -> (Vec<Line<'static>>, Option<usize>) {
        let Some((r, f)) = self.cuenta() else { return (Vec::new(), None) };
        let (bruto, empresa) = r.sueldo.unwrap_or((f.generado, 0.0));
        let gris = tema::apagado();
        let n = Style::new();
        let fuerte = Style::new().add_modifier(Modifier::BOLD);
        // Con meses sin apuntar, el bruto y también el IRPF van estimados en parte.
        let falta = self.cache.anio.sin_apuntar;
        let estimado = falta.meses > 0;
        let aprox = estimado || matches!(self.cache.anio.bruto.map(|b| b.de), Some(Fuente::Cotizado));
        let paso = |signo: &str, et: &str, x: f64, st: Style, aprox: bool| {
            let cifra = format!("{}{}", if aprox { "≈ " } else { "" }, fmt::eur(x));
            guia(Line::from(vec![Span::styled(format!("{signo:<2}"), gris), Span::styled(et.to_string(), st)]), cifra, st, fin)
        };
        let mut v = Vec::new();
        let con_empresa = empresa > DIF;
        if con_empresa {
            v.push(paso("", "coste para tu empresa", f.generado, fuerte, aprox));
            v.push(paso("−", "Seguridad Social pagada por la empresa", empresa, n, false));
            v.push(paso("=", "tu sueldo bruto", bruto, fuerte, aprox));
        } else {
            v.push(paso("", "tu sueldo bruto", bruto, fuerte, aprox));
        }
        let tu_ss = r.tu_ss.0;
        if tu_ss > DIF {
            v.push(paso("−", "Seguridad Social pagada por ti", tu_ss, n, false));
        }
        let (irpf, supuesto) = self.irpf_supuesto.map_or((f.irpf, false), |x| (x, true));
        let et = if r.con_renta { anios_reparto::et_irpf(&r).trim_start().trim_start_matches('−').trim_start() } else { "IRPF pagado por ti" };
        v.push(paso("−", et, irpf, n, supuesto || estimado));
        if supuesto {
            v.push(Line::styled("    si es lo justo: apunta tus nóminas (n) para saberlo", gris));
        } else if estimado {
            v.push(Line::styled(format!("    estimado en parte: {} sin nómina apuntada (n)", falta.texto_meses()), gris));
        }
        let queda = r2(f.queda - if supuesto { irpf } else { 0.0 });
        let pasado = self.cache.anio.anio < fmt::anio_actual();
        let st_queda = fuerte.fg(if queda < -DIF { tema::AVISO } else { tema::BIEN });
        v.push(paso("=", if pasado { "te quedó" } else { "te queda" }, queda, st_queda, aprox || supuesto));
        if r.especie > DIF {
            v.push(Line::styled(format!("    de ello, {} en especie", fmt::eur(r.especie)), gris));
        }
        // Al mes, de media en los meses del bruto (con la Renta, solo si son los doce).
        let mut mes = None;
        if self.meses_bruto > 0 {
            let m = self.meses_bruto;
            let et = format!("{} al mes, de media{}", if pasado { "te quedó" } else { "te queda" }, if m == 12 { String::new() } else { format!(" ({m} meses)") });
            mes = Some(v.len());
            let cifra = format!("{}{}", if aprox || supuesto { "≈ " } else { "" }, fmt::eur(queda / m as f64));
            v.push(en_banda(&et, cifra, fuerte.fg(tema::BIEN), fin));
        }
        if !compacto {
            v.push(Line::from(""));
        }
        v.push(lo_que_pagas(irpf, empresa + tu_ss, if con_empresa { f.generado } else { bruto }));
        (v, mes)
    }

    /// La escalera en `r` (con el fondo verde del mes, dos columnas más allá de las cifras). Devuelve las filas que
    /// ocupa.
    fn pintar_escalera(&self, f: &mut Frame, r: Rect, fin: u16, compacto: bool) -> u16 {
        let (v, mes) = self.escalera(fin, compacto);
        let alto = (v.len() as u16).min(r.height);
        f.render_widget(Paragraph::new(v), Rect { height: alto, ..r });
        if let Some(m) = mes.map(|m| m as u16).filter(|m| *m < alto) {
            f.buffer_mut().set_style(Rect { y: r.y + m, height: 1, width: (fin + 2).min(r.width), ..r }, Style::new().bg(tema::SUAVE_BIEN));
        }
        alto
    }

    /// El detalle del año, en `w` columnas: lo de «tu sueldo» de Años (lo cotizado por grupos, cada uno con lo que
    /// supone de tu base de cotización) y, debajo, de dónde salen esos % y, sin tus nóminas, lo que falta.
    fn lineas_detalle(&self, w: usize) -> Vec<Fila> {
        let Some((r, f)) = self.cuenta() else { return Vec::new() };
        let gris = tema::apagado();
        let mut v = filas(anios_reparto::sueldo(&f, &r, w));
        let mut notas = Vec::new();
        if r.ss_base > DIF {
            notas.push(format!("Los % son lo cotizado entre tu base de cotización: {} en esos meses, según la Seguridad Social.", fmt::eur(r.ss_base)));
        }
        if let Some(x) = self.irpf_supuesto {
            notas.push(format!(
                "Aquí falta el IRPF que te retienen: no están tus nóminas apuntadas. Si es lo justo para tu sueldo, unos {}; y te quedarían unos {}.",
                fmt::eur(x),
                fmt::eur(r2(f.queda - x))
            ));
        }
        for t in notas {
            v.push(Fila::default());
            v.extend(filas(parrafo(&t, w, gris)));
        }
        v
    }

    /// ¿Te retienen bien? Con la Renta, lo que salió; sin ella, lo que te tocaría por tus nóminas (y, aparte, con
    /// qué se ha calculado). Las cifras, con puntos guía acabando en `w`. `compacto`: sin filas de aire.
    fn retenido(&self, w: usize, compacto: bool) -> (Vec<Line<'static>>, String) {
        let fin = w as u16;
        match (&self.camino, &self.retencion) {
            (Some(c), _) if c.resultado_renta.is_some() => {
                let r = c.resultado_renta.unwrap_or(0.0);
                let (t, color) = veredicto_renta(r, c.irpf());
                let mut v = vec![titulo_bloque("¿te retuvieron bien?"), sello_veredicto(t, color)];
                if !compacto {
                    v.push(Line::from(""));
                }
                v.push(guia("te retuvieron el", fmt::pct(c.retenido_pct()), Style::new(), fin));
                if let Some((e, a)) = c.tipo_medio {
                    v.push(guia("tu tipo medio en la Renta", fmt::pct(e + a), Style::new(), fin));
                    v.push(Line::styled(format!("  {} estatal y {} autonómico", fmt::pct(e), fmt::pct(a)), tema::apagado()));
                }
                let que = if r > DIF { format!("salió a pagar {}", eur_duro(r)) } else if r < -DIF { format!("salió a devolver {}", eur_duro(-r)) } else { "salió a cero".into() };
                v.extend(con_importes(&format!("Al hacer la Renta, con todo lo del año (no solo el sueldo), {que}."), w, Style::new()));
                (v, String::new())
            }
            (_, Some(r)) => lineas_estimacion(r, self.cache.anio.anio, w, fin, compacto),
            _ => {
                let mut v = vec![titulo_bloque("¿te retienen bien?")];
                v.extend(parrafo("Para saberlo, apunta tus nóminas (n): el IRPF que te retienen solo viene en ellas.", w, tema::apagado()));
                (v, String::new())
            }
        }
    }

    /// Lo del año, arriba de la tabla: de dónde sale, la banda y las guías y, al lado (o debajo, si no cabe), si te
    /// retienen bien. Devuelve las filas que ocupa. Con poco alto (`compacto`), sin algunas filas de aire.
    fn pintar_arriba(&self, f: &mut Frame, area: Rect, compacto: bool) -> u16 {
        let gris = tema::apagado();
        let w = area.width;
        let y = self.cache.anio.anio;
        // De dónde sale, con el título delante si cabe en una fila o hay sitio de sobra (si no, sin él: el año ya
        // está arriba).
        let fuente = self.fuente();
        let titulo = format!("Tu sueldo en {y}");
        let junto = format!("{titulo} · {fuente}");
        let filas = if !compacto && (junto.chars().count() <= w as usize || w >= 90) {
            let l = Line::from(vec![Span::styled(titulo, Style::new().add_modifier(Modifier::BOLD)), Span::styled(format!(" · {fuente}"), gris)]);
            let filas = filas_partidas(&junto, w as usize);
            f.render_widget(Paragraph::new(l).wrap(Wrap { trim: true }), Rect { height: filas.min(area.height), ..area });
            filas
        } else {
            let mut s = fuente;
            if let Some(c) = s.get(..1) {
                s = c.to_uppercase() + &s[1..];
            }
            let v = parrafo(&s, w as usize, gris);
            let filas = v.len() as u16;
            f.render_widget(Paragraph::new(v), area);
            filas
        };
        let mut alto = filas + if compacto { 0 } else { 1 };
        // Dos columnas si caben (la escalera y «¿te retienen bien?»); si no, una debajo de otra.
        let (fin, der) = if w >= FIN_MIN + 2 + HUECO + DERECHA_MIN {
            let fin = FIN.min(w - 2 - HUECO - DERECHA_MIN);
            let x = fin + 2 + HUECO;
            (fin, Some((x, (w - x).min(DERECHA))))
        } else {
            (FIN.min(w.saturating_sub(2)), None)
        };
        let resto = debajo(area, alto);
        let h_izq = self.pintar_escalera(f, Rect { width: (fin + 2).min(w), ..resto }, fin, compacto);
        let (lineas, supuestos) = self.retenido(der.map_or(fin, |d| d.1) as usize, compacto);
        let h_der = lineas.len() as u16;
        match der {
            Some((x, ancho)) => {
                f.render_widget(Paragraph::new(lineas), Rect { x: resto.x + x, width: ancho, ..resto });
                alto += h_izq.max(h_der);
            }
            None => {
                let aire = if compacto { 0 } else { 1 };
                let r = debajo(resto, h_izq + aire);
                f.render_widget(Paragraph::new(lineas), r);
                alto += h_izq + aire + h_der;
            }
        }
        // Con qué se ha calculado, debajo y a lo ancho.
        if !supuestos.is_empty() {
            let v = parrafo(&supuestos, w as usize, gris);
            let n = v.len() as u16;
            f.render_widget(Paragraph::new(v), debajo(area, alto + 1));
            alto += 1 + n;
        }
        alto.min(area.height)
    }

    /// Mes a mes, sin caja: la cabecera en gris, las cifras a la derecha (sin «€»), el total del año al final y el
    /// mes elegido en el fondo suave de la sección. Sin nómina apuntada, lo cotizado (≈) y lo liquidado.
    fn dibujar_tabla(&mut self, f: &mut Frame, area: Rect) {
        let gris = tema::apagado();
        let negrita = Style::new().add_modifier(Modifier::BOLD);
        let raya = || Line::styled("—", gris);
        let aprox = self.meses.iter().any(|m| m.nomina.is_none() && m.ss.is_some());
        // El total del año, al final.
        let bruto: f64 = self.meses.iter().filter_map(|m| m.bruto()).map(|b| b.0).sum();
        let con: Vec<_> = self.meses.iter().filter_map(|m| m.nomina.as_ref()).collect();
        let irpf: f64 = con.iter().map(|n| n.irpf).sum();
        let bruto_nominas: f64 = con.iter().map(|n| n.bruto).sum();
        let ss: f64 = self.meses.iter().filter_map(|m| m.tu_ss()).sum();
        let total_bruto = format!("{}{}", if aprox { "≈" } else { "" }, fmt::num(fmt::r2(bruto)));
        let total_pct = pct1(irpf / bruto_nominas.max(DIF) * 100.0);
        // El ancho de cada columna: lo más largo de ella o su título.
        let largo = |v: &mut dyn Iterator<Item = String>, titulo: &str| v.map(|s| s.chars().count()).chain([titulo.chars().count()]).max().unwrap_or(0) as u16;
        let bruto_mes = |m: &MesSueldo| m.bruto().map(|(b, a)| format!("{}{}", if a { "≈" } else { "" }, fmt::num(b)));
        let w_bruto = largo(&mut self.meses.iter().filter_map(bruto_mes).chain([total_bruto.clone()]), "bruto");
        let w_irpf = largo(&mut con.iter().map(|n| fmt::num(n.irpf)).chain([fmt::num(fmt::r2(irpf))]), "IRPF");
        let w_pct = largo(&mut con.iter().map(|n| pct1(n.retenido_pct())).chain([total_pct.clone()]), "%");
        let w_ss = largo(&mut [fmt::num(fmt::r2(ss))].into_iter(), "seg. social");
        // La empresa, si le quedan 14 como poco.
        let fijo = 10 + w_bruto + w_irpf + w_pct + w_ss + 5 * 2;
        let con_empresa = fijo + 14 <= area.width;
        let mut filas: Vec<FilaT> = self
            .meses
            .iter()
            .map(|m| {
                let mut c = vec![Line::from(mes(m.mes()))];
                if con_empresa {
                    c.push(if m.vacio() { Line::styled("sin nómina", gris) } else { Line::from(m.empresas().join(", ")) });
                }
                c.push(match m.bruto() {
                    Some((b, true)) => Line::styled(format!("≈{}", fmt::num(b)), gris),
                    Some((b, false)) => Line::from(fmt::num(b)),
                    None => raya(),
                });
                match &m.nomina {
                    Some(n) => c.extend([Line::from(fmt::num(n.irpf)), Line::styled(pct1(n.retenido_pct()), gris)]),
                    None => c.extend([raya(), raya()]),
                }
                c.push(m.tu_ss().map_or_else(raya, |x| Line::from(fmt::num(x))));
                FilaT::new(c)
            })
            .collect();
        let mut c = vec![Line::from("total")];
        if con_empresa {
            c.push(Line::from(""));
        }
        c.push(Line::from(total_bruto));
        if con.is_empty() {
            c.extend([raya(), raya()]);
        } else {
            c.extend([Line::from(fmt::num(fmt::r2(irpf))), Line::from(total_pct)]);
        }
        c.push(Line::from(fmt::num(fmt::r2(ss))));
        filas.push(FilaT::new(c).estilo(negrita));

        let mut cols: Vec<Col> = vec![if con_empresa { col(10) } else { RESTO }];
        let mut cab = vec!["mes"];
        if con_empresa {
            cols.push(RESTO);
            cab.push("empresa");
        }
        cols.extend([col_der(w_bruto), col_der(w_irpf), col_der(w_pct), col_der(w_ss)]);
        cab.extend(["bruto", "IRPF", "%", "seg. social"]);
        // Lo que dice el ≈, debajo de la tabla y con una fila de aire (la tabla se desplaza si no cabe entera).
        let n = filas.len() as u16 + 1;
        let (alto, nota) = if aprox && area.height >= 4 { (n.min(area.height - 2), true) } else { (n.min(area.height), false) };
        tabla(f, Rect { height: alto, ..area }, &Tabla { cols: &cols, cab: &cab, filas }, Some(self.sel), &mut self.desde);
        if nota {
            let r = Rect { y: area.y + alto + 1, height: 1, ..area };
            f.render_widget(Paragraph::new(Line::styled("≈ lo cotizado: apunta la nómina para saber el bruto y el IRPF", gris)), r);
        }
    }

    /// Todo lo de la pantalla, debajo de lo que haya abierto encima.
    fn dibujar_sueldo(&mut self, f: &mut Frame, area: Rect) {
        let a = &self.cache.anio;
        let y = a.anio;
        let gris = tema::apagado();
        if !a.hay() {
            let mut v = parrafo(&format!("No hay sueldo por cuenta ajena en {y}: ni en tu Renta, ni en tus nóminas apuntadas, ni en la Seguridad Social."), area.width as usize, Style::new());
            v.push(Line::from(""));
            v.push(Line::styled("Pulsa n para apuntar una nómina.", Style::new().fg(tema::acento())));
            f.render_widget(Paragraph::new(v).wrap(Wrap { trim: false }), area);
            return;
        }
        // Con poco alto, sin algunas filas de aire: que se vean unos cuantos meses (con lo de arriba en una columna,
        // ocupa más).
        let apilado = area.width < FIN_MIN + 2 + HUECO + DERECHA_MIN;
        let compacto = area.height < 24 || (apilado && area.height < 34);
        let alto = self.pintar_arriba(f, area, compacto);
        let resto = debajo(area, alto + if compacto && apilado { 0 } else { 1 });
        if self.hay_meses() {
            // No más ancha que lo de arriba.
            self.dibujar_tabla(f, Rect { width: resto.width.min(ANCHO_TABLA), ..resto });
        } else {
            let s = if a.ss.is_none() {
                format!("Mes a mes: la Seguridad Social no está consultada para {y} y no has apuntado nóminas.")
            } else {
                format!("Mes a mes: la Seguridad Social no tiene el detalle de tus nóminas de {y} (solo lo da de las liquidadas con el sistema actual) y no has apuntado ninguna.")
            };
            f.render_widget(Paragraph::new(parrafo(&s, area.width as usize, gris)), resto);
        }
    }

    /// El formulario de la nómina de un mes: la que haya (si hay una) o una nueva.
    fn apuntar(&mut self, ctx: &mut Ctx, i: Option<usize>) {
        let y = ctx.anio;
        let m = i.and_then(|i| self.meses.get(i)).map_or_else(|| mes_nuevo(&ctx.datos, y), |m| m.mes());
        let del_mes: Vec<_> = ctx.datos.nominas.iter().filter(|n| n.anio == y && n.mes == m).collect();
        let (fm, id) = match del_mes.as_slice() {
            [n] => (formulario(&ctx.datos, y, m, Some(n)), Some(n.id.clone())),
            _ => (formulario(&ctx.datos, y, m, None), None),
        };
        self.modo = Modo::Form(Box::new(fm), id);
    }

    /// La nómina del mes elegido: ¿hay una que cambiar?
    fn hay_nomina(&self) -> bool {
        self.meses.get(self.sel).is_some_and(|m| m.nomina.is_some())
    }
}

impl Pantalla for Sueldo {
    fn titulo(&self) -> &'static str {
        "Sueldo"
    }

    fn capturando(&self) -> bool {
        !matches!(self.modo, Modo::Tabla)
    }

    fn al_entrar(&mut self, ctx: &mut Ctx) {
        self.al_dia(ctx);
    }

    fn dibujar(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        self.al_dia(ctx);
        self.dibujar_sueldo(f, area);

        // Lo que haya abierto encima.
        let generacion = ctx.generacion;
        // El detalle se hace con lo de la pantalla: se saca su ventana mientras tanto.
        if let Modo::Detalle(ven) = &mut self.modo {
            let mut ven = std::mem::take(ven);
            let dentro = ventana(f, area, &format!("Tu sueldo de {}, en detalle", self.cache.anio.anio));
            pie_ventana(f, area, linea_atajos(&[("↑↓", "desplazar"), ("Esc", "volver")]));
            ven.dibujar(f, dentro, generacion, |w| self.lineas_detalle(w));
            self.modo = Modo::Detalle(ven);
            return;
        }
        match &mut self.modo {
            Modo::Tabla => {}
            Modo::Mes(i, ven) => {
                let Some(m) = self.meses.get(*i) else { return };
                let t = nombre_mes(&m.ym);
                let t = format!("{}{}", t[..1].to_uppercase(), &t[1..]);
                // Encima de todo, con sus teclas en el borde de abajo.
                let dentro = ventana(f, area, &t);
                pie_ventana(f, area, linea_atajos(&[("← →", "otro mes"), ("n", "nómina"), ("Esc", "volver")]));
                ven.dibujar(f, dentro, generacion, |w| ventana_mes::lineas(&ctx.datos, m, w));
            }
            Modo::Form(fm, _) => fm.dibujar_ventana(f, area, 72),
            Modo::Detalle(_) => {}
        }
    }

    fn tecla(&mut self, k: KeyEvent, ctx: &mut Ctx) -> bool {
        self.al_dia(ctx);
        let n = self.meses.len();
        match &mut self.modo {
            Modo::Form(fm, id) => {
                match fm.tecla(k) {
                    Resultado::Guardar => {
                        let id = id.clone();
                        if let Some(nuevo) = guardar(fm, id.as_deref(), ctx.anio, ctx) {
                            self.modo = Modo::Tabla;
                            self.al_dia(ctx);
                            let m = ctx.datos.nominas.iter().find(|x| x.id == nuevo).map_or(0, |x| x.mes);
                            if let Some(i) = self.meses.iter().position(|x| x.mes() == m) {
                                self.sel = i;
                            }
                        }
                    }
                    Resultado::Cancelar => self.modo = Modo::Tabla,
                    Resultado::Sigue | Resultado::Cambio => {}
                }
                return true;
            }
            Modo::Mes(i, ven) => {
                if !ven.tecla(k) {
                    match k.code {
                        KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace => self.modo = Modo::Tabla,
                        KeyCode::Left if *i > 0 => {
                            self.sel = *i - 1;
                            self.modo = Modo::Mes(self.sel, Ventana::default());
                        }
                        KeyCode::Right if *i + 1 < n => {
                            self.sel = *i + 1;
                            self.modo = Modo::Mes(self.sel, Ventana::default());
                        }
                        KeyCode::Char('n') => {
                            let i = *i;
                            self.apuntar(ctx, Some(i));
                        }
                        _ => {}
                    }
                }
                return true;
            }
            Modo::Detalle(ven) => {
                if !ven.tecla(k) && matches!(k.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace | KeyCode::Char('d')) {
                    self.modo = Modo::Tabla;
                }
                return true;
            }
            Modo::Tabla => {}
        }
        let hay = self.hay_meses();
        match k.code {
            KeyCode::Up if hay => self.sel = self.sel.saturating_sub(1),
            KeyCode::Down if hay => self.sel = (self.sel + 1).min(n.saturating_sub(1)),
            KeyCode::Home if hay => self.sel = 0,
            KeyCode::End if hay => self.sel = n.saturating_sub(1),
            KeyCode::Enter if hay => match self.meses.get(self.sel) {
                Some(m) if m.vacio() => self.apuntar(ctx, Some(self.sel)),
                Some(_) => self.modo = Modo::Mes(self.sel, Ventana::default()),
                None => {}
            },
            KeyCode::Char('n') => self.apuntar(ctx, if hay { Some(self.sel) } else { None }),
            KeyCode::Char('d') if self.reparto.is_some() => self.modo = Modo::Detalle(Ventana::default()),
            _ => return false,
        }
        true
    }

    fn atajos(&self) -> Vec<(&'static str, &'static str)> {
        match &self.modo {
            Modo::Form(..) => vec![("Tab ↓", "siguiente"), ("← →", "mes"), ("Ctrl+S", "guardar"), ("Esc", "cancelar")],
            Modo::Mes(..) => vec![("← →", "otro mes"), ("n", "nómina del mes"), ("↑↓", "desplazar"), ("Esc", "volver")],
            Modo::Detalle(_) => vec![("↑↓", "desplazar"), ("Esc", "volver")],
            Modo::Tabla => {
                let mut v = if self.hay_meses() {
                    let vacio = self.meses.get(self.sel).is_none_or(|m| m.vacio());
                    let n = if self.hay_nomina() { "cambiar nómina" } else { "apuntar nómina" };
                    vec![("↑↓", "mes"), ("Enter", if vacio { "apuntar nómina" } else { "ver el mes" }), ("n", n)]
                } else {
                    vec![("n", "apuntar nómina")]
                };
                if self.reparto.is_some() {
                    v.push(("d", "detalle"));
                }
                v
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::dominio::fmt::{self, r2};
    use crate::dominio::renta::{Cuotas, Renta, Trabajo};
    use crate::dominio::tgss::{ConceptoSs, Liquidacion};
    use crate::dominio::{Datos, Nomina};
    use crate::tui::prueba::{app_con, ir, pantalla, teclas};
    use crate::tui::App;

    /// La liquidación normal de un mes con un sueldo de `sueldo` en `empresa`, con los tipos de 2025 de un contrato
    /// indefinido de oficina (inventada, con los nombres de concepto que da la Seguridad Social).
    fn liquidacion(empresa: &str, sueldo: f64) -> Liquidacion {
        let c = |concepto: &str, e: f64, t: f64| {
            let (empresa, trabajador) = (r2(sueldo * e / 100.0), r2(sueldo * t / 100.0));
            ConceptoSs { concepto: concepto.into(), base: sueldo, empresa, trabajador, total: r2(empresa + trabajador) }
        };
        let conceptos = vec![
            c("CONTINGENCIAS COMUNES", 23.60, 4.70),
            c("OTRAS COTIZACIONES", 6.30, 1.65),
            c("ACCIDENTES DE TRABAJO Y ENFERMEDADES PROFESIONALES", 1.50, 0.0),
            c("MECANISMO DE EQUIDAD INTERGENERACIONAL", 0.67, 0.13),
        ];
        let suma = |f: fn(&ConceptoSs) -> f64| r2(conceptos.iter().map(f).sum());
        let (cuota_empresa, cuota_trabajador) = (suma(|c| c.empresa), suma(|c| c.trabajador));
        Liquidacion { empresa: empresa.into(), tipo: "L00".into(), conceptos, cuota_empresa, cuota_trabajador, ..Default::default() }
    }

    /// Los meses `meses` del año `y`, liquidados por cada empresa con su sueldo al mes.
    fn con_ss(d: &mut Datos, y: i32, meses: std::ops::RangeInclusive<u32>, empresas: &[(&str, f64)]) {
        for m in meses {
            d.tgss.nomina.meses.insert(format!("{y}-{m:02}"), empresas.iter().map(|(e, s)| liquidacion(e, *s)).collect());
        }
    }

    /// Una Renta con solo sueldo (inventada): lo cobrado en dinero y en especie, tu Seguridad Social, lo retenido y
    /// la cuota, todo en la base general.
    fn renta(y: i32, dinerario: f64, especie: f64, ss: f64, retenciones: f64, cuota: f64) -> Renta {
        let integros = r2(dinerario + especie);
        let neto = r2(integros - ss - 2000.0);
        let trabajo = Trabajo { dinerario, especie, integros, ss, neto: Some(neto), neto_reducido: Some(neto), retenciones: Some(retenciones) };
        let cuotas = Cuotas { base_general: neto, liquidable_general: neto, general: cuota, integra: cuota, liquida: cuota, ..Default::default() };
        Renta { ejercicio: y, trabajo: Some(trabajo), cuotas: Some(cuotas), cuota, resultado: r2(cuota - retenciones), pagos_cuenta: retenciones, ..Default::default() }
    }

    fn en(d: Datos, y: i32) -> App {
        let mut a = app_con(d, std::path::Path::new("/nada"));
        a.ctx.anio = y;
        ir(&mut a, "Sueldo");
        a
    }

    /// Para ver los casos: `VER=1 cargo test --lib empleo_sueldo -- --nocapture`.
    fn ver(a: &mut App, w: u16, h: u16) -> String {
        let p = pantalla(a, w, h);
        if std::env::var("VER").is_ok() {
            println!("{p}");
        }
        p
    }

    /// La línea de la escalera de `p` que empieza (sin contar los espacios) por `et`: sin el menú y sin la columna de
    /// la derecha.
    fn fila(p: &str, et: &str) -> String {
        let p = crate::tui::prueba::sin_menu(p);
        let izq = |l: &str| l.chars().take(super::FIN as usize + 2).collect::<String>().trim().to_string();
        p.lines().map(izq).find(|l| l.starts_with(et)).unwrap_or_else(|| panic!("falta «{et}»:\n{p}"))
    }

    /// Lo tuyo solo de la Seguridad Social, en el año en curso (el caso de no tener ni Renta ni nóminas apuntadas):
    /// la escalera de la calculadora con lo cotizado (≈) y, como no se sabe lo que te retienen, lo que le toca a tu
    /// sueldo (≈, lo mismo que cuenta el Inicio). Lo de al mes, en los meses liquidados. Con «d», el detalle: lo
    /// cotizado por grupos con su % de la base, y lo que faltaría con el IRPF. Las cifras, las mismas que en Inicio.
    #[test]
    fn solo_la_seguridad_social_del_anio_en_curso() {
        let y = fmt::anio_actual();
        let mut d = Datos::default();
        con_ss(&mut d, y, 1..=10, &[("Empresa Inventada SL", 3000.0)]);
        let irpf = crate::informe::prevision::retencion_justa(&d, y, &fmt::hoy(), 30000.0, 1944.0);
        let mut a = en(d, y);
        let p = ver(&mut a, 120, 40);
        assert!(fila(&p, "coste para tu empresa").ends_with("≈ 39.621,00 €"), "{p}");
        assert!(fila(&p, "− Seguridad Social pagada por la empresa").ends_with(" 9.621,00 €"), "{p}");
        assert!(fila(&p, "= tu sueldo bruto").ends_with("≈ 30.000,00 €"), "{p}");
        assert!(fila(&p, "− Seguridad Social pagada por ti").ends_with(" 1.944,00 €"), "{p}");
        assert!(fila(&p, "− IRPF pagado por ti").ends_with(&format!("≈ {}", fmt::eur(irpf))), "lo que le toca a tu sueldo: {p}");
        assert!(p.contains("si es lo justo: apunta tus nóminas (n)"), "{p}");
        let queda = r2(30000.0 - 1944.0 - irpf);
        assert!(fila(&p, "= te queda").ends_with(&format!("≈ {}", fmt::eur(queda))), "{p}");
        assert!(fila(&p, "te queda al mes, de media (10 meses)").ends_with(&format!("≈ {}", fmt::eur(queda / 10.0))), "{p}");
        assert!(p.contains("pagas el") && p.contains("d detalle"), "{p}");
        teclas(&mut a, "d");
        let det = ver(&mut a, 120, 40);
        assert!(det.contains(&format!("Tu sueldo de {y}, en detalle")), "{det}");
        for (et, cifra) in [("Pensiones, bajas y demás · 23,60 %", "7.080,00 €"), ("Accidentes de trabajo · 1,50 %", "450,00 €"), ("Pensiones, bajas y demás · 4,70 %", "1.410,00 €")] {
            assert!(det.lines().any(|l| l.contains(et) && l.contains(cifra)), "falta {et}: {det}");
        }
        assert!(det.contains("base de cotización: 30.000,00 €") && det.contains(&format!("te quedarían unos {}", fmt::eur(queda))), "{det}");
        teclas(&mut a, "<esc>");
        assert!(!ver(&mut a, 120, 40).contains("en detalle"));
        // En Inicio, lo mismo.
        ir(&mut a, "Inicio");
        let ini = ver(&mut a, 120, 40);
        assert!(ini.contains("39.621,00 €") && ini.contains("9.621,00 €") && ini.contains("1.944,00 €"), "{ini}");
    }

    /// Con solo una nómina apuntada de once meses liquidados, los otros diez cuentan igual: su sueldo, lo cotizado, y
    /// su IRPF, al mismo % que en la apuntada (≈). Antes salía el sueldo de un mes menos las cotizaciones de once.
    #[test]
    fn con_solo_algunas_nominas_los_demas_meses_se_estiman() {
        let y = fmt::anio_actual();
        let mut d = Datos::default();
        con_ss(&mut d, y, 1..=11, &[("Empresa Inventada SL", 2500.0)]);
        d.nominas.push(Nomina { id: "n11".into(), anio: y, empresa: "Empresa Inventada SL".into(), mes: 11, dinerario: 2500.0, retenciones: 375.0, ss: 162.0, ..Default::default() });
        let det = crate::informe::anio::detalle(&d, y);
        let r = crate::informe::reparto::reparto(&d, &det, None);
        assert_eq!((det.anio.queda, r.total.queda), (21593.0, 21593.0));
        assert_eq!((det.anio.sin_apuntar.meses, det.anio.sin_apuntar.sueldo, det.anio.sin_apuntar.irpf), (10, 25000.0, 3750.0));
        let mut a = en(d, y);
        let p = ver(&mut a, 120, 40);
        assert!(fila(&p, "coste para tu empresa").ends_with("≈ 36.319,25 €"), "{p}");
        assert!(fila(&p, "= tu sueldo bruto").ends_with("≈ 27.500,00 €"), "{p}");
        assert!(fila(&p, "− Seguridad Social pagada por ti").ends_with(" 1.782,00 €"), "{p}");
        assert!(fila(&p, "− IRPF pagado por ti").ends_with("≈ 4.125,00 €"), "{p}");
        assert!(fila(&p, "= te queda").ends_with("≈ 21.593,00 €"), "{p}");
        assert!(fila(&p, "te queda al mes, de media (11 meses)").ends_with("≈ 1.963,00 €"), "{p}");
        assert!(p.contains("estimado en parte: 10 meses sin nómina apuntada"), "{p}");
        teclas(&mut a, "d");
        let detalle = ver(&mut a, 120, 40);
        assert!(detalle.contains("Aproximado: 10 meses sin nómina apuntada"), "{detalle}");
        teclas(&mut a, "<esc>");
        // En Inicio, lo mismo, y dicho.
        ir(&mut a, "Inicio");
        let ini = ver(&mut a, 120, 40);
        assert!(ini.contains("27.500,00 €") && ini.contains("4.125,00 €") && ini.contains("21.593,00 €"), "{ini}");
        assert!(ini.contains("estimado en parte: 10 meses sin nómina apuntada"), "{ini}");
    }

    /// Con la Renta y la Seguridad Social, de dos empresas y con algo en especie: el IRPF, el de la Renta (con lo
    /// retenido en el detalle); lo de al mes, en los doce meses. A 100 y a 80 columnas, una columna debajo de otra.
    #[test]
    fn con_la_renta_dos_empresas_y_especie() {
        let y = fmt::anio_actual() - 1;
        let mut d = Datos::default();
        con_ss(&mut d, y, 1..=12, &[("Empresa Inventada SL", 2500.0), ("Otra Empresa de Prueba SA", 500.0)]);
        d.lecturas.rentas.insert(y, renta(y, 35400.0, 600.0, 2332.80, 5600.0, 5450.0));
        let mut a = en(d, y);
        let p = ver(&mut a, 120, 40);
        assert!(p.contains("en Empresa Inventada SL y Otra Empresa de Prueba SA, según tu Renta"), "{p}");
        assert!(fila(&p, "coste para tu empresa").ends_with(" 47.545,20 €") && fila(&p, "= tu sueldo bruto").ends_with(" 36.000,00 €"), "{p}");
        assert!(fila(&p, "− IRPF (el de tu Renta)").ends_with(" 5.450,00 €"), "{p}");
        assert!(fila(&p, "= te quedó").ends_with(" 28.217,20 €") && p.contains("de ello, 600,00 € en especie"), "{p}");
        assert!(fila(&p, "te quedó al mes, de media ").ends_with(" 2.351,43 €"), "en doce meses, sin decirlo: {p}");
        assert!(p.contains("pagas el 41 % en impuestos (11 %) y cotizaciones (30 %)") && p.contains("¿te retuvieron bien?"), "{p}");
        // Más estrecho, una columna debajo de otra y sin filas de aire: aún se ven tres meses (hasta el elegido).
        let p = ver(&mut a, 100, 30);
        assert!(p.contains("= te quedó") && p.contains("¿te retuvieron bien?") && ["octubre", "noviembre", "diciembre"].iter().all(|m| p.contains(m)), "{p}");
        let p = ver(&mut a, 80, 24);
        assert!(p.contains("coste para tu empresa") && p.contains("d detalle"), "{p}");
        teclas(&mut a, "d");
        let det = ver(&mut a, 100, 40);
        assert!(det.contains("Lo que pagó tu empresa por ti") && det.contains("47.545,20 €") && det.contains("En tus nóminas te retuvieron 5.600,00 €"), "{det}");
        assert!(det.contains("Desempleo, FOGASA y formación · 6,30 %") && det.contains("Desempleo, FOGASA y formación · 1,65 %"), "{det}");
    }

    /// Solo con la Renta (sin la Seguridad Social): desde el bruto, con tu Seguridad Social de la Renta y sin lo de
    /// al mes (no se sabe en cuántos meses). Con tus nóminas apuntadas, lo retenido de verdad (sin «≈»).
    #[test]
    fn solo_la_renta_y_con_nominas() {
        let y = fmt::anio_actual() - 2;
        let mut d = Datos::default();
        d.lecturas.rentas.insert(y, renta(y, 24000.0, 0.0, 1524.0, 3240.0, 3204.96));
        let mut a = en(d, y);
        let p = ver(&mut a, 120, 30);
        assert!(!p.contains("coste para tu empresa") && !p.contains("al mes"), "{p}");
        assert!(fila(&p, "tu sueldo bruto").ends_with(" 24.000,00 €") && fila(&p, "− Seguridad Social pagada por ti").ends_with(" 1.524,00 €"), "{p}");
        assert!(fila(&p, "= te quedó").ends_with(" 19.271,04 €"), "{p}");
        let y = fmt::anio_actual();
        let mut d = Datos::default();
        con_ss(&mut d, y, 1..=10, &[("Empresa Inventada SL", 3000.0)]);
        for m in 1..=10 {
            d.nominas.push(Nomina { id: format!("n{m}"), anio: y, empresa: "Empresa Inventada SL".into(), mes: m, dinerario: 3000.0, especie: 0.0, retenciones: 450.0, ss: 194.40, doc: String::new() });
        }
        let mut a = en(d, y);
        let p = ver(&mut a, 120, 40);
        assert!(fila(&p, "− IRPF pagado por ti").ends_with(" 4.500,00 €") && !p.contains("≈ 4.500") && !p.contains("si es lo justo"), "{p}");
        assert!(fila(&p, "te queda al mes, de media (10 meses)").ends_with(" 2.355,60 €"), "{p}");
    }
}
