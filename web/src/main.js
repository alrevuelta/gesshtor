import { cargar, vista } from "./lector.js";
import { repasar } from "./repaso.js";
import { sentido, sinNif } from "./persona.js";

// La primera visita, sin las cabeceras de sw.js: se instala y se recarga una vez. Si no se puede, sigue con un hilo.
if (!crossOriginIsolated && navigator.serviceWorker && !sessionStorage.getItem("recargada")) {
  sessionStorage.setItem("recargada", "1");
  const puesto = navigator.serviceWorker.register("sw.js").then(() => navigator.serviceWorker.ready).then(() => true, () => false);
  if (await puesto) {
    location.reload();
    await new Promise(() => {});
  }
}

const $ = (id) => document.getElementById(id);
const euros = (n, m = "EUR") => (n == null ? "" : new Intl.NumberFormat("es-ES", { style: "currency", useGrouping: "always", currency: /^[A-Z]{3}$/.test(m) ? m : "EUR" }).format(n));
const fecha = (f) => (f ? f.split("-").reverse().join("/") : "");
const MOTIVO = {
  json: "El modelo no ha sabido leerlo.",
  faltan: "No parece un recibo: falta quién lo emite, la fecha o el total.",
  nif: "Un NIF no es válido.",
  cuentas_iva: "Las cuentas del IVA no salen.",
};
const DATO = { p: "quién la emite", pn: "el NIF de quien la emite", n: "el número", tot: "el total", f: "la fecha", cnif: "el NIF del cliente" };

const PREGUNTA = "Tipo de documento";
$("pregunta").textContent = PREGUNTA;
let ultimo, ocupado = false;

/** Lo que pasa ahora. `parte`: de 0 a 1, lo que va cargado; `leyendo`, sin saber cuánto falta; sin ella, nada. */
function estado(t, { mal = false, parte } = {}) {
  $("estado").textContent = t;
  $("estado").classList.toggle("mal", mal);
  $("barra").classList.toggle("leyendo", parte === "leyendo");
  $("barra").style.visibility = parte == null ? "hidden" : "";
  $("barra").firstElementChild.style.width = typeof parte === "number" ? `${100 * parte}%` : "";
}

const lector = cargar((t, parte) => estado(ocupado ? `${t} Tu archivo se leerá solo al terminar.` : t, { parte }), { cpu: new URLSearchParams(location.search).has("cpu") });
lector.then(
  (l) => !ocupado && estado(l.gpu ? "Listo: ya puedes soltar tu archivo." : "Listo: ya puedes soltar tu archivo. Este navegador no deja usar la gráfica: irá más lento."),
  (e) => estado(`No se ha podido cargar el modelo: ${e.message}`, { mal: true }),
);
window.lector = lector; // para las pruebas

/** Un elemento: `h("p.suave", "texto", otro…)`. Lo vacío no se pone. */
function h(que, ...hijos) {
  const [etiqueta, ...clases] = que.split(".");
  const e = document.createElement(etiqueta);
  e.className = clases.join(" ");
  e.append(...hijos.flat().filter((x) => x != null && x !== false && x !== ""));
  return e;
}

const NOMBRE = { factura: "Factura", tique: "Tique", rectificativa: "Factura rectificativa", dua: "DUA (importación)" };
const CATEGORIA = { ss: "Seguridad Social", formacion: "formación" };
const pct = (n) => `${String(n).replace(".", ",")} %`;
const suma = (v) => (v.length && v.every((x) => x != null) ? Math.round(v.reduce((a, x) => a + x, 0) * 100) / 100 : null);

/** Lo escrito en «Tu NIF o tu nombre»: con cifras, es un NIF. */
const yo = () => (/\d/.test($("yo").value) ? { nif: $("yo").value, nombre: "" } : { nif: "", nombre: $("yo").value });

/** Una lista de `[qué, valor]`; lo que no tiene valor no sale. */
const lista = (filas) => h("dl", filas.filter((f) => f && f[1]).map(([que, v, clase]) => h(`div${clase ?? ""}`, h("dt", que), h("dd", v))));

/** Las cuentas: la base, cada IVA, la retención y el total. Lo que no se ve en el documento se dice, no se calcula. */
function cuentas(c) {
  const e = (n) => (n == null ? "No consta" : euros(n, c.moneda));
  const lineas = c.iva ?? [];
  const con = lineas.filter((l) => l.tipo || l.cuota);
  const base = suma(lineas.map((l) => l.base));
  const pais = c.iva_pais && c.iva_pais !== "ES" ? ` (${c.iva_pais})` : "";
  return [
    base != null && ["Base", e(base)],
    ...con.map((l) => [
      `IVA${l.tipo ? ` ${pct(l.tipo)}` : ""}${pais}${lineas.length > 1 && l.base != null ? ` sobre ${e(l.base)}` : ""}`,
      l.cuota == null && !c.iva_desglosado ? "Incluido en el total" : e(l.cuota),
    ]),
    !con.length && ["IVA", c.inversion_sujeto_pasivo ? "No lleva (inversión del sujeto pasivo)" : "No lleva"],
    ...(c.recargo ?? []).map((l) => [`Recargo de equivalencia${l.tipo != null ? ` ${pct(l.tipo)}` : ""}`, e(l.cuota)]),
    c.retencion && [`Retención de IRPF${c.retencion.tipo != null ? ` ${pct(c.retencion.tipo)}` : ""}`, c.retencion.importe != null ? `−${e(Math.abs(c.retencion.importe))}` : "No consta"],
    ["Total", e(c.total), ".total"],
  ];
}

