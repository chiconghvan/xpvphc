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
        printf '%s\n' 'dist/windows/so-xu-phat.exe'
        ;;
    *)
        cargo build --locked --release
        printf '%s\n' 'Bản release đã build tại target/release/so-xu-phat.'
        ;;
esac
