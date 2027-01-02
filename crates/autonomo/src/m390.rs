//! Modelo 390 · el resumen anual del IVA: el resumen de tus cuatro 303, con lo devengado y lo deducible por tipos, según
//! las instrucciones oficiales del 390 de 2025 (sede.agenciatributaria.gob.es → IVA → Modelo 390 → Instrucciones).
//!
//! Se presenta con el 303 del 4T, hasta el 30 de enero. No lo presentan quienes llevan los libros del IVA en la sede de
//! la AEAT (SII) ni quienes solo tienen el régimen simplificado o alquileres.
//!
//! Las tablas de casillas (`BASES`, `CUOTAS`, `PAREJAS`, `VOLUMEN`, `DEDUCCIONES`) son las de gesshtor, copiadas.
use crate::autonomo::{Autonomo, Modelo, Negativo};
use crate::casillas::Casillas;
use crate::categorias::Categoria;
use crate::eur::Eur;
use crate::fecha::Trimestre;
use crate::hechos::{Gasto, Operacion};
use crate::iva::Iva;
use crate::m130::Memo;
use crate::m303::{resultado_del_periodo, Doc};

/// Bases del IVA devengado (de todos los años desde 2020: las que no tiene un año valen 0). Su suma es la 33.
const BASES: [u32; 47] = [
    700, 667, 1, 702, 669, 3, 5, // régimen ordinario
    704, 671, 500, 706, 673, 502, 504, // operaciones intragrupo
    708, 675, 643, 710, 677, 645, 647, // criterio de caja
    712, 679, 7, 714, 681, 9, 11, // bienes usados
    13, // agencias de viajes
    716, 683, 21, 718, 685, 23, 25, // adquisiciones intracomunitarias de bienes
    720, 687, 545, 722, 689, 547, 551, // adquisiciones intracomunitarias de servicios
    27, 29, 649, 31, // inversión del sujeto pasivo y modificaciones
];
/// Sus cuotas, en el mismo orden. Su suma es la 34.
const CUOTAS: [u32; 47] = [
    701, 668, 2, 703, 670, 4, 6, //
    705, 672, 501, 707, 674, 503, 505, //
    709, 676, 644, 711, 678, 646, 648, //
    713, 680, 8, 715, 682, 10, 12, //
    14, //
    717, 684, 22, 719, 686, 24, 26, //
    721, 688, 546, 723, 690, 548, 552, //
    28, 30, 650, 32,
];

/// Cómo pasa al 390 una pareja de casillas (base y cuota) del 303.
enum Destino {
    /// A una pareja fija del 390.
    Fija(u32, u32),
    /// Por tipos (4, 10 y 21 %), con su total si lo tiene; las adquisiciones intracomunitarias, también separando
    /// bienes y servicios (bienes, servicios). Lo de otro tipo (el 5 % de 2022–2024), al total, y se dice
    /// (`Calculado::sin_repartir`): la app no reparte esos tipos.
    PorTipo { bienes: [(u32, u32); 3], servicios: [(u32, u32); 3], total: Option<[(u32, u32); 2]> },
}

/// De cada pareja del 303 a la del 390 (instrucciones del 390, apartado 5: régimen general).
const PAREJAS: [(u32, u32, Destino); 11] = [
    // El 0 %: «01 a 06, 700 a 703 y 667 a 670 Régimen ordinario: … gravadas, a los tipos del 0%, 4%,10% y 21 %»
    // (instrucciones del 390 de 2025).
    (150, 152, Destino::Fija(700, 701)),
    (1, 3, Destino::Fija(1, 2)),
    (4, 6, Destino::Fija(3, 4)),
    (7, 9, Destino::Fija(5, 6)),
    (12, 13, Destino::Fija(27, 28)),
    (14, 15, Destino::Fija(29, 30)),
    // Adquisiciones intracomunitarias: de bienes (21-26) y de servicios (545-552).
    (10, 11, Destino::PorTipo { bienes: [(21, 22), (23, 24), (25, 26)], servicios: [(545, 546), (547, 548), (551, 552)], total: None }),
    // IVA deducible en operaciones interiores, corrientes (48-49) y de bienes de inversión (50-51).
    (28, 29, Destino::PorTipo { bienes: [(190, 191), (603, 604), (605, 606)], servicios: [(190, 191), (603, 604), (605, 606)], total: Some([(48, 49), (48, 49)]) }),
    (30, 31, Destino::PorTipo { bienes: [(196, 197), (611, 612), (613, 614)], servicios: [(196, 197), (611, 612), (613, 614)], total: Some([(50, 51), (50, 51)]) }),
    // En adquisiciones intracomunitarias: bienes corrientes (56-57) y servicios (597-598); bienes de inversión (58-59).
    (36, 37, Destino::PorTipo { bienes: [(214, 215), (627, 628), (629, 630)], servicios: [(587, 588), (635, 636), (637, 638)], total: Some([(56, 57), (597, 598)]) }),
    (38, 39, Destino::PorTipo { bienes: [(220, 221), (631, 632), (633, 634)], servicios: [(220, 221), (631, 632), (633, 634)], total: Some([(58, 59), (58, 59)]) }),
];

