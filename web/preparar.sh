#!/bin/sh
# Deja en public/ lo que no va en el repositorio: el núcleo en WASM, los motores y los modelos de OCR (31 MB).
set -e
cd "$(dirname "$0")"
mkdir -p public/ocr public/ort
(cd nucleo && cargo build --release --locked)
cp nucleo/target/wasm32-unknown-unknown/release/nucleo.wasm public/
cp node_modules/@wllama/wllama/esm/wasm/wllama.wasm public/
cp node_modules/onnxruntime-web/dist/ort-wasm-simd-threaded.jsep.wasm node_modules/onnxruntime-web/dist/ort-wasm-simd-threaded.jsep.mjs public/ort/
ocr() {
  f=PP-OCRv6_small_$1_onnx_infer.tar
  [ -f public/ocr/$f ] || curl -fL --retry 3 -o public/ocr/$f https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/$f
  echo "$2  public/ocr/$f" | shasum -a 256 -c -
}
ocr det d218f6fbf0f1c23d2161bd6ac7f5eaa6104fa89955c09290497e31008e2618e4
ocr rec d267ab077a44a0eedb1ea8f8c542d263f211de8e9d7a029bf9fcfff7e5a88fb1
