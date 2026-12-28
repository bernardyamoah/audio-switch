#!/bin/zsh
# Checks and builds "Audio Switch.app".   build.sh [--zip] [folder to put it in]   default: ~/Applications
# --zip also puts Audio-Switch-Mac.dmg and Audio-Switch-Mac.zip there, for a release. It needs uv, for uvx.
# Links from before 1.4 ask for the zip, so a release has both.
set -e
ZIP=
if [[ "$1" == --zip ]]; then ZIP=1; shift; fi
if [[ -n "$ZIP" ]] && ! command -v uvx >/dev/null; then echo "A release needs uvx, from uv: https://docs.astral.sh/uv/"; exit 1; fi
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
  clang -O2 -Wall -Werror -target $arch-apple-macos14.0 -c Sources/route.c -o "$WORK/$arch.o"
  # the sound thread may not allocate or lock, so its file may use nothing else (the thread itself only signals a semaphore)
  if nm -u "$WORK/$arch.o" | grep -vE '^(_calloc|_free|_bzero|___bzero|_memset|_mach_task_self_|_semaphore_(create|destroy|signal|wait)|dyld_stub_binder)?$'; then echo "Sources/route.c uses something new"; exit 1; fi
  swiftc -O -swift-version 6 -target $arch-apple-macos14.0 -import-objc-header Sources/route.h Sources/*.swift "$WORK/$arch.o" -o "$WORK/$arch"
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
<key>CFBundleShortVersionString</key><string>1.5</string>
<key>CFBundleVersion</key><string>1.5</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
<key>NSAudioCaptureUsageDescription</key><string>To play an app on the speaker you chose for it, Audio Switch has to receive that app's sound. It never saves or sends it.</string>
</dict></plist>
P
# the same certificate every time, so macOS keeps the recording permission after an update
SIGN="Audio Switch Signing"
if ! security find-certificate -c "$SIGN" >/dev/null 2>&1; then
  if [[ -n "$ZIP" ]]; then echo "A release needs the certificate \"$SIGN\" in the keychain"; exit 1; fi
  SIGN=-
fi
codesign --force --sign "$SIGN" "$APP"
"$PROGRAM" check

rm -rf "$OUT/Audio Switch.app"
mv "$APP" "$OUT/"
if [[ -n "$ZIP" ]]; then
  ditto -c -k --keepParent "$OUT/Audio Switch.app" "$OUT/Audio-Switch-Mac.zip"
  uvx dmgbuild==2.0.0 -s design/install.py -D app="$OUT/Audio Switch.app" "Audio Switch" "$OUT/Audio-Switch-Mac.dmg"
fi
echo "Built: $OUT/Audio Switch.app"
