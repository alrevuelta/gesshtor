import assert from "node:assert";
import { sentido, sinNif } from "../src/persona.js";
const f = { proveedor: "Clara Díaz Méndez", proveedor_nif: "26271377H", cliente_nombre: "ACME, S.L.", cliente_nif: "B12345678" };
const es = (c, yo, s) => assert.strictEqual(sentido(c, yo).sentido, s);
es(f, { nif: "es-26271377-h" }, "emitida");
es({ ...f, cliente_nif: "26271377H", proveedor_nif: "B12345678" }, { nif: "26271377H" }, "recibida"); // el mismo DNI, de cliente
es(f, { nif: "B-12345678" }, "recibida");
es(f, { nombre: "clara diaz" }, "emitida");
es(f, { nombre: "acme sl" }, "recibida");
assert.match(sentido(f, { nombre: "acme sl" }).porque, /como cliente/); // «S.L.» y «SL»: la reconoce, no lo supone
es(f, { nombre: "Clara" }, "recibida"); // una palabra no basta
es(f, { nif: "11111111H", nombre: "Clara Díaz" }, "recibida"); // mismo nombre, otro NIF: no eres tú
es({ proveedor: "Bar Pepe", cliente_nif: null }, { nif: "26271377H" }, "recibida"); // un tique, sin tus datos
es({ ...f, proveedor_nif: "PT26271377H" }, { nif: "26271377H" }, "emitida"); // país inventado por el modelo
es(f, {}, null);
const factura = { ...f, tipo: "factura" };
assert.ok(!sinNif(factura, "recibida"));
assert.ok(sinNif({ ...factura, cliente_nif: null }, "recibida")); // con tu nombre, pero sin tu NIF
assert.ok(sinNif({ ...factura, cliente_nif: "ANA7@CORREOES" }, null)); // un correo no es un NIF
assert.ok(!sinNif({ ...factura, cliente_nif: null }, "emitida")); // a un particular
assert.ok(sinNif({ tipo: "tique" }, "recibida"));
console.log("bien: emitida o recibida");
