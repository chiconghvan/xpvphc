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
mkdir -p "$bundle/Contents/MacOS"
cp "$binary" "$bundle/Contents/MacOS/so-xu-phat"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>Sổ xử phạt</string>
    <key>CFBundleDisplayName</key><string>Sổ xử phạt</string>
    <key>CFBundleExecutable</key><string>so-xu-phat</string>
    <key>CFBundleIdentifier</key><string>vn.soxuphat.desktop</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
printf '%s\n' "$bundle"
