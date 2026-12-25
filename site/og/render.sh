#!/bin/sh
# Draws public/og.png and public/apple-touch-icon.png.
# CHROME=/path/to/chrome-headless-shell ./render.sh
set -e
cd "$(dirname "$0")"
shot() {
  # light.js needs a real graphics chip; on Linux or Windows change metal to vulkan or d3d11
  "${CHROME:?set CHROME to a chrome-headless-shell}" --hide-scrollbars --use-angle=metal --ignore-gpu-blocklist --default-background-color=121212ff \
    --virtual-time-budget=2000 --window-size="$1" --screenshot="$PWD/../public/$2" "file://$PWD/$3"
}
shot 1200,630 og.png og.html
shot 180,180 apple-touch-icon.png ../public/favicon.svg
