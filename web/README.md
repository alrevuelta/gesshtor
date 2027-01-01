# Probar el lector de gesshtor en el navegador

Sueltas una factura o un tique (PDF o foto) y salen sus datos. Es para probar el lector sin instalar nada: no apunta ni
guarda nada. El documento se lee en el propio navegador y no se envía; la primera vez baja el modelo de Hugging Face
(397 MB) y se queda en la caché del navegador.

    ./servir.sh     # la prepara y la abre en http://127.0.0.1:8091 (hacen falta Node y Rust)
    npm test        # después de haberla preparado

- `nucleo/`: el Rust de gesshtor (`crates/recibos` sin los motores: `esquema.rs` y `lineas.rs`), compilado para el navegador.
- `src/lector.js`: el texto (del PDF o, si es una foto, del OCR) y el modelo. Con `?cpu`, sin la gráfica.
- `src/main.js`, `index.html`: la página. `src/persona.js`: si es emitida o recibida, por tu NIF o tu nombre.
- `public/sw.js`: las cabeceras que GitHub Pages no deja poner.

El modelo es el mismo fichero que usa gesshtor. El OCR es la misma red (PP-OCRv6 small) en otro formato (ONNX en vez de
MNN): en una foto difícil puede leer algo distinto. Al cambiar de modelo, se cambia en `crates/recibos/src/descarga.rs` y en
`src/lector.js` (`npm test` mira que coincidan).

Se publica sola en GitHub Pages al subir cambios a main (`.github/workflows/web.yml`).
