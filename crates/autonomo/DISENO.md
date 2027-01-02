# autonomo-es · nota de diseño

Qué es, qué se decidió, cómo se comprobó y qué falta. Escrita para quien retome el crate sin haber visto la conversación en que nació.

## Qué es

Los impuestos de un **autónomo en España**, por año y sin estimaciones: lo que no se sabe, se dice. Un crate **sin
dependencias y sin entrada/salida** (no lee PDF, ni red, ni ficheros): recibe lo que pasa en la vida de la persona y calcula.
Se puede usar **solo**, como SDK, o desde gesshtor (que seguiría leyendo PDF, hablando con Hacienda y guardando datos, y
usaría este crate para calcular).

## Decisiones acordadas

| Tema | Decisión |
|---|---|
| Nombre y sitio | `autonomo-es`, en `crates/autonomo` del workspace de gesshtor (una línea más en `members` y `default-members`). |
| Alcance v1 | Modelos **130, 303, 390, 347 y 349** (el *contenido*, no el fichero de presentación) + IRPF de la actividad + el bloque de actividad de la Renta. |
| Después de la v1 | **131** (módulos). Rectificativas (con verbos; lo que gesshtor ya hace con ellas se portó tal cual). |
| Fuera por ahora | Empleados y alquiler de local (111, 115, 190): tampoco están en gesshtor. Nada de la Renta que no sea la actividad. |
| 347 y 349 | Se da el **contenido** (qué terceros u operaciones, importes por trimestre, claves) para copiarlo a la sede. Gesshtor no presenta nada. Las reglas salen de las fuentes oficiales citadas en `docs/347-349.md`; lo no verificado sale aparte o como «no se sabe». |
| Integración | **Primero el crate; la integración en gesshtor, cuando se revise.** Hoy `crates/impuestos` y `src/` no se han tocado. |
| API | **Verbos** (`emite_factura`, `paga_gasto`, `paga_cuota_mensual`…), no `.con(…)`. Un solo camino para escribir. Por año: `autonomo.en(2025)`. |
| Dinero | Céntimos enteros (`Eur`); porcentajes en centésimas (`Pct`). Nada de `f64` en los importes. |
| Años | Desde 2020, como gesshtor (`PRIMER_ANIO`). |
| Commits | Ninguno sin que se pida. |

## Cómo está hecho

- **`Autonomo`** guarda a la persona: comunidad, fechas de alta y baja, los 036, las opciones fiscales, todas las facturas y
  gastos de todos los años y lo ya presentado. Todo el cálculo sale de ahí. Guarda **todos los años** juntos porque hay tres
  cosas que cruzan años: las amortizaciones (por días desde la compra), el IVA a compensar (casilla 110, del 4T anterior) y el
  rendimiento del año anterior (130: exención del 70 %, minoración). El «por año» es una **vista de escritura**:
  `autonomo.en(2025)` da un `Ejercicio` que solo deja anotar cosas de ese año.
- **Dos formas de meter datos**, que dan lo mismo: los **verbos** (`Ejercicio`, para quien lo usa como SDK) y
  `agrega_factura` / `agrega_gasto` con los tipos `Factura` y `Gasto` (para un adaptador, como el de gesshtor).
- **Los verbos no fallan a mitad de la cadena**: guardan el error (`Error`) y sale al leer un resultado o al `termina()`. Los
  tipos con estado (`Paso<D, E>`) hacen que lo que falta sea error de compilación: una `a_empresa` sin `retencion`/`sin_retencion`
  no compila; tras `.iva(..)` ya no está `a_cliente_de` (un cliente de la UE no lleva IVA). Hay dos `compile_fail` que lo comprueban.
- **Lo que no se sabe no se reparte a ojo**: `Iva::Otro(pct)` (el 5 % de la luz de 2023) cuenta en la factura pero no va al 303
  (`Aviso::TipoSinCasilla`); `Operacion::SinClasificar` cuenta como ingreso pero no va al 303 ni al 390
  (`Aviso::OperacionSinClasificar`); un 390 con un 303 presentado sin tus gastos dice qué casillas quedan `sin_repartir`; el 347
  da aparte lo que no sabe asignar (`Resto`), lo que no sabe clasificar y lo de otros países; el 349 no elige la clave
  (E o S, A o I) porque no sabe si es un bien o un servicio.