/** Enciende el tipo de documento que es; con null, ninguno. */
const marcar = (t) => document.querySelectorAll(".tipo").forEach((x) => x.setAttribute("aria-current", x.dataset.t === t));

function pintar() {
  if (!ultimo) return;
  const { campos: c, aceptado, motivo } = ultimo;
  const noVale = motivo === "no_es_factura";
  const s = sentido(c, yo());
  const tique = sinNif(c, s.sentido);
  const t = noVale ? "otra" : tique ? "tique" : (s.sentido ?? "recibida");

  marcar(t);
  const supuesto = !tique && s.porque.startsWith("Supuesto");
  $("pregunta").textContent = noVale || (tique && c.tipo === "tique") ? PREGUNTA
    : tique ? (s.sentido ? "Es una factura, pero no lleva tu NIF." : "Es una factura, pero no lleva el NIF del cliente. Si la has hecho tú, pon el tuyo arriba.")
    : !s.sentido ? "Sin tu NIF, se da por recibida." : supuesto ? "No sales en esta factura: se da por recibida." : PREGUNTA;

  const k = motivo.startsWith("no_en_ocr:") ? motivo.slice(10) : null;
  const repaso = noVale ? "" : repasar(c);
  $("aviso").textContent = noVale ? ""
    : aceptado ? repaso && `Revísalo: ${repaso}` : `Revísalo: ${k ? `no se ve tal cual en el documento ${DATO[k] ?? k}.` : (MOTIVO[motivo] ?? motivo)}`;

  const pais = c.proveedor_pais && c.proveedor_pais !== "ES" ? c.proveedor_pais : "";
  const quien = (nombre, nif, eres) => [nombre || "No consta", nif].filter(Boolean).join(", ") + (eres ? " (tú)" : "");
  const seguro = s.sentido && !s.porque.startsWith("Supuesto");
  $("papel").replaceChildren(...(noVale ? [] : [lista([
    ["Concepto", c.concepto],
    [c.tipo === "tique" ? "Comercio" : "Emisor", quien(c.proveedor, c.proveedor_nif, t === "emitida")],
    (c.cliente_nombre || c.cliente_nif) && ["Cliente", quien(c.cliente_nombre, c.cliente_nif, s.sentido === "recibida" && seguro)],
    ["Documento", NOMBRE[c.tipo] && !["factura", "tique"].includes(c.tipo) && NOMBRE[c.tipo]],
    ["Rectifica a", c.rectifica_a],
    ["Número", c.numero ?? c.numero_dua],
    ["Fecha", fecha(c.fecha) || "No consta"],
    ...cuentas(c),
  ])]), h("details", h("summary", noVale ? "Texto leído" : "Más datos"), !noVale && lista([
    ["Categoría", c.categoria && (CATEGORIA[c.categoria] ?? c.categoria)],
    ["Forma de pago", c.medio_pago],
    ["Pagada el", fecha(c.fecha_pago)],
    ["Fecha de la operación", fecha(c.fecha_operacion)],
    ["País del emisor", pais],
    ["Domicilio del cliente", c.cliente_domicilio],
    ["Criterio de caja", c.criterio_caja && "Sí"],
  ]), h("pre", ultimo.texto)));
}

async function leer(f) {
  if (!f || ocupado) return;
  ocupado = true;
  ultimo = null;
  $("resultado").classList.add("viejo"); // lo anterior se queda, apagado, hasta que esté lo nuevo
  $("pregunta").textContent = PREGUNTA;
  marcar(null);
  const doc = vista(f).catch(() => null);
  try {
    const l = await lector;
    estado("Leyendo…", { parte: "leyendo" });
    const v = await doc;
    ultimo = await l.leer(f);
    $("vista").replaceChildren(...(v ? [v] : []));
    ultimo.campos ??= {};
    estado("");
    pintar();
    $("resultado").hidden = false;
  } catch (e) {
    console.error(e);
    $("resultado").hidden = true;
    estado(e.name === "InvalidStateError" ? "Ese archivo no se puede abrir. Prueba con un PDF o una foto (JPG o PNG)." : `No se ha podido leer: ${e.message}`, { mal: true });
  } finally {
    ocupado = false;
    $("resultado").classList.remove("viejo");
    $("fichero").value = "";
  }
}

$("fichero").onchange = (e) => leer(e.target.files[0]);
// Tu NIF no se guarda. Antes sí: se borra el que quedara.
localStorage.removeItem("yo");
$("yo").oninput = pintar;
$("vista").onclick = () => {
  const v = $("vista").querySelector("canvas");
  if (!v) return;
  const copia = Object.assign(document.createElement("canvas"), { width: v.width, height: v.height });
  copia.getContext("2d").drawImage(v, 0, 0);
  $("ampliada").replaceChildren(copia);
  $("grande").showModal();
};
$("cerrar").onclick = () => $("grande").close();
$("grande").onclick = (e) => e.target === $("grande") && $("grande").close(); // fuera de la imagen
addEventListener("dragover", (e) => (e.preventDefault(), $("soltar").classList.add("encima")));
addEventListener("dragleave", (e) => !e.relatedTarget && $("soltar").classList.remove("encima"));
addEventListener("drop", (e) => (e.preventDefault(), $("soltar").classList.remove("encima"), leer(e.dataTransfer.files[0])));
addEventListener("paste", (e) => e.clipboardData.files[0] && leer(e.clipboardData.files[0]));
