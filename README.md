# gesshtor

`gesshtor` es una herramienta para el terminal que permite a autónomos y/o asalariados llevar la contabilidad de su actividad, con las siguientes *features*:
* Acceder a toda la información de Hacienda y Seguridad Social en un único *dashboard*.
* Llevar la contabilidad de nóminas del año en curso y pasados para anticiparse a la retención en la renta.
* Emitir facturas y contabilizar gastos para autónomos, calcular IVA, ver cuotas. Arrastra una factura o un tique (PDF o foto) al terminal y la app lo lee, en tu ordenador, sin mandarlo a nadie, y lo apunta: como gasto o, si la factura la emitiste tú, como ingreso.

Prueba el lector de facturas en el navegador, sin instalar nada: https://alrevuelta.github.io/gesshtor/ ([`web/`](web/)).

# uso

```sh
curl -fsSL https://raw.githubusercontent.com/alrevuelta/gesshtor/main/install.sh | sh
```

Run:
```sh
./gesshtor --certificado tucertificado.p12
```

# en tu código

Dos partes de gesshtor se pueden usar solas, como crates de Rust, desde este repositorio (no están en crates.io):

```toml
[dependencies]
gesshtor-impuestos = { git = "https://github.com/alrevuelta/gesshtor" }
gesshtor-recibos = { git = "https://github.com/alrevuelta/gesshtor" }
```

* `gesshtor-impuestos` ([`crates/impuestos`](crates/impuestos)): los datos de un autónomo o un asalariado y todo lo de Hacienda: facturas y gastos, los modelos 303, 130, 390 y la Renta (sus cálculos y leer sus PDF), el IRPF y preguntar lo presentado con tu certificado.
* `gesshtor-recibos` ([`crates/recibos`](crates/recibos)): leer una factura o un tique (PDF o foto) y sacar sus datos en tu ordenador, con el OCR y el modelo local. Con `default-features = false`, sin los motores en C++: solo el esquema y las filas, como usa la web.

# con quién habla

Solo con Hacienda (`agenciatributaria.gob.es`) y la Seguridad Social (`seg-social.es`). La primera vez que se abre baja de Hugging Face (`huggingface.co`) el modelo que lee los recibos (397 MB), sin mandar nada tuyo. Los recibos se leen en tu ordenador: nada sale de él.

# disclaimer

Aviso. gesshtor es un proyecto personal, sin relación con la Agencia Tributaria ni con la Seguridad Social. Lo que enseña y calcula es orientativo y puede tener errores. No es asesoramiento fiscal y no sustituye a Hacienda, a la Seguridad Social ni a un asesor. Úsalo bajo tu responsabilidad y comprueba siempre los datos oficiales antes de presentar o pagar nada. Se ofrece tal cual, sin ninguna garantía.