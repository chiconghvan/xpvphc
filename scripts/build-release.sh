#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

case "$(uname -s)" in
    Darwin)
        cargo build --locked --release
        scripts/package-macos.sh release
        ;;
    MINGW*|MSYS*|CYGWIN*)
        target=x86_64-pc-windows-msvc
        cargo build --locked --release --target "$target" --bin so-xu-phat
        mkdir -p dist/windows
        cp "${CARGO_TARGET_DIR:-target}/$target/release/so-xu-phat.exe" dist/windows/so-xu-phat.exe
        python scripts/stage-document-readers.py dist/windows/ocr
        tar.exe -a -cf dist/so-xu-phat-windows-x64.zip -C dist/windows so-xu-phat.exe ocr
        printf '%s\n' 'dist/so-xu-phat-windows-x64.zip'
        ;;
    *)
        cargo build --locked --release
        printf '%s\n' 'Bản release đã build tại target/release/so-xu-phat.'
        ;;
esac
