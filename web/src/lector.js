// Leer un recibo entero en el navegador: PDF o imagen → texto por filas → modelo → campos. Nada sale del equipo.
import { LoggerWithoutDebug, Wllama } from "@wllama/wllama";
import { cargarNucleo } from "./nucleo.js";

const base = new URL(import.meta.env.BASE_URL, location.href).href;
// El mismo fichero que se baja gesshtor (crates/recibos/src/descarga.rs), en su versión exacta.
const MODELO = "https://huggingface.co/alrevuelta/gesshtor-recibos-v2/resolve/c2d0b5cbfcef902cd88e2d85272c53920a245a4a/qwen3-0.6b-recibos-v2-Q4_K_M.gguf";
const PIEZAS = 4096 - 512; // las que caben en el modelo, menos las de la respuesta
const PAGINAS = 3;

/** Carga lo que hace falta. `avisar(texto, parte)` cuenta por dónde va (`parte`, de 0 a 1 o "leyendo"). `cpu`: sin la gráfica (para comparar). */
export async function cargar(avisar = () => {}, { cpu = false } = {}) {
  const llm = new Wllama({ default: base + "wllama.wasm" }, { logger: LoggerWithoutDebug, suppressNativeLog: true });
  let ocr; // el OCR se carga con la primera imagen: un PDF con texto no lo necesita
  const [nucleo] = await Promise.all([
    fetch(base + "nucleo.wasm").then((r) => r.arrayBuffer()).then(cargarNucleo),
    llm.loadModelFromUrl(MODELO, {
      n_ctx: 4096,
      n_batch: 4096,
      ...(cpu ? { n_gpu_layers: 0 } : {}),
      progressCallback: ({ loaded, total }) =>
        loaded < total
          ? avisar(`Descargando el lector: ${Math.floor(loaded / 1e6)} de ${Math.round(total / 1e6)} MB (${Math.floor((100 * loaded) / total)} %). Solo la primera vez.`, loaded / total)
          : avisar("Abriendo el lector…", "leyendo"),
    }),
  ]);
  const modelo = (nombre) => ({ url: `${base}ocr/PP-OCRv6_small_${nombre}_onnx_infer.tar` });
  const motorOcr = () =>
    (ocr ??= import("@paddleocr/paddleocr-js").then(({ PaddleOCR }) => PaddleOCR.create({
      worker: true,
      textDetectionModelName: "PP-OCRv6_small_det",
      textDetectionModelAsset: modelo("det"),
      textRecognitionModelName: "PP-OCRv6_small_rec",
      textRecognitionModelAsset: modelo("rec"),
      ortOptions: { backend: cpu ? "wasm" : "auto", wasmPaths: base + "ort/" },
    })));

  async function cajas(img, dy) {
    const { lienzo, escala } = aMedida(img);
    // Los ajustes de gesshtor (los de rapidocr, con el que se entrenó el modelo).
    const [r] = await (await motorOcr()).predict(lienzo, {
      textDetLimitSideLen: 736, textDetLimitType: "min", textDetMaxSideLimit: 4000,
      textDetThresh: 0.3, textDetBoxThresh: 0.5, textDetUnclipRatio: 1.6, textRecScoreThresh: 0.5,
    });
    return r.items.map((i) => [i.poly.map((p) => [(p.x ?? p[0]) / escala, (p.y ?? p[1]) / escala + dy]), i.text]);
  }

  async function texto(fichero) {
    const bytes = new Uint8Array(await fichero.arrayBuffer());
    const pdf = esPdf(bytes);
    if (pdf) {
      const t = nucleo.pdf(bytes);
      if (t) return { texto: t, via: "texto del PDF" };
    }
    const imagenes = pdf ? await paginas(bytes) : [await createImageBitmap(fichero)];
    const todas = [];
    let dy = 0;
    for (const img of imagenes) {
      todas.push(...(await cajas(img, dy)));
      dy += img.height + 50;
    }
    return { texto: nucleo.filas(todas), via: "OCR" };
  }

  return {
    gpu: !cpu && llm.isSupportWebGPU(),
    hilos: llm.getNumThreads(),
    /** `{campos, aceptado, motivo, texto, via, ms: {texto, modelo}}` */
    async leer(fichero) {
      const t0 = performance.now();
      const { texto: leido, via } = await texto(fichero);
      if (!leido.trim()) throw new Error("No se ve texto en el documento.");
      const t1 = performance.now();
      let corto = [...leido].slice(0, 6000).join("");
      // El árabe, el hindi o el chino gastan más piezas por letra: si no cabe, se corta.
      for (let n; (n = (await llm.tokenize(corto)).length) > PIEZAS - 40; ) corto = corto.slice(0, Math.floor((corto.length * (PIEZAS - 60)) / n));
      const r = await llm.createCompletion({
        prompt: `<|im_start|>user\nExtrae los datos del gasto en JSON.\n${corto}<|im_end|>\n<|im_start|>assistant\n`,
        max_tokens: 512, temperature: 0, top_k: 1, stop: ["<|im_end|>"],
      });
      const respuesta = r.choices[0].text.trim();
      const ms = { texto: Math.round(t1 - t0), modelo: Math.round(performance.now() - t1) };
      return { ...nucleo.procesa(respuesta, corto), respuesta, texto: corto, via, ms };
    },
  };
}

