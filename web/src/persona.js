// ¿La factura la emites tú o la recibes? Con tu NIF o tu nombre, si salen en ella.
const letras = (s) => (s ?? "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toUpperCase();
const nif = (s) => letras(s).replace(/[^A-Z0-9]/g, "").replace(/^ES(?=.{9}$)/, "");
// El modelo a veces antepone un país que no es a un DNI o NIE («PT48213765S»): si lo demás es tu NIF, eres tú.
const esMio = (suyo, mio) => suyo === mio || (/^([XYZ]\d{7}|\d{8})[A-Z]$/.test(mio) && suyo.length === 11 && /^[A-Z]{2}/.test(suyo) && suyo.endsWith(mio));
const palabras = (s) => letras(s).replace(/\./g, "").split(/[^A-Z0-9]+/).filter(Boolean);

/** Todas las palabras de tu nombre (dos o más) salen en el otro, en cualquier orden. */
const mismoNombre = (tuyo, otro) => {
  const [t, o] = [palabras(tuyo), new Set(palabras(otro))];
  return t.length > 1 && t.every((p) => o.has(p));
};

/** `{sentido: "emitida" | "recibida" | null, porque}` */
export function sentido(c, yo) {
  const [n, m] = [nif(yo.nif), (yo.nombre ?? "").trim()];
  if (!n && !m) return { sentido: null, porque: "Pon tu NIF o tu nombre para saberlo." };
  if (n && esMio(nif(c.proveedor_nif), n)) return { sentido: "emitida", porque: "En esta factura, tu NIF aparece como emisor." };
  if (n && esMio(nif(c.cliente_nif), n)) return { sentido: "recibida", porque: "En esta factura, tu NIF aparece como cliente." };
  // El nombre solo cuenta si el NIF de esa parte no dice otra cosa.
  const vale = (suyo) => !n || !nif(suyo);
  if (vale(c.proveedor_nif) && mismoNombre(m, c.proveedor)) return { sentido: "emitida", porque: "En esta factura, tu nombre aparece como emisor." };
  if (vale(c.cliente_nif) && mismoNombre(m, c.cliente_nombre)) return { sentido: "recibida", porque: "En esta factura, tu nombre aparece como cliente." };
  if (c.cliente_nif || c.cliente_nombre) return { sentido: "recibida", porque: "Supuesto: no la emites tú, pero va a nombre de otra persona. Revísalo." };
  return { sentido: "recibida", porque: "Supuesto: no la emites tú y no lleva datos del cliente." };
}

/** Un tique, o una factura sin el NIF del cliente: es un gasto, pero su IVA no se deduce. El modelo a veces pone ahí un correo. */
export const sinNif = (c, sentido) =>
  ["factura", "tique"].includes(c.tipo) && sentido !== "emitida" && !/^(?=.*\d)[A-Z0-9]{8,}$/.test(nif(c.cliente_nif?.includes("@") ? "" : c.cliente_nif));
