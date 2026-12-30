#!/usr/bin/env bash
# Gera o app de Windows a partir do Linux: dist/YouTube-Setup.exe e a versão portátil.
# Requer: rustup target add x86_64-pc-windows-gnu; apt install gcc-mingw-w64-x86-64 nsis zip
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Sem caminhos desta máquina dentro do executável.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=src"
cargo build --release --locked --target "$target" --target-dir target/win
bin=dist/YouTube
rm -rf dist && mkdir -p "$bin"
cp "target/win/$target/release/youtube.exe" "$bin/"
loader=$(find "target/win/$target/release/build" -path '*x64/WebView2Loader.dll' | head -1)
cp "$loader" "$bin/WebView2Loader.dll"
makensis -V2 -DVERSION="$version" -DBIN="$PWD/$bin" -DOUT="$PWD/dist/YouTube-Setup.exe" installer/youtube.nsi
(cd dist && zip -qr YouTube-portatil.zip YouTube)
(cd dist && sha256sum YouTube-Setup.exe YouTube-portatil.zip > SHA256SUMS.txt)
ls -l dist