/** Como en gesshtor: el lado largo, 2000 como mucho; el corto, 736 por lo menos. */
function aMedida(img) {
  let [w, h] = [img.width, img.height];
  const baja = Math.min(1, 2000 / Math.max(w, h));
  [w, h] = [Math.floor(w * baja), Math.floor(h * baja)];
  const sube = Math.max(1, 736 / Math.min(w, h));
  const lienzo = document.createElement("canvas");
  [lienzo.width, lienzo.height] = [Math.floor(w * sube), Math.floor(h * sube)];
  const g = lienzo.getContext("2d");
  g.fillStyle = "#fff"; // lo transparente, blanco
  g.fillRect(0, 0, lienzo.width, lienzo.height);
  g.imageSmoothingQuality = "high";
  g.drawImage(img, 0, 0, lienzo.width, lienzo.height);
  return { lienzo, escala: lienzo.width / img.width };
}

/** El documento, para enseñarlo: la imagen o la primera página del PDF. */
export async function vista(fichero) {
  const bytes = new Uint8Array(await fichero.arrayBuffer());
  if (esPdf(bytes)) return (await paginas(bytes, 1))[0];
  const img = await createImageBitmap(fichero);
  const lienzo = document.createElement("canvas");
  const baja = Math.min(1, 2000 / Math.max(img.width, img.height));
  [lienzo.width, lienzo.height] = [Math.round(img.width * baja), Math.round(img.height * baja)];
  lienzo.getContext("2d").drawImage(img, 0, 0, lienzo.width, lienzo.height);
  return lienzo;
}

const esPdf = (bytes) => new TextDecoder("latin1").decode(bytes.subarray(0, 1024)).includes("%PDF-");

/** Un PDF sin texto (escaneado): sus páginas, dibujadas. */
async function paginas(bytes, cuantas = PAGINAS) {
  const pdfjs = await import("pdfjs-dist");
  pdfjs.GlobalWorkerOptions.workerSrc = new URL("pdfjs-dist/build/pdf.worker.min.mjs", import.meta.url).href;
  const doc = await pdfjs.getDocument({ data: bytes }).promise;
  const salida = [];
  for (let i = 1; i <= Math.min(cuantas, doc.numPages); i++) {
    const pag = await doc.getPage(i);
    const v = pag.getViewport({ scale: 1 });
    const viewport = pag.getViewport({ scale: 2000 / Math.max(v.width, v.height) });
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [Math.round(viewport.width), Math.round(viewport.height)];
    await pag.render({ canvas, viewport }).promise;
    salida.push(canvas);
  }
  await doc.loadingTask.destroy();
  return salida;
}