- **Se portó, no se reescribió**: las reglas y las tablas salen de `crates/impuestos` de gesshtor. Las del IRPF
  (`tablas.rs`) y las categorías de gasto (`categorias.rs`) se **copiaron con un script de un solo uso** (ya borrado) del
  código de gesshtor, y ahora se editan a mano; las del 390 (`BASES`, `CUOTAS`, `PAREJAS`…) se copiaron tal cual.
- **Renta, casilla 222**: «provisiones y difícil justificación» es una sola línea (`LineaRenta::Provisiones`), que lleva la
  difícil justificación; la 223 es la suma de todas las líneas, la 222 incluida.

## 347 y 349 (lo nuevo respecto a gesshtor)

Gesshtor solo decía *cuántos* terceros pasan del umbral y *en qué trimestres* hay operaciones con la UE. El crate da el contenido
(`modelo_347(anio)`, `modelo_349(anio, trimestre o mes)`), con las reglas de `docs/347-349.md`:

- **347**: umbral «más de 3.005,06 €» con IVA, **por persona y por sentido** (clave B ventas, clave A compras); el neto negativo
  cuenta por valor absoluto; las operaciones exentas de IVA en España cuentan; importes por trimestre. **Las facturas con
  retención** se dejan fuera (como gesshtor), pero salen aparte en `retenidas`: solo dejan de ir si tu cliente las declaró en
  su 190, y eso solo él lo sabe. **Terceros de la UE o de fuera** van aparte en `otros_paises`: las mercancías no se declaran,
  los servicios según el texto sí, y si lo del 349 va también aquí no está verificado.
- **349**: una línea por empresa y sentido con la base sin IVA, por mes o trimestre; **claves posibles** (no elegidas);
  **periodicidad** (`periodicidad_349`): trimestral solo si ni el trimestre ni cada uno de los cuatro anteriores pasan de 50.000 €
  de lo que vendes; si no, mensual; el tercer mes del trimestre no lo resuelve el texto (`NoSe`). **Supone tres cosas que el
  informe marca NO VERIFICADO** (`m349::SUPUESTOS_PERIODICIDAD`): que «en cada uno de los cuatro trimestres» es «ninguno pasa»
  (no «suman»), que la historia que falta (antes del alta) cuenta como 0 €, y que se vuelve a trimestral en cuanto la ventana lo
  permite. La segunda es la que más pesa a quien lleva menos de cuatro trimestres.
- **Un «no toca» del 347 no siempre es un no**: `toca()` mira solo las listas principales. `hay_dudas()` avisa de operaciones sin
  asignar o sin clasificar, de terceros de otros países por encima del umbral y de clientes con retención por encima del umbral.
- **No se da** (y está dicho en los módulos): metálico > 6.000 €, arrendamientos de local, seguros, marcas de inversión del
  sujeto pasivo y criterio de caja, rectificaciones de periodos anteriores en el 349, triangulares y consigna, y los plazos
  del 349 (el 347 sí tiene `plazo_347`).
- El informe de `docs/347-349.md` lo escribió un agente leyendo BOE, AEAT y DGT: su «VERIFICADO» es «leyó el texto citado», no
  «una persona lo contrastó». Antes de presentar nada, comprobar la fuente de cada regla.

## Cómo se comprobó

1. **Las pruebas de gesshtor, portadas** (130, 303, 390, IRPF, gastos) y pruebas nuevas de los verbos, el 347, el 349, la Renta y
   el IRPF de la actividad: `cargo test -p autonomo-es`.
2. **Un comparador** (`generar/comparador`, temporal: depende del cálculo viejo de gesshtor) que carga `pruebas/*/datos.json`
   (y `lecturas.json`) con `gesshtor-impuestos` y los mismos datos con este crate, y compara casilla a casilla con tolerancia
   cero: 130, 303, 390, lo que cuenta de cada trimestre (lo presentado si se leyó), obligado/exento/se libra, acumulados, cada gasto,
   el IRPF de la actividad con las 19 comunidades, y el IRPF de todas las comunidades en 2019–2028. Cada caso, y una variante
   «mezcla» con clientes identificados, operaciones de la UE y de fuera, retenciones y sin identificar. Además una barrida del
   umbral del 347 con 6.000 parejas de facturas alrededor de 3.005,06 €. **~186.600 comparaciones, 0 diferencias** (y 95
   casos justo en 3.005,06 € donde gesshtor, por sumar en `f64`, declara y el crate no: ver abajo).
