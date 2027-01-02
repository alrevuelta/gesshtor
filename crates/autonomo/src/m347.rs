//! Modelo 347 · declaración anual de operaciones con terceras personas: con quién, en España, pasas de 3.005,06 € en el año,
//! con IVA incluido.
//!
//! Aquí va el **contenido** (con quién y cuánto, por trimestre) para copiarlo a la sede de la AEAT; el crate no presenta nada.
//! Las reglas y sus fuentes están en `docs/347-349.md` (§1); aquí solo se aplican las marcadas allí como VERIFICADO, y lo
//! que no lo está sale aparte, sin decidir:
//!
//! * **Umbral** (RGGI art. 33.1): más de 3.005,06 € en el año, IVA incluido, por persona y **por sentido** (lo que vendes a
//!   alguien, clave B, y lo que le compras, clave A, se miden por separado). El neto del año puede ser negativo: cuenta su
//!   valor absoluto (FAQ de la AEAT).
//! * **Incluye** las operaciones con IVA y las exentas o no sujetas en España (`Operacion::Nacional` y `Exenta`).
//! * **Trimestre**: el de la fecha de devengo de la factura (la de la operación si la hay, si no la de la factura; la que usa
//!   este crate para el 303) y la del gasto; la AEAT lo define como el de la anotación en el libro de IVA.
//! * **Retención** (art. 33.2.i): las facturas con retención no van si tu cliente las declara en su 190; es lo habitual, pero
//!   solo él lo sabe. Aquí salen fuera (como en gesshtor) **y** aparte, en `retenidas`, para que lo compruebes.
//! * **Terceros de la UE y de fuera de España** (`otros_paises`): no van en las listas principales. Las mercancías no se
//!   declaran (art. 33.2.g y h), pero los servicios con terceros países sí, según el texto, y si lo del 349 va también aquí no
//!   está verificado: como el crate no sabe si es un bien o un servicio, lo da aparte.
//! * **Gastos**: cuentan los de proveedores de España con su importe pagado (no los recibos de la Seguridad Social).
//!
//! No se da (no se sabe o no hay dato): si en las compras con inversión del sujeto pasivo el importe incluye la cuota
//! autorrepercutida (el informe no lo tiene verificado: aquí va lo pagado), lo cobrado en metálico por encima de 6.000 €, los arrendamientos de local, los seguros,
//! las marcas de inversión del sujeto pasivo y de criterio de caja, y las facturas simplificadas de quien exige sus datos.
use crate::autonomo::Autonomo;
use crate::categorias::Origen;
use crate::eur::Eur;
use crate::fecha::Fecha;
use crate::hechos::Operacion;
use crate::m349::Sentido;
use std::collections::BTreeMap;

/// Hasta esto (con IVA) en el año con una misma persona no hay que declararla; más (en valor absoluto), sí.
pub const UMBRAL: Eur = Eur::de_centimos(300_506);

/// Lo que se declara de una persona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tercero {
    /// Su NIF (en mayúsculas); vacío si no se ha apuntado: entonces no se puede declarar.
    pub nif: String,
    pub nombre: String,
    /// `Vendes` es la clave B (entregas y prestaciones); `Compras`, la A (adquisiciones).
    pub sentido: Sentido,
    /// Lo operado en el año, con IVA (neto de rectificativas: puede ser negativo).
    pub total: Eur,
    /// Lo de cada trimestre (1T a 4T), con IVA.
    pub trimestres: [Eur; 4],
}

impl Tercero {
    /// La clave de operación del 347: `B` si le vendes, `A` si le compras.
    pub fn clave(&self) -> char {
        match self.sentido {
            Sentido::Vendes => 'B',
            Sentido::Compras => 'A',
        }
    }
}

/// Operaciones que no se han podido asignar a nadie (o que no se saben clasificar): no se agrupan ni se declaran, pero están.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resto {
    pub operaciones: usize,
    pub importe: Eur,
}

