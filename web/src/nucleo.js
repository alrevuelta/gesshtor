// El Rust de gesshtor (`nucleo/`) en el navegador: palabras de un PDF, filas y esquema.
export async function cargarNucleo(bytes) {
  const modulo = await WebAssembly.compile(bytes);
  let x;
  const nuevo = async () => (x = (await WebAssembly.instantiate(modulo, {})).exports);
  await nuevo();

  const llamar = (nombre, entrada) => {
    const p = x.reservar(entrada.length);
    new Uint8Array(x.memory.buffer, p, entrada.length).set(entrada);
    const r = BigInt.asUintN(64, x[nombre](p, entrada.length));
    const [q, n] = [Number(r >> 32n), Number(r & 0xffffffffn)];
    const s = new TextDecoder().decode(new Uint8Array(x.memory.buffer, q, n));
    x.soltar(q, n);
    return s;
  };
  const json = (v) => new TextEncoder().encode(JSON.stringify(v));

  return {
    /** Texto por filas; "" si el PDF no lleva texto dentro o el lector no puede con él (entonces, como imagen). */
    pdf(bytes) {
      try {
        return llamar("pdf", bytes);
      } catch {
        x = new WebAssembly.Instance(modulo, {}).exports; // tras un fallo, la memoria no es de fiar
        return "";
      }
    },
    filas: (cajas) => llamar("filas", json(cajas)),
    procesa: (respuesta, texto) => JSON.parse(llamar("procesa", json([respuesta, texto]))),
  };
}
