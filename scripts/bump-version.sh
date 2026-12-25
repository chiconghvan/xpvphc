#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

usage() {
    printf '%s\n' 'Cách dùng: scripts/bump-version.sh v<major>.<minor>.<patch>' >&2
    printf '%s\n' 'Ví dụ:    scripts/bump-version.sh v1.2.3' >&2
}

if [ "$#" -ne 1 ]; then
    usage
    exit 2
fi

requested_version=$1
case "$requested_version" in
    v[0-9]*.[0-9]*.[0-9]*) version=${requested_version#v} ;;
    *) usage; exit 2 ;;
esac
case "$version" in
    *[!0-9.]*|.*|*..*|*.) usage; exit 2 ;;
esac
if [ "$(printf '%s' "$version" | awk -F. 'NF == 3 && $1 ~ /^[0-9]+$/ && $2 ~ /^[0-9]+$/ && $3 ~ /^[0-9]+$/ { print "ok" }')" != ok ]; then
    usage
    exit 2
fi

python3 - "$version" <<'PY'
from pathlib import Path
import re
import sys

version = sys.argv[1]
cargo_toml = Path("Cargo.toml")
cargo_lock = Path("Cargo.lock")

manifest = cargo_toml.read_text()
manifest, manifest_count = re.subn(
    r'(?m)^(version\s*=\s*)"[^"]+"$',
    lambda match: f'{match.group(1)}"{version}"',
    manifest,
    count=1,
)
if manifest_count != 1:
    raise SystemExit("Không tìm thấy version package trong Cargo.toml")

lock = cargo_lock.read_text()
pattern = re.compile(
    r'(?ms)(\[\[package\]\]\nname = "so-xu-phat"\nversion = ")[^"]+("\n)'
)
lock, lock_count = pattern.subn(lambda match: f"{match.group(1)}{version}{match.group(2)}", lock, count=1)
if lock_count != 1:
    raise SystemExit("Không tìm thấy entry so-xu-phat trong Cargo.lock")

cargo_toml.write_text(manifest)
cargo_lock.write_text(lock)
print(f"Đã cập nhật version ứng dụng: v{version}")
print("  Cargo.toml")
print("  Cargo.lock (package so-xu-phat)")
PY
