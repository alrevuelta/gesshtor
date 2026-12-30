import { defineConfig } from "vite";
// Con estas cabeceras el navegador deja usar varios hilos. En GitHub Pages las pone public/sw.js.
const headers = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
export default defineConfig({
  base: "./",
  server: { headers, host: "127.0.0.1", port: 8091 },
  preview: { headers, host: "127.0.0.1", port: 8091 },
  build: { target: "esnext", chunkSizeWarningLimit: 20000 },
  worker: { format: "es" },
});