3. **Los valores de gesshtor, congelados** en `tests/dorados.rs` (generado por ese comparador): los mismos seis casos
   contados con la API del crate y, al lado, lo que dio gesshtor. El cálculo viejo se borrará al integrar; esto se queda.
   Incluye invariantes de la actividad de la Renta. Las pruebas miden: estropear el orden presentado/calculado, el umbral o la
   regla de recibos en el 347/349 hace fallar alguna.
4. **CI**: `cargo clippy --all-targets -- -D warnings` y `cargo clippy -- -D warnings` desde la raíz, limpios. `cargo test` de la
   raíz: las del crate pasan; fallan 4 pruebas de la TUI de gesshtor (`tui::…`) **que fallan igual en un `HEAD` limpio sin este
   crate**: dependen de la fecha (hoy es 2 de enero de 2027).

Para regenerar `tests/dorados.rs`: ver la cabecera de `generar/comparador/src/main.rs`.

## Diferencias con gesshtor (para decidir)

El crate **mantiene el comportamiento de gesshtor** en lo que tiene oráculo. Donde el resultado puede diferir, no se ha decidido en silencio:

- **Difícil justificación en el 130**: gesshtor no la resta por defecto (`Opciones::gdj_en_130 = false`, solo en la Renta);
  las instrucciones de la casilla 02 dicen que sí en la estimación directa simplificada. Es una opción explícita, con el valor de
  gesshtor. El 10 % de 2026 (DA 67.ª del RDL 43/2026) se aplica como en gesshtor, y en los 130 del 1T al 3T de 2026 sigue el 5 %.
- **347, umbral justo**: con exactamente 3.005,06 € gesshtor a veces lo declara (suma en `f64`: 1.042,13 + 1.962,93 =
  3.005,0600000000004) y el crate no («más de» 3.005,06).
- **347, lo que el informe dice y gesshtor no hace** (no hay datos de prueba que lo ejerciten): las operaciones exentas cuentan; el
  neto negativo cuenta por valor absoluto; el umbral es por sentido (gesshtor también, por ser listas separadas); lo de la UE y
  de fuera sale aparte, no se ignora; las facturas con retención salen aparte, no solo se descartan.
- **349**: gesshtor solo decía los trimestres (igual que el crate) y, en un texto, «mensual si en un trimestre pasas de
  50.000 €». El crate aplica la regla completa (trimestre y los cuatro anteriores; solo ventas).
- **Fechas**: en gesshtor una fecha que no lo es (un gasto sin fecha) no cuenta en nada, sin avisar. Aquí una `Fecha` siempre es
  válida; el adaptador tiene que descartar (y avisar de) lo que no tenga fecha.
- **`primer_anio_con_apuntes`** (del IVA a compensar inicial): gesshtor cuenta también las facturas en borrador; aquí solo lo
  anotado. Sin nada anotado, vale `compensar_inicial`.
- **Aritmética**: exacta, con céntimos. Gesshtor usa `f64` con `r2` y el comparador no ha encontrado ningún caso que difiera salvo
  el del umbral; la amortización (por días) y el 70 % del 130 se calculan con fracciones exactas, no con `f64`.
- **Personas del seguro de salud**: un entero (gesshtor, un número con decimales).
- **Rectificativas**: solo lo que hace gesshtor hoy (la de otra fecha, a «modificación de bases y cuotas», casillas 14–15); no hay
  verbos para crearlas.
- **Retenciones**: se admite cualquier % entre 0 y 100 (no inventamos cuáles valen según la actividad y el año).

## Lo que falta

- 131, rectificativas, prorrata, recargo de equivalencia, Canarias, régimen foral, criterio de caja: «no se sabe».
- La **integración**: un adaptador `Datos` → `Autonomo` en `crates/impuestos` (el del comparador sirve de punto de partida),
  borrar el cálculo viejo (`modelo_130`, `modelo_303`, `modelo_390`, `irpf` de la actividad, `gasto_calc`), migrar `datos.json` a
  la versión 4 (operaciones y orígenes tipados, NIF en clientes y proveedores), reescribir `src/informe/autonomo.rs` (`informativas`,
  `terceros_347`, `trimestres_349` pasan a usar el 347 y el 349 del crate) y ajustar la TUI. Nada de eso está hecho.