/// Lo que hay que declarar en el 347 de un año.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Modelo347 {
    pub anio: i32,
    /// Clientes de España a los que facturas más del umbral (clave B).
    pub clientes: Vec<Tercero>,
    /// Proveedores de España a los que pagas más del umbral (clave A).
    pub proveedores: Vec<Tercero>,
    /// Clientes con facturas con retención que se han dejado fuera de `clientes` (todos, pasen o no del umbral). Solo van al 347 si
    /// su 190 no las incluyó: compruébalo con ellos.
    pub retenidas: Vec<Tercero>,
    /// Clientes y proveedores de la UE o de fuera de España con más del umbral: si es una mercancía no se declara; si es un
    /// servicio, según el texto sí, y si lo del 349 va también aquí no está verificado. No se sabe cuál es cuál.
    pub otros_paises: Vec<Tercero>,
    /// Facturas sin cliente (ni NIF ni nombre): no se sabe si con alguien pasas del umbral.
    pub clientes_sin_identificar: Resto,
    /// Gastos sin proveedor (ni NIF ni nombre): no se sabe si con alguien pasas del umbral.
    pub proveedores_sin_identificar: Resto,
    /// Facturas sin decidir qué operación son (`Operacion::SinClasificar`): no entran en nada.
    pub sin_clasificar: Resto,
}

impl Modelo347 {
    /// ¿Hay algo que declarar en las listas principales? Un «no» solo vale si tampoco hay dudas (`hay_dudas`): lo de otros países
    /// y lo de las retenciones queda fuera de estas listas.
    pub fn toca(&self) -> bool {
        !self.clientes.is_empty() || !self.proveedores.is_empty()
    }
    /// Los que pasan del umbral y no tienen NIF apuntado: no se pueden declarar hasta tenerlo.
    pub fn sin_nif(&self) -> impl Iterator<Item = &Tercero> {
        self.clientes.iter().chain(&self.proveedores).chain(&self.otros_paises).filter(|t| t.nif.is_empty())
    }
    /// ¿Hay algo que no se sabe? Sí si: hay operaciones sin asignar o sin clasificar, hay terceros de otros países que pasan del
    /// umbral (si es un servicio, según el texto sí se declara), o hay clientes con retención que pasan del umbral (solo dejan de
    /// ir si su 190 los incluyó). Con dudas, un `toca() == false` no quiere decir «no toca».
    pub fn hay_dudas(&self) -> bool {
        self.clientes_sin_identificar.operaciones + self.proveedores_sin_identificar.operaciones + self.sin_clasificar.operaciones > 0
            || !self.otros_paises.is_empty()
            || self.retenidas.iter().any(|t| t.total.abs() > UMBRAL)
    }
}

/// Lo operado con cada persona en un sentido, y aparte lo que no dice con quién es.
struct Acumulado {
    sentido: Sentido,
    /// Por NIF (o, si no hay, por nombre), en mayúsculas.
    por_persona: BTreeMap<String, Tercero>,
    sin_identificar: Resto,
}

impl Acumulado {
    fn new(sentido: Sentido) -> Acumulado {
        Acumulado { sentido, por_persona: BTreeMap::new(), sin_identificar: Resto::default() }
    }
    fn suma(&mut self, nif: &str, nombre: &str, fecha: Fecha, importe: Eur) {
        let quien = if nif.is_empty() { nombre } else { nif }.to_uppercase();
        if quien.is_empty() {
            self.sin_identificar.operaciones += 1;
            self.sin_identificar.importe += importe;
            return;
        }
        let sentido = self.sentido;
        let t = self.por_persona.entry(quien).or_insert_with(|| Tercero { nif: nif.to_uppercase(), nombre: nombre.into(), sentido, total: Eur::CERO, trimestres: [Eur::CERO; 4] });
        t.total += importe;
        t.trimestres[fecha.trimestre().numero() as usize - 1] += importe;
        if t.nif.is_empty() {
            t.nif = nif.to_uppercase();
        }
        if t.nombre.is_empty() {
            t.nombre = nombre.into();
        }
    }
    /// Los que pasan del umbral (en valor absoluto), y lo que no se pudo asignar.
    fn los_que_pasan(self) -> (Vec<Tercero>, Resto) {
        (self.por_persona.into_values().filter(|t| t.total.abs() > UMBRAL).collect(), self.sin_identificar)
    }
    /// Todos, pasen o no.
    fn todos(self) -> Vec<Tercero> {
        self.por_persona.into_values().collect()
    }
}

