#!/bin/zsh
# Checks and builds "Audio Switch.app".   build.sh [--zip] [folder to put it in]   default: ~/Applications
# --zip also puts Audio-Switch-Mac.zip there, for a release.
set -e
ZIP=
if [[ "$1" == --zip ]]; then ZIP=1; shift; fi
OUT="${1:-$HOME/Applications}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd -P)"
cd "$(dirname "$0")"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

APP="$WORK/Audio Switch.app"
PROGRAM="$APP/Contents/MacOS/Audio Switch"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp design/icon.icns "$APP/Contents/Resources/AppIcon.icns"
# macOS 14 is the first with @Observable, which Sources/Picker.swift uses
for arch in arm64 x86_64; do
  swiftc -O -swift-version 6 -target $arch-apple-macos14.0 Sources/*.swift -o "$WORK/$arch"
done
lipo -create "$WORK/arm64" "$WORK/x86_64" -output "$PROGRAM"
strip -x "$PROGRAM"
cat > "$APP/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.bernardyamoah.audio-switch</string>
<key>CFBundleName</key><string>Audio Switch</string>
<key>CFBundleExecutable</key><string>Audio Switch</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>CFBundleVersion</key><string>1.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP"
"$PROGRAM" check

rm -rf "$OUT/Audio Switch.app"
mv "$APP" "$OUT/"
if [[ -n "$ZIP" ]]; then ditto -c -k --keepParent "$OUT/Audio Switch.app" "$OUT/Audio-Switch-Mac.zip"; fi
echo "Built: $OUT/Audio Switch.app"
