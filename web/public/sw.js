// GitHub Pages no deja poner cabeceras, y sin estas dos el navegador no permite usar varios hilos (sin gráfica iría
// mucho más lento). Se las pone este «service worker» a los ficheros de la propia web; a lo demás no lo toca.
addEventListener("install", () => skipWaiting());
addEventListener("activate", (e) => e.waitUntil(clients.claim()));
addEventListener("fetch", (e) => {
  if (new URL(e.request.url).origin !== location.origin) return;
  e.respondWith(
    fetch(e.request).then((r) => {
      if (!r.status || [204, 304].includes(r.status) || r.type === "opaqueredirect") return r;
      const headers = new Headers(r.headers);
      headers.set("Cross-Origin-Opener-Policy", "same-origin");
      headers.set("Cross-Origin-Embedder-Policy", "require-corp");
      return new Response(r.body, { status: r.status, statusText: r.statusText, headers });
    }),
  );
});
