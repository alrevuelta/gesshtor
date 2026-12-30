//! Ordenar en filas el texto que lee el OCR, como lo leería una persona: una línea por fila de la imagen y, dentro de
//! la fila, «   » (3 espacios) entre columnas y « » entre palabras. Endereza las fotos un poco giradas.
//! Es lo mismo que `lineas.py` del modelo que lee los recibos (con lo que se entrenó).

/// Un trozo de texto que ha leído el OCR, con las cuatro esquinas de su caja (arriba-izq, arriba-der, abajo-der,
/// abajo-izq).
pub struct Item {
    pub q: [(f32, f32); 4],
    pub t: String,
}

struct Geo {
    w: f64,
    h: f64,
    ang: f64,
    mx: f64,
    my: f64,
}

fn geo(it: &Item) -> Geo {
    let p = |i: usize| (it.q[i].0 as f64, it.q[i].1 as f64);
    let ((ax, ay), (bx, by), (cx, cy), (dx, dy)) = (p(0), p(1), p(2), p(3));
    let w = (bx - ax).hypot(by - ay);
    let h = ((dx - ax).hypot(dy - ay) + (cx - bx).hypot(cy - by)) / 2.0;
    Geo { w, h: h.max(1.0), ang: (by - ay).atan2(bx - ax), mx: (ax + bx + cx + dx) / 4.0, my: (ay + by + cy + dy) / 4.0 }
}

/// Mediana ponderada (por anchura) del ángulo del borde de arriba de las cajas anchas: lo que está girada la foto.
fn angulo_global(geos: &[Geo]) -> f64 {
    let mut cand: Vec<(f64, f64)> =
        geos.iter().filter(|g| g.w > 3.0 * g.h && g.ang.abs() < 0.35).map(|g| (g.ang, g.w)).collect();
    cand.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let tot: f64 = cand.iter().map(|c| c.1).sum();
    let mut acc = 0.0;
    for (a, w) in cand {
        acc += w;
        if acc >= tot / 2.0 {
            return a;
        }
    }
    0.0
}

/// (y, x_izq, x_der, alto, texto), ya enderezado.
type Elem = (f64, f64, f64, f64, String);

fn filas(items: &[Item]) -> Vec<Vec<Elem>> {
    let items: Vec<&Item> = items.iter().filter(|it| !it.t.trim().is_empty()).collect();
    let geos: Vec<Geo> = items.iter().map(|it| geo(it)).collect();
    let a = angulo_global(&geos);
    let (ca, sa) = ((-a).cos(), (-a).sin());
    let mut elems: Vec<Elem> = items
        .iter()
        .zip(&geos)
        .map(|(it, g)| {
            let rx = g.mx * ca - g.my * sa;
            let ry = g.mx * sa + g.my * ca;
            (ry, rx - g.w / 2.0, rx + g.w / 2.0, g.h, it.t.trim().to_string())
        })
        .collect();
    elems.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Cada fila: (y media, alto medio, trozos). Un trozo va a la fila más cercana de las 3 últimas si está a menos de
    // medio alto; si no, empieza otra.
    let mut rows: Vec<(f64, f64, Vec<Elem>)> = Vec::new();
    for e in elems {
        let (y, h) = (e.0, e.3);
        let desde = rows.len().saturating_sub(3);
        let mejor = (desde..rows.len())
            .filter(|&i| (y - rows[i].0).abs() < 0.5 * h.min(rows[i].1))
            .reduce(|m, i| if (y - rows[i].0).abs() < (y - rows[m].0).abs() { i } else { m });
        match mejor {
            None => rows.push((y, h, vec![e])),
            Some(m) => {
                let r = &mut rows[m];
                let n = r.2.len() as f64;
                r.0 = (r.0 * n + y) / (n + 1.0);
                r.1 = (r.1 * n + h) / (n + 1.0);
                r.2.push(e);
            }
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, _, mut es)| {
            es.sort_by(|a, b| a.1.total_cmp(&b.1));
            es
        })
        .collect()
}

/// El texto por filas. `col`: el hueco (en anchos de carácter) a partir del cual se separa con 3 espacios.
pub fn texto(items: &[Item], col: f64) -> String {
    let mut lineas = Vec::new();
    for fila in filas(items) {
        let mut anchos: Vec<f64> = fila.iter().map(|e| (e.2 - e.1) / (e.4.chars().count().max(1) as f64)).collect();
        anchos.sort_by(f64::total_cmp);
        let cw = anchos.get(anchos.len() / 2).copied().unwrap_or(10.0);
        let mut s = String::new();
        let mut prev: Option<f64> = None;
        for e in &fila {
            if let Some(p) = prev {
                s.push_str(if e.1 - p > col * cw { "   " } else { " " });
            }
            s.push_str(&e.4);
            prev = Some(e.2);
        }
        lineas.push(s);
    }
    lineas.join("\n")
}

/// Las letras que algunos PDF guardan raras, a su forma normal: las chinas «de radical» y las ligaduras (ﬁ); y ° por
/// º, que el OCR confunde. Como al entrenar.
pub fn limpia(t: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '\u{2e80}'..='\u{2fdf}' | '\u{f900}'..='\u{faff}' | '\u{fb00}'..='\u{fb06}' => s.extend(c.nfkc()),
            '°' => s.push('º'),
            _ => s.push(c),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letras_raras() {
        assert_eq!(limpia("N° o\u{fb01}cina ⾦額 12,50 €"), "Nº oficina 金額 12,50 €");
    }

    fn caja(x0: f32, y0: f32, x1: f32, y1: f32, t: &str) -> Item {
        Item { q: [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], t: t.into() }
    }

    #[test]
    fn filas_y_columnas() {
        // Dos filas, desordenadas; en la segunda, un hueco grande (columna) y uno pequeño (palabra).
        let items = [
            caja(300.0, 52.0, 360.0, 72.0, "12,50"),
            caja(10.0, 10.0, 90.0, 30.0, "TIQUE"),
            caja(10.0, 50.0, 70.0, 70.0, "TOTAL"),
            caja(75.0, 51.0, 115.0, 71.0, "EUR"),
            caja(10.0, 90.0, 50.0, 90.0, "   "),
        ];
        assert_eq!(texto(&items, 2.5), "TIQUE\nTOTAL EUR   12,50");
    }
}