/// Volumen de operaciones (apartado 10): de la casilla del 303 a la del 390.
const VOLUMEN: [(u32, u32); 4] = [(59, 103), (60, 104), (120, 110), (122, 125)];

/// Las deducciones: su suma es la 64.
const DEDUCCIONES: [u32; 15] = [49, 513, 51, 521, 53, 55, 57, 59, 598, 61, 661, 62, 652, 63, 522];


/// Lo calculado del 390 y lo que no se ha sabido repartir por tipos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calculado {
    pub casillas: Casillas,
    /// Las casillas de total (48, 597…) que llevan algo que no se sabe a qué tipo va: de un 303 presentado sin tus gastos de
    /// ese trimestre. Hay que repartirlas a mano.
    pub sin_repartir: Vec<u32>,
    /// Se conocen todos los 303 del año (presentados o con tus facturas y gastos): si no, el 390 sale a medias.
    pub completo: bool,
}

/// Las casillas del 390 que reparten por tipos lo de una casilla del 303.
pub fn por_tipos() -> impl Iterator<Item = u32> {
    PAREJAS.iter().flat_map(|(_, _, d)| match d {
        Destino::PorTipo { bienes, servicios, .. } => bienes.iter().chain(servicios.iter()).flat_map(|(b, c)| [*b, *c]).collect(),
        Destino::Fija(..) => Vec::new(),
    })
}

/// ¿Es un servicio (y no un bien) lo que compraste a una empresa de la UE? Lo dice su categoría.
fn servicio(g: &Gasto) -> bool {
    g.categoria.datos().amort.is_none() && !matches!(g.categoria, Categoria::Material | Categoria::Compras)
}

fn suma(c: &Casillas, ks: &[u32]) -> Eur {
    ks.iter().map(|k| c.v(*k)).sum()
}

fn suma_a(c: &mut Casillas, k: u32, v: Eur) {
    if !v.es_cero() {
        c.suma(k, v);
    }
}

impl Autonomo {
    /// La última autoliquidación del año: la del 4T, o la del último trimestre presentado o con datos si en tu perfil no
    /// está la fecha de alta y después no hay nada (te diste de baja).
    fn ultimo_trimestre(&self, anio: i32) -> Trimestre {
        if self.alta.is_some() {
            return Trimestre::TODOS.into_iter().rev().find(|&q| self.en_actividad(anio, q)).unwrap_or(Trimestre::T4);
        }
        let con_algo = |q: Trimestre| {
            let (desde, hasta) = q.periodo(anio);
            self.consta(Modelo::M303, anio, Some(q)) || !self.apuntes_303(desde, hasta).is_empty()
        };
        Trimestre::TODOS.into_iter().rev().find(|&q| con_algo(q)).unwrap_or(Trimestre::T4)
    }

