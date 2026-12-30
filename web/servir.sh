#!/bin/sh
# Prepara la web (la primera vez tarda más) y la sirve en http://127.0.0.1:8091. Se para con Ctrl+C.
set -e
cd "$(dirname "$0")"
for x in npm rustup cargo; do
  command -v $x >/dev/null || { echo "Falta $x: instala Node (nodejs.org) y Rust (rustup.rs)." >&2; exit 1; }
done
[ node_modules/.package-lock.json -nt package-lock.json ] || npm ci --ignore-scripts
rustup target add wasm32-unknown-unknown
npm run preparar
npm run build
exec npm run preview -- --open
