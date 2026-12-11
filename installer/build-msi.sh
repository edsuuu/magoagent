#!/bin/sh
# O MSI do Windows: compila o app em release e gera target/release/MagoAgent-<versão>.msi com o
# WiX 3 (candle e light). WIX_BIN aponta para a pasta dos binários do WiX (wix314-binaries.zip);
# não é WIX, que o runner do GitHub define para um WiX que ele não tem mais.
# ARCH=arm64 gera o do Windows ARM, target/release/MagoAgent-<versão>-arm64.msi (o padrão é x64).
set -e
cd "$(dirname "$0")/.."
WIX_BIN="${WIX_BIN:-$HOME/tools/wix314/bin}"
ARCH="${ARCH:-x64}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/release
case "$ARCH" in
  x64)
    cargo build --release
    exe="$out/magoagent.exe"
    msi="$out/MagoAgent-$version.msi"
    ;;
  arm64)
    cargo build --release --target aarch64-pc-windows-msvc
    exe=target/aarch64-pc-windows-msvc/release/magoagent.exe
    msi="$out/MagoAgent-$version-arm64.msi"
    ;;
  *)
    echo "ARCH=$ARCH: use x64 ou arm64" >&2
    exit 1
    ;;
esac
obj=target/msi
mkdir -p "$obj" "$out"
printf '%s' "$version" > "$obj/versao"
"$WIX_BIN/candle.exe" -nologo -arch "$ARCH" -ext WixUtilExtension \
  -dVersion="$version" -dExe="$exe" -dIcon=assets/icon.ico -dVersionFile="$obj/versao" -dData=data \
  -out "$obj/magoagent.wixobj" installer/magoagent.wxs
# ICE61 (REINSTALLMODE com "a") e ICE91 (atalho por usuário numa instalação por máquina) são de propósito
"$WIX_BIN/light.exe" -nologo -ext WixUtilExtension -cultures:pt-BR -sice:ICE61 -sice:ICE91 -sice:ICE38 -sice:ICE64 -sice:ICE57 \
  -out "$msi" "$obj/magoagent.wixobj"
echo "$msi"
