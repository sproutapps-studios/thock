#!/usr/bin/env bash
# Use one of the logos in branding/ as app icon, tray icon and website logo.
# Usage: scripts/use-logo.sh branding/logo-a-glass-keycap.svg
# Needs: rsvg-convert (librsvg) and Node.js. Run from the repository root.
set -euo pipefail

svg="${1:?usage: scripts/use-logo.sh branding/<logo>.svg}"
tmp="$(mktemp -d)"
rsvg-convert -w 1024 -h 1024 "$svg" -o "$tmp/icon.png"
npx --yes @tauri-apps/cli@2 icon "$tmp/icon.png" -o src-tauri/icons
# keep only what the desktop app needs
rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/Square*.png src-tauri/icons/StoreLogo.png
rsvg-convert -w 64 -h 64 "$svg" -o src-tauri/icons/tray.png
cp "$svg" docs/logo.svg
rm -rf "$tmp"
echo "Logo updated from $svg"
