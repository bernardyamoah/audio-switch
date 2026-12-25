#!/bin/zsh
# Builds, checks and installs audio-switch.
set -e
cd "$(dirname "$0")"
mkdir -p "$HOME/Library/Application Support/audio-switch"
swiftc -O -swift-version 6 Sources/*.swift -o "$HOME/Library/Application Support/audio-switch/audio-switch"
"$HOME/Library/Application Support/audio-switch/audio-switch" check
