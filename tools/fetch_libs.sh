#!/usr/bin/env bash
# Fetches PDFium and ONNX Runtime for Linux or Windows into packed/. The Mac libraries are already in the repo.
# usage: tools/fetch_libs.sh linux-x64 | linux-arm64 | win-x64
set -euo pipefail
cd "$(dirname "$0")/.."
ORT=1.30.1; PDF=chromium/8244
case "$1" in
  linux-x64)   o=onnxruntime-linux-x64-$ORT.tgz;     os=35a95c9c2b298bbd7dd2d63c73b333adb039b7a0faa04790fa69243dfddefdd3; ps=ad5d71bf468039425f6022ddcb1e4e30059dba4f5b72c65a22cd1f9b4d9aff44;;
  linux-arm64) o=onnxruntime-linux-aarch64-$ORT.tgz; os=e6d203b8aaa99ef1cb405d81c42ef3d061c686d9f166ddd5e8fabeb49aa93646; ps=b9337879acbcac2d0369d7ff4b8d55a8bb6a32bfa1a77736743bcb5c2c64bfda;;
  win-x64)     o=onnxruntime-win-x64-$ORT.zip;       os=9e70d829a7c2014c6f6d2889cd3578733c2e5bbe919e186b5f2038d59176ab13; ps=10b05c6add7e0cdc5d675321b794215356c3ec48bff410c673d62a83538b798b;;
  *) echo "unknown target $1"; exit 1;;
esac
p=pdfium-$1.tgz; t=target/libs; rm -rf "$t"; mkdir -p "$t/p" "$t/o"
curl -sfL "https://github.com/microsoft/onnxruntime/releases/download/v$ORT/$o" -o "$t/$o"
curl -sfL "https://github.com/bblanchon/pdfium-binaries/releases/download/${PDF/\//%2F}/$p" -o "$t/$p"
echo "$os  $t/$o" | sha256sum -c -; echo "$ps  $t/$p" | sha256sum -c -
tar -xzf "$t/$p" -C "$t/p"
case "$o" in *.zip) 7z x -y -o"$t/o" "$t/$o" >/dev/null;; *) tar -xzf "$t/$o" -C "$t/o";; esac
if [ "$1" = win-x64 ]; then
  cp "$t/p/bin/pdfium.dll" "$t/pdfium.dll"; cp "$t"/o/*/lib/onnxruntime.dll "$t/onnxruntime.dll"; f="pdfium.dll onnxruntime.dll"
else
  cp "$t/p/lib/libpdfium.so" "$t/libpdfium.so"; cp -L "$t"/o/*/lib/libonnxruntime.so "$t/libonnxruntime.so"; strip --strip-unneeded "$t"/*.so; f="libpdfium.so libonnxruntime.so"
fi
for x in $f; do zstd -q -f --ultra -22 "$t/$x" -o "packed/$x.zst"; ls -l "packed/$x.zst"; done
