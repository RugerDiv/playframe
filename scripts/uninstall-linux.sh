#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/playframe"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"

rm -f "$BIN_DIR/playframe" "$BIN_DIR/playframe-app"
rm -rf "$DATA_DIR"
rm -f "$APP_DIR/playframe.desktop"
rm -f "$ICON_DIR/scalable/apps/playframe.svg" \
      "$ICON_DIR/256x256/apps/playframe.png" \
      "$ICON_DIR/512x512/apps/playframe.png"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "Removed PlayFrame."
