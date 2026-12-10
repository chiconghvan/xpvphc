#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
cargo build --locked --release

case "$(uname -s)" in
    Darwin)
        scripts/package-macos.sh release
        ;;
    MINGW*|MSYS*|CYGWIN*)
        mkdir -p dist/windows
        cp target/release/so-xu-phat.exe dist/windows/so-xu-phat.exe
        printf '%s\n' 'dist/windows/so-xu-phat.exe'
        ;;
    *)
        printf '%s\n' 'Bản release đã build tại target/release/so-xu-phat.'
        ;;
esac
