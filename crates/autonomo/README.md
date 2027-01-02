# autonomo-es

Los impuestos de un autónomo en España, por año y sin estimaciones: lo que no se sabe, se dice. Modelos 130, 303 y 390, el IRPF
de la actividad (con el bloque de actividad de la Renta) y el contenido del 347 y el 349 para copiarlo a la sede. Sin
dependencias y sin entrada/salida.

```rust
use autonomo_es::prelude::*;

let mut ana = Autonomo::new();
ana.vive_en("madrid");
let ejercicio = ana
    .en(2025)
    .emite_factura(15.de(Mes::Marzo), 10_000.eur()).a_empresa("Acme SL").retencion(15.pct())
    .emite_factura(2.de(Mes::Abril), 2_000.eur()).a_cliente_de(Pais::new("US").unwrap(), "Globex Inc")
    .paga_gasto(10.de(Mes::Febrero), Categoria::Software).importe(100.eur())
    .paga_cuota_mensual(300.eur()).meses(Mes::Enero..=Mes::Diciembre);
let modelo_130 = ejercicio.modelo_130(Trimestre::T1).unwrap();
println!("a ingresar en el 1T: {}", modelo_130.v(19)); // 300,00 €
```

Las decisiones, cómo se comprobó y lo que falta están en [`DISENO.md`](DISENO.md). No es asesoramiento fiscal.
