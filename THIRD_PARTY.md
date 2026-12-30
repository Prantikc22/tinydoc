# Bundled third-party software

| Part | Source | Licence |
|---|---|---|
| Layout model PP-DocLayout-M | PaddlePaddle | Apache-2.0 |
| OCR models PP-OCRv6 small (detection, recognition) | PaddlePaddle | Apache-2.0 |
| Table model SLANet-plus | PaddlePaddle | Apache-2.0 |
| ONNX Runtime 1.30.1 | Microsoft | MIT, see `licenses/` |
| PDFium (chromium/8244) | The PDFium Authors | BSD-3-Clause and Apache-2.0, see `licenses/` |

The model weights were converted to 16-bit floats and compressed. Rust dependencies are listed in `Cargo.lock`.
