#!/usr/bin/env bash
# Gera o app de Windows a partir do Linux: dist/TubeRust-Setup.exe e a versão portátil.
# Requer: rustup target add x86_64-pc-windows-gnu; apt install gcc-mingw-w64-x86-64 nsis zip
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked --target "$target" --target-dir target/win
bin=dist/TubeRust
rm -rf dist && mkdir -p "$bin"
cp "target/win/$target/release/tuberust.exe" "$bin/"
loader=$(find "target/win/$target/release/build" -path '*x64/WebView2Loader.dll' | head -1)
cp "$loader" "$bin/WebView2Loader.dll"
makensis -V2 -DVERSION="$version" -DBIN="$PWD/$bin" -DOUT="$PWD/dist/TubeRust-Setup.exe" installer/tuberust.nsi
(cd dist && zip -qr TubeRust-portatil.zip TubeRust)
ls -l dist
