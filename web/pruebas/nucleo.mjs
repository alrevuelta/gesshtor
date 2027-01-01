// El núcleo en WASM da lo mismo que gesshtor: `node pruebas/nucleo.mjs`
import { readFileSync } from "node:fs";
import assert from "node:assert";
import { cargarNucleo } from "../src/nucleo.js";
const raiz = new URL("../../", import.meta.url).pathname;
const n = await cargarNucleo(readFileSync(new URL("../public/nucleo.wasm", import.meta.url)));
let casos = 0;
for (const l of readFileSync(raiz + "crates/recibos/pruebas/lector/esquema.jsonl", "utf8").split("\n").filter((l) => l.trim())) {
  const c = JSON.parse(l);
  assert.deepStrictEqual(n.procesa(c.salida, c.texto), c.esperado, c.id);
  casos++;
}
const t = n.pdf(readFileSync(raiz + "crates/recibos/pruebas/ocr/factura.pdf"));
assert.ok(t.includes("A46463303"), t);
assert.strictEqual(n.pdf(readFileSync(raiz + "crates/recibos/pruebas/ocr/escaneado.pdf")), "");
assert.strictEqual(n.pdf(new Uint8Array([1, 2, 3])), "");
console.log(`bien: ${casos} respuestas y los PDF`);
// El modelo, el mismo que baja gesshtor.
const url = /https:\/\/huggingface\.co\/[^"]+\.gguf/;
const [web, app] = ["web/src/lector.js", "crates/recibos/src/descarga.rs"].map((f) => url.exec(readFileSync(raiz + f, "utf8"))?.[0]);
assert.ok(web);
assert.strictEqual(web, app);
console.log("bien: el mismo modelo");