impl Autonomo {
    /// El 347 de un año con tus facturas y gastos.
    pub fn modelo_347(&self, anio: i32) -> Modelo347 {
        let (desde, hasta) = (Fecha::ymd(anio, 1, 1), Fecha::ymd(anio, 12, 31));
        let (mut clientes, mut retenidas) = (Acumulado::new(Sentido::Vendes), Acumulado::new(Sentido::Vendes));
        let (mut otros_clientes, mut otros_proveedores) = (Acumulado::new(Sentido::Vendes), Acumulado::new(Sentido::Compras));
        let mut sin_clasificar = Resto::default();
        for f in self.facturas.iter().filter(|f| (desde..=hasta).contains(&f.devengo())) {
            let t = f.totales();
            let (nif, nombre, fecha) = (f.cliente.nif.as_str(), f.cliente.nombre.as_str(), f.devengo());
            match f.operacion {
                Operacion::Nacional | Operacion::Exenta if t.retencion.es_positivo() => retenidas.suma(nif, nombre, fecha, t.importe_total),
                Operacion::Nacional | Operacion::Exenta => clientes.suma(nif, nombre, fecha, t.importe_total),
                Operacion::Ue | Operacion::Fuera => otros_clientes.suma(nif, nombre, fecha, t.importe_total),
                Operacion::SinClasificar => {
                    sin_clasificar.operaciones += 1;
                    sin_clasificar.importe += t.importe_total;
                }
            }
        }
        let mut proveedores = Acumulado::new(Sentido::Compras);
        for g in self.gastos.iter().filter(|g| !g.recibo && (desde..=hasta).contains(&g.fecha)) {
            let pagado = self.calcula_gasto(g).pagado;
            match g.origen {
                Origen::Espana => proveedores.suma(&g.nif, &g.proveedor, g.fecha, pagado),
                Origen::Ue | Origen::Fuera => otros_proveedores.suma(&g.nif, &g.proveedor, g.fecha, pagado),
                Origen::Sin => {}
            }
        }
        let (clientes, clientes_sin_identificar) = clientes.los_que_pasan();
        let (proveedores, proveedores_sin_identificar) = proveedores.los_que_pasan();
        let otros_paises = otros_clientes.los_que_pasan().0.into_iter().chain(otros_proveedores.los_que_pasan().0).collect();
        Modelo347 { anio, clientes, proveedores, retenidas: retenidas.todos(), otros_paises, clientes_sin_identificar, proveedores_sin_identificar, sin_clasificar }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::Categoria;
    use crate::eur::Porcentaje;
    use crate::hechos::{Factura, Gasto};
    use crate::pruebas::{factura, gasto};

    fn con_cliente(mut f: Factura, nif: &str) -> Factura {
        f.cliente.nif = nif.into();
        f
    }

    /// Más de 3.005,06 € con IVA en el año con la misma persona; sin las facturas con retención, las de la UE ni las de fuera.
    #[test]
    fn quien_pasa_del_umbral() {
        let mut a = Autonomo::new();
        // 2.500 + 21 % = 3.025 > 3.005,06: pasa (y se reparte por trimestres, con IVA).
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Nacional, 1000, 21), "b1"));
        a.agrega_factura(con_cliente(factura("2026-05-10", Operacion::Nacional, 1500, 21), "B1"));
        // 2.483 + 21 % = 3.004,43: no pasa.
        a.agrega_factura(con_cliente(factura("2026-03-10", Operacion::Nacional, 2483, 21), "B2"));
        // Con retención: no cuenta, pero sale aparte.
        let mut r = con_cliente(factura("2026-03-11", Operacion::Nacional, 9000, 21), "B3");
        r.retencion = 15.pct();
        a.agrega_factura(r);
        // De la UE y de fuera: aparte.
        a.agrega_factura(con_cliente(factura("2026-03-12", Operacion::Ue, 9000, 21), "FR1"));
        a.agrega_factura(con_cliente(factura("2026-03-13", Operacion::Fuera, 9000, 21), "US1"));
        // Un proveedor de España (con IVA) y uno de la UE.
        a.agrega_gasto(Gasto { nif: "A9".into(), ..gasto("2026-01-05", Origen::Espana, 2600, 21) });
        a.agrega_gasto(Gasto { nif: "IE9".into(), ..gasto("2026-01-06", Origen::Ue, 9000, 21) });
        // Otro año: no cuenta.
        a.agrega_factura(con_cliente(factura("2025-12-31", Operacion::Nacional, 9000, 21), "B2"));
        let m = a.modelo_347(2026);
        assert_eq!(m.clientes.len(), 1);
        let c = &m.clientes[0];
        assert_eq!((c.nif.as_str(), c.clave(), c.total, c.trimestres), ("B1", 'B', Eur::de_f64(3025.0), [Eur::de_f64(1210.0), Eur::de_f64(1815.0), Eur::CERO, Eur::CERO]));
        assert_eq!(m.proveedores.len(), 1);
        assert_eq!((m.proveedores[0].nif.as_str(), m.proveedores[0].clave(), m.proveedores[0].total), ("A9", 'A', Eur::de_f64(3146.0)));
        assert_eq!(m.retenidas.iter().map(|t| (t.nif.as_str(), t.total)).collect::<Vec<_>>(), [("B3", Eur::de_f64(10890.0))]);
        assert_eq!(m.otros_paises.iter().map(|t| (t.nif.as_str(), t.clave())).collect::<Vec<_>>(), [("FR1", 'B'), ("US1", 'B'), ("IE9", 'A')]);
        // Lo de otros países y las retenidas que pasan del umbral son dudas.
        assert!(m.toca() && m.sin_nif().next().is_none() && m.hay_dudas());
    }

    /// Un cliente de fuera con más del umbral no se lee como un «no toca» limpio: `toca()` dice que no, pero hay una duda.
    #[test]
    fn un_no_no_es_siempre_un_no() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Fuera, 9000, 0), "US1"));
        let m = a.modelo_347(2026);
        assert!(!m.toca() && m.hay_dudas());
        // Lo mismo con un cliente con retención que pasa del umbral.
        let mut b = Autonomo::new();
        let mut f = con_cliente(factura("2026-02-10", Operacion::Nacional, 9000, 0), "B1");
        f.retencion = 15.pct();
        b.agrega_factura(f);
        let m = b.modelo_347(2026);
        assert!(!m.toca() && m.hay_dudas() && m.retenidas.len() == 1);
        // Sin nada raro, un «no» es un no.
        assert!(!Autonomo::new().modelo_347(2026).hay_dudas());
    }

    /// Lo vendido y lo comprado a la misma persona se miden por separado: 2.000 de cada lado no suman 4.000.
    #[test]
    fn cada_sentido_por_separado() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Nacional, 2000, 0), "B1"));
        a.agrega_gasto(Gasto { nif: "B1".into(), ..gasto("2026-02-11", Origen::Espana, 2000, 0) });
        assert!(!a.modelo_347(2026).toca());
        a.agrega_factura(con_cliente(factura("2026-03-10", Operacion::Nacional, 1100, 0), "B1"));
        let m = a.modelo_347(2026);
        assert_eq!((m.clientes.len(), m.proveedores.len()), (1, 0));
    }

    /// Un neto negativo (más rectificativas que facturas) que pasa del umbral en valor absoluto también se declara.
    #[test]
    fn neto_negativo() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Nacional, 1000, 0), "B1"));
        a.agrega_factura(con_cliente(factura("2026-06-10", Operacion::Nacional, -5000, 0), "B1"));
        let m = a.modelo_347(2026);
        assert_eq!(m.clientes.len(), 1);
        assert_eq!(m.clientes[0].total, Eur::from(-4000));
    }

    /// Las operaciones exentas de IVA en España cuentan, y las sin clasificar no se saben.
    #[test]
    fn exentas_y_sin_clasificar() {
        let mut a = Autonomo::new();
        a.agrega_factura(con_cliente(factura("2026-02-10", Operacion::Exenta, 4000, 0), "B1"));
        a.agrega_factura(con_cliente(factura("2026-02-11", Operacion::SinClasificar, 9000, 0), "B2"));
        let m = a.modelo_347(2026);
        assert_eq!(m.clientes.len(), 1);
        assert_eq!(m.sin_clasificar, Resto { operaciones: 1, importe: Eur::from(9000) });
        assert!(m.hay_dudas());
    }

    /// «Más de 3.005,06 €»: con 3.005,06 € justo no se declara, con un céntimo más sí. Gesshtor suma en `f64` y con
    /// 1.042,13 € + 1.962,93 € obtiene 3.005,0600000000004, así que lo declara; aquí se suma en céntimos y no.
    #[test]
    fn justo_en_el_umbral() {
        let con = |partes: &[i64]| {
            let mut a = Autonomo::new();
            for (i, c) in partes.iter().enumerate() {
                let mut f = con_cliente(factura("2026-03-01", Operacion::Nacional, 0, 0), "B1");
                f.id = format!("f{i}");
                f.lineas[0].base = Eur::de_centimos(*c);
                a.agrega_factura(f);
            }
            a.modelo_347(2026).clientes.len()
        };
        assert_eq!(con(&[300_506]), 0);
        assert_eq!(con(&[104_213, 196_293]), 0);
        assert_eq!(con(&[300_507]), 1);
        assert_eq!(con(&[104_213, 196_294]), 1);
        assert_eq!(con(&[-300_507]), 1);
    }

    /// Con nombre pero sin NIF se agrupa por el nombre y sale en `sin_nif`; sin nombre ni NIF no se agrupa, pero se cuenta aparte.
    #[test]
    fn sin_nif_y_sin_identificar() {
        let mut a = Autonomo::new();
        let mut f = factura("2026-02-10", Operacion::Nacional, 4000, 21);
        f.cliente.nombre = "Cliente Sin NIF".into();
        a.agrega_factura(f);
        a.agrega_factura(factura("2026-02-11", Operacion::Nacional, 4000, 21));
        let m = a.modelo_347(2026);
        assert_eq!(m.clientes.len(), 1);
        assert_eq!(m.sin_nif().map(|t| t.nombre.as_str()).collect::<Vec<_>>(), ["Cliente Sin NIF"]);
        assert_eq!(m.clientes_sin_identificar, Resto { operaciones: 1, importe: Eur::de_f64(4840.0) });
        assert!(m.hay_dudas());
        assert!(!a.modelo_347(2025).toca());
    }

    /// Lo que no es de un proveedor de España no cuenta: ni la cuota de autónomos, ni los recibos de la Seguridad Social ni
    /// lo de la UE, aunque pasen del umbral.
    #[test]
    fn la_cuota_de_autonomos_no_es_un_proveedor() {
        let mut a = Autonomo::new();
        for mes in 1..=12 {
            a.agrega_gasto(Gasto { nif: "TGSS".into(), proveedor: "Seguridad Social".into(), ..Gasto::nuevo(&format!("ss-{mes}"), Fecha::ymd(2026, mes, 28), Categoria::CuotaAutonomo, Eur::from(300)) });
        }
        // Un recibo de la TGSS apuntado como gasto de España: gesshtor no cuenta los recibos.
        a.agrega_gasto(Gasto { nif: "TGSS".into(), origen: Origen::Espana, recibo: true, ..Gasto::nuevo("recibo", Fecha::ymd(2026, 1, 31), Categoria::Otros, Eur::from(9000)) });
        let m = a.modelo_347(2026);
        assert!(m.proveedores.is_empty() && m.otros_paises.is_empty() && !m.toca());
    }
}
