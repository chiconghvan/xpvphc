#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
profile="${1:-release}"
case "$profile" in
    debug|release) ;;
    *) printf '%s\n' 'Cách dùng: scripts/package-macos.sh [debug|release]' >&2; exit 2 ;;
esac
binary="${CARGO_TARGET_DIR:-target}/$profile/so-xu-phat"
test -x "$binary" || { printf 'Cần biên dịch binary %s trước.\n' "$binary" >&2; exit 1; }
bundle="dist/Sổ xử phạt.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/so-xu-phat"
cp assets/legal-case.icns "$bundle/Contents/Resources/legal-case.icns"
python3 scripts/stage-document-readers.py "$bundle/Contents/Resources/ocr"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>Sổ xử phạt</string>
    <key>CFBundleDisplayName</key><string>Sổ xử phạt</string>
    <key>CFBundleExecutable</key><string>so-xu-phat</string>
    <key>CFBundleIconFile</key><string>legal-case.icns</string>
    <key>CFBundleIdentifier</key><string>vn.soxuphat.desktop</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>__VERSION__</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
sed -i '' "s/__VERSION__/$version/" "$bundle/Contents/Info.plist"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
printf '%s\n' "$bundle"
