# tinydoc: PDF to Markdown and LaTeX in one 40 MB file

**Turn any PDF into clean Markdown for LLMs and RAG. Real LaTeX formulas, tables and OCR. No GPU, no Python, no cloud.**

![Size](https://img.shields.io/badge/size-40_MB-brightgreen) ![Runs on](https://img.shields.io/badge/runs_on-CPU_only-blue) ![Built with](https://img.shields.io/badge/built_with-Rust-orange) ![Platforms](https://img.shields.io/badge/platforms-macOS_|_Linux_|_Windows-blueviolet) ![License](https://img.shields.io/badge/license-Apache_2.0-lightgrey)

```bash
tinydoc paper.pdf paper.md
```

That's the whole interface. The models, the PDF engine and the OCR are all inside the one file.

## Scores 62.5 on olmOCR-bench. Docling scores 53.4.

| olmOCR-bench | tinydoc | Docling |
|---|---:|---:|
| **Overall score** | **62.5** | 53.4 |
| **Formulas in arXiv papers** | **81.6** | 0 |

<sub>All 1,403 PDFs; half were used for tuning, and the other half scored 61.0. Measured on macOS; Linux x64 scores 62.3. Docling 2.134 score as published by [pdf-cpu-bench](https://github.com/artiz/pdf-cpu-bench).</sub>

## Why tinydoc

- **40 MB, everything included.** One download, nothing else to install.
- **Real LaTeX, no AI guessing.** Formulas in LaTeX-made PDFs are rebuilt from the exact symbols stored in the file.
- **Fast on a laptop.** About 0.3 seconds for a typical page on an Apple M2, using about 300 MB of RAM.
- **Private.** Your documents never leave your computer. It works offline.
- **Ready for AI.** Clean reading order, headings, tables as HTML, and page headers and footers removed.

## Example

From the PDF of [Attention Is All You Need](https://arxiv.org/abs/1706.03762), straight out of tinydoc:

$$\text{Attention}(Q,K,V)=\ \text{softmax}(\frac{QK^{T}}{\sqrt{d_{k}}})V$$

```latex
\text{Attention}(Q,K,V)=\ \text{softmax}(\frac{QK^{T}}{\sqrt{d_{k}}})V
```

## Install

One file, no installer. Pick your system:

**macOS** (Apple Silicon, 13.4 or later)

```bash
curl -L https://github.com/Prantikc22/tinydoc/releases/latest/download/tinydoc-macos-arm64 -o tinydoc && chmod +x tinydoc
```

**Linux** (x64, Ubuntu 22.04 / glibc 2.35 or later)

```bash
curl -L https://github.com/Prantikc22/tinydoc/releases/latest/download/tinydoc-linux-x64 -o tinydoc && chmod +x tinydoc
```

**Linux** (ARM64)

```bash
curl -L https://github.com/Prantikc22/tinydoc/releases/latest/download/tinydoc-linux-arm64 -o tinydoc && chmod +x tinydoc
```

**Windows** (x64, PowerShell)

```powershell
curl.exe -L https://github.com/Prantikc22/tinydoc/releases/latest/download/tinydoc-windows-x64.exe -o tinydoc.exe
```

Then:

```bash
./tinydoc paper.pdf paper.md
```

If Windows says `VCRUNTIME140.dll` or `MSVCP140.dll` is missing, install Microsoft's free [Visual C++ runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

## Use it for

- **RAG and LLM pipelines:** turn PDFs into Markdown before chunking and embedding.
- **arXiv and research papers:** convert PDF to Markdown with LaTeX math intact.
- **PDF table extraction:** tables come out as HTML, with merged cells.
- **OCR for scanned PDFs:** scanned pages are detected and read automatically.
- **AI coding agents:** a single command that Claude Code, Cursor or any script can call.

## How it works

1. PDFium reads the text, fonts and positions.
2. A small layout model finds columns, tables, titles and page furniture.
3. Formulas are rebuilt by rule from symbol positions: scripts, fractions, roots, sums, matrices.
4. Table and OCR models run only on the pages that need them.

## Build from source

Needs Rust. On Linux and Windows, first run `tools/fetch_libs.sh linux-x64`, `linux-arm64` or `win-x64` (in Git Bash on Windows).

```bash
git clone https://github.com/Prantikc22/tinydoc && cd tinydoc && cargo build --release
```

The scoring scripts are in [`tools/`](tools), and the [benchmark workflow](.github/workflows/benchmark.yml) reruns all 1,403 PDFs on GitHub's machines.

## License

Apache-2.0. Bundled models and libraries are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
