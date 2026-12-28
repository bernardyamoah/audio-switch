#!/bin/sh
# Draws public/og.png and public/apple-touch-icon.png.
# CHROME=/path/to/chrome ./render.sh
set -e
cd "$(dirname "$0")"
# a profile of its own, so a Chrome that is already open is left alone
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
shot() {
  "${CHROME:?set CHROME to Chrome or a chrome-headless-shell}" --headless --user-data-dir="$profile" --hide-scrollbars --default-background-color=121212ff \
    --virtual-time-budget=2000 --window-size="$1" --screenshot="$PWD/../public/$2" "file://$PWD/$3"
}
shot 1200,630 og.png og.html
shot 180,180 apple-touch-icon.png icon.html