    /// El 390 de un año con tus 303: los que cuentan (presentados, si se han leído; si no, calculados con tus datos). Lo de
    /// cada 303 se reparte por tipos con tus facturas y gastos de ese trimestre si suman lo mismo; si no (un 303 presentado
    /// sin tus gastos), por la proporción de su cuota si es justo un tipo; y si no, va al total y se dice.
    pub fn modelo_390(&self, anio: i32) -> Calculado {
        let memo = &mut Memo::default();
        let mut c = Casillas::new();
        let mut sin_repartir = Vec::new();
        let ultimo = self.ultimo_trimestre(anio);
        let trimestres: Vec<Trimestre> = Trimestre::TODOS.into_iter().filter(|&q| q <= ultimo).collect();
        let cuenta: Vec<Casillas> = trimestres.iter().map(|&q| self.cuenta(Modelo::M303, anio, q, memo)).collect();
        let completo = trimestres.iter().all(|&q| {
            let (desde, hasta) = q.periodo(anio);
            self.leido(Modelo::M303, anio, q).is_some() || !self.apuntes_303(desde, hasta).is_empty()
        });
        for (c303, &q) in cuenta.iter().zip(&trimestres) {
            let (desde, hasta) = q.periodo(anio);
            let apuntes = self.apuntes_303(desde, hasta);
            for (kb, kc, destino) in &PAREJAS {
                let (b, cu) = (c303.v(*kb), c303.v(*kc));
                match destino {
                    Destino::Fija(xb, xc) => {
                        suma_a(&mut c, *xb, b);
                        suma_a(&mut c, *xc, cu);
                    }
                    Destino::PorTipo { bienes, servicios, total } => {
                        let suyos: Vec<_> = apuntes.iter().filter(|a| a.kb == *kb).collect();
                        let (sb, sc) = (suyos.iter().map(|a| a.base).sum::<Eur>(), suyos.iter().map(|a| a.cuota).sum::<Eur>());
                        // El de cada tipo del 390 (4, 10 y 21 %); otro, ninguno.
                        let tipo = |t: Iva| match t {
                            Iva::Superreducido => Some(0),
                            Iva::Reducido => Some(1),
                            Iva::General => Some(2),
                            Iva::Cero | Iva::Otro(_) => None,
                        };
                        // (es un servicio, su tipo, base, cuota): con tus documentos si suman lo mismo; si no, por la
                        // proporción de la cuota si es justo un tipo; y si no, sin tipo.
                        let partes: Vec<(bool, Option<usize>, Eur, Eur)> = if sb == b && sc == cu {
                            let es_servicio = |doc: &Doc| match doc {
                                Doc::Gasto(g) => servicio(g),
                                Doc::Factura(_) => true,
                            };
                            suyos.iter().map(|a| (es_servicio(&a.doc), tipo(a.tipo), a.base, a.cuota)).collect()
                        } else {
                            let t = [Iva::Superreducido, Iva::Reducido, Iva::General].into_iter().find(|t| b.por(t.pct()) == cu && !b.es_cero());
                            vec![(true, t.and_then(tipo), b, cu)]
                        };
                        for (es_servicio, t, base, cuota) in partes {
                            match (t, total) {
                                (Some(t), _) => {
                                    let (xb, xc) = if es_servicio { servicios[t] } else { bienes[t] };
                                    suma_a(&mut c, xb, base);
                                    suma_a(&mut c, xc, cuota);
                                    if let Some(tot) = total {
                                        let (tb, tc) = tot[usize::from(es_servicio)];
                                        suma_a(&mut c, tb, base);
                                        suma_a(&mut c, tc, cuota);
                                    }
                                }
                                // Sin tipo: al total, y se dice.
                                (None, Some(tot)) => {
                                    let (tb, tc) = tot[usize::from(es_servicio)];
                                    suma_a(&mut c, tb, base);
                                    suma_a(&mut c, tc, cuota);
                                    if !base.es_cero() || !cuota.es_cero() {
                                        sin_repartir.push(tb);
                                    }
                                }
                                // Sin total en el 390 (adquisiciones intracomunitarias): a servicios al 21 %, y se dice.
                                (None, None) => {
                                    let (xb, xc) = servicios[2];
                                    suma_a(&mut c, xb, base);
                                    suma_a(&mut c, xc, cuota);
                                    sin_repartir.push(xb);
                                }
                            }
                        }
                    }
                }
            }
            for (k303, k390) in VOLUMEN {
                suma_a(&mut c, k390, c303.v(k303));
            }
            // Las operaciones exentas sin derecho a deducción (art. 20 LIVA) no van en el 303.
            for f in self.facturas.iter().filter(|f| f.operacion == Operacion::Exenta && (desde..=hasta).contains(&f.devengo())) {
                suma_a(&mut c, 105, f.totales().base);
            }
        }
        // Totales y resultado (apartados 5, 7 y 10). El volumen en régimen general (99) son las bases de lo vendido con IVA,
        // sin las modificaciones de otros años (29); con las del 0 % («Se incluirán en esta casilla las operaciones a tipo
        // cero», instrucciones del 390 de 2025).
        let (c33, c34, c64) = (suma(&c, &BASES), suma(&c, &CUOTAS), suma(&c, &DEDUCCIONES));
        let c65 = c34 - c64;
        let c99 = c.v(700) + c.v(1) + c.v(3) + c.v(5);
        suma_a(&mut c, 99, c99);
        let c108 = suma(&c, &[99, 103, 104, 105, 110, 125]);
        // 85: lo pendiente de años anteriores (la 110 del 1T) que se aplicó en el año (en las 78).
        let pendiente = cuenta.first().map(|c| c.v(110)).unwrap_or_default();
        let aplicado: Eur = cuenta.iter().map(|c| c.v(78)).sum();
        let c85 = pendiente.min(aplicado).max(Eur::CERO);
        suma_a(&mut c, 85, c85);
        for (k, x) in [(33, c33), (34, c34), (47, c34), (64, c64), (65, c65), (84, c65), (86, c65 - c85), (108, c108)] {
            c.pon(k, x);
        }
        // 95: lo que salió a ingresar; 97/98: el resultado negativo de la última, a compensar o a devolver; 662: lo que salió a
        // compensar en los demás trimestres y no se aplicó en el año.
        let resultados: Vec<Eur> = cuenta.iter().map(resultado_del_periodo).collect();
        suma_a(&mut c, 95, resultados.iter().filter(|r| r.es_positivo()).copied().sum());
        if let Some(&r) = resultados.last().filter(|r| r.es_negativo()) {
            let k = if self.negativo_303(anio, ultimo) == Negativo::Devolver { 98 } else { 97 };
            suma_a(&mut c, k, -r);
        }
        let generado: Eur = trimestres
            .iter()
            .enumerate()
            .filter(|&(i, &q)| q < ultimo && resultados[i].es_negativo() && self.negativo_303(anio, q) == Negativo::Compensar)
            .map(|(i, _)| -resultados[i])
            .sum();
        suma_a(&mut c, 662, (generado - (aplicado - c85)).max(Eur::CERO));
        sin_repartir.sort();
        sin_repartir.dedup();
        Calculado { casillas: c, sin_repartir, completo }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::Origen;
    use crate::eur::Porcentaje;
    use crate::pruebas::{factura, gasto};

    /// El 390 con tus facturas y gastos del año: por tipos, el volumen y lo que quedó a compensar.
    #[test]
    fn el_resumen_de_tus_303() {
        let mut a = Autonomo::new();
        a.agrega_factura(factura("2026-02-10", Operacion::Nacional, 1000, 21));
        a.agrega_factura(factura("2026-05-10", Operacion::Fuera, 3000, 21));
        a.agrega_factura(factura("2026-11-10", Operacion::Ue, 500, 21));
        a.agrega_gasto(gasto("2026-02-01", Origen::Espana, 100, 21));
        a.agrega_gasto(gasto("2026-05-01", Origen::Espana, 2000, 21));
        a.agrega_gasto(gasto("2026-08-01", Origen::Espana, 50, 10));
        a.agrega_gasto(gasto("2026-11-01", Origen::Ue, 40, 21));
        let r = a.modelo_390(2026);
        let c = &r.casillas;
        let e = |x: f64| Eur::de_f64(x);
        assert!(r.completo && r.sin_repartir.is_empty());
        assert_eq!((c.v(5), c.v(6), c.v(551), c.v(552)), (e(1000.0), e(210.0), e(40.0), e(8.4)));
        assert_eq!((c.v(605), c.v(606), c.v(603), c.v(604), c.v(48), c.v(49)), (e(2100.0), e(441.0), e(50.0), e(5.0), e(2150.0), e(446.0)));
        assert_eq!((c.v(637), c.v(638), c.v(597), c.v(598)), (e(40.0), e(8.4), e(40.0), e(8.4)));
        assert_eq!((c.v(33), c.v(34), c.v(64), c.v(65)), (e(1040.0), e(218.4), e(454.4), e(-236.0)));
        assert_eq!((c.v(99), c.v(103), c.v(110), c.v(108)), (e(1000.0), e(500.0), e(3000.0), e(4500.0)));
        // 1T: 189 € a ingresar; 2T −420 y 3T −5, a compensar; el 4T sale 0 (8,40 − 8,40) y se pide devolver: con los 425
        // pendientes (98); no queda nada en la 662.
        assert_eq!(c.v(95), e(189.0));
        assert_eq!((c.v(97), c.v(98), c.v(662)), (e(0.0), e(425.0), e(0.0)));
    }

    /// El 0 %, en su casilla del 390 (y en el volumen); un gasto con un tipo que no es de los de hoy (el 5 % de la luz de
    /// 2023) no va al 21 %: va al total, y se dice que hay que repartirlo a mano.
    #[test]
    fn cada_tipo_en_su_casilla() {
        let mut a = Autonomo::new();
        a.agrega_factura(factura("2026-02-10", Operacion::Nacional, 1000, 21));
        a.agrega_factura(factura("2026-02-10", Operacion::Nacional, 500, 0));
        let r = a.modelo_390(2026);
        let c = &r.casillas;
        let e = Eur::from;
        assert_eq!((c.v(5), c.v(700), c.v(701), c.v(33), c.v(99)), (e(1000), e(500), e(0), e(1500), e(1500)));
        assert!(r.sin_repartir.is_empty());
        let mut b = Autonomo::new();
        b.agrega_gasto(gasto("2023-02-01", Origen::Espana, 100, 21));
        b.agrega_gasto(gasto("2023-02-02", Origen::Espana, 200, 5));
        let r = b.modelo_390(2023);
        let c = &r.casillas;
        assert_eq!((c.v(605), c.v(606), c.v(48), c.v(49)), (e(100), e(21), e(300), e(31)), "el 5 % no va al 21 %");
        assert_eq!(r.sin_repartir, [48]);
        let _ = 5.pct();
    }
}
