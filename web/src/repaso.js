// Lo que el filtro del modelo no mira: devuelve por qué hay que revisarlo, o "".
const r2 = (x) => Math.round(x * 100) / 100;

export function repasar(c) {
  const lineas = c.iva ?? [];
  if (c.total != null && c.iva_desglosado && lineas.length && lineas.every((l) => l.base != null && l.cuota != null)) {
    const suma = lineas.reduce((a, l) => a + l.base + l.cuota, 0) + (c.recargo ?? []).reduce((a, l) => a + (l.cuota ?? 0), 0);
    const ret = Math.abs(c.retencion?.importe ?? 0);
    if (Math.abs(suma - ret - c.total) > 0.05 && Math.abs(suma - c.total) > 0.05)
      return `base e IVA suman ${r2(suma - ret).toLocaleString("es-ES", { minimumFractionDigits: 2 })} y no dan el total (puede faltar un tipo de IVA o llevar algo sin IVA).`;
  }
  // La retención del 7 o el 15 % es de profesionales, personas físicas: una sociedad (A, B) no la lleva al emitir.
  if ([7, 15].includes(c.retencion?.tipo) && /^[AB]\d/.test(c.proveedor_nif ?? "") && /^[XYZ\d]\d{7}[A-Z]$/.test(c.cliente_nif ?? ""))
    return "emisor y cliente parecen cambiados (la retención la lleva quien emite como autónomo, no una sociedad).";
  return "";
}
