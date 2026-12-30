#!/usr/bin/env bash
set -euo pipefail

# PlayFrame Linux installer (per-user, no sudo required)
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/playframe"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"

mkdir -p "$BIN_DIR" "$DATA_DIR" "$APP_DIR" \
  "$ICON_DIR/scalable/apps" \
  "$ICON_DIR/256x256/apps" \
  "$ICON_DIR/512x512/apps"

if [ -f "$REPO_DIR/playframe" ]; then
  BIN_SRC="$REPO_DIR/playframe"
else
  if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found. Install Rust first: https://rustup.rs/"
    exit 1
  fi
  echo "Building PlayFrame release binary..."
  (cd "$REPO_DIR" && cargo build --release)
  BIN_SRC="$REPO_DIR/target/release/playframe"
fi

install -m 755 "$BIN_SRC" "$BIN_DIR/playframe"
rm -rf "$DATA_DIR/static" "$DATA_DIR/assets"
cp -r "$REPO_DIR/static" "$DATA_DIR/static"
cp -r "$REPO_DIR/assets" "$DATA_DIR/assets"

# Desktop app launcher helper (starts server if needed and opens browser)
cat > "$BIN_DIR/playframe-app" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
PORT="${PLAYFRAME_PORT:-8788}"
URL="http://127.0.0.1:${PORT}"

if ! (echo >/dev/tcp/127.0.0.1/"$PORT") >/dev/null 2>&1; then
  nohup "${XDG_BIN_HOME:-$HOME/.local/bin}/playframe" >/tmp/playframe.log 2>&1 &
  for _ in $(seq 1 40); do
    if (echo >/dev/tcp/127.0.0.1/"$PORT") >/dev/null 2>&1; then
      break
    fi
    sleep 0.1
  done
fi

# Launch in a standalone app window (no tabs or address bar) when a Chromium-based browser is present
APP_PROFILE="${XDG_DATA_HOME:-$HOME/.local/share}/playframe/window"
for b in google-chrome chromium chromium-browser brave-browser microsoft-edge; do
  if command -v "$b" >/dev/null 2>&1; then
    nohup "$b" --app="$URL" --class=playframe --window-size=1280,820 --user-data-dir="$APP_PROFILE" >/dev/null 2>&1 &
    exit 0
  fi
done

if command -v xdg-open >/dev/null 2>&1; then
  xdg-open "$URL" >/dev/null 2>&1 &
fi
EOF
chmod 755 "$BIN_DIR/playframe-app"

# Icons
cp "$REPO_DIR/assets/icon.svg" "$ICON_DIR/scalable/apps/playframe.svg"
[ -f "$REPO_DIR/assets/icon-256.png" ] && cp "$REPO_DIR/assets/icon-256.png" "$ICON_DIR/256x256/apps/playframe.png"
[ -f "$REPO_DIR/assets/icon-512.png" ] && cp "$REPO_DIR/assets/icon-512.png" "$ICON_DIR/512x512/apps/playframe.png"

# Desktop entry
cat > "$APP_DIR/playframe.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=PlayFrame
Comment=Fast local video, music, and photo player
Exec=$BIN_DIR/playframe-app %U
Icon=playframe
Terminal=false
Categories=AudioVideo;Player;Video;Audio;Graphics;Viewer;
MimeType=video/mp4;video/webm;video/x-matroska;video/quicktime;video/x-msvideo;audio/mpeg;audio/flac;audio/wav;audio/ogg;audio/mp4;image/png;image/jpeg;image/webp;image/gif;image/svg+xml;image/avif;
StartupNotify=false
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "Installed PlayFrame to $BIN_DIR/playframe"
echo "Launcher: $BIN_DIR/playframe-app (menu entry: PlayFrame)"
echo "Data:     $DATA_DIR"
if ! command -v ffmpeg >/dev/null 2>&1; then
  echo "Optional: install ffmpeg for video thumbnails, live transcoding, and clip export."
fi
if ! command -v yt-dlp >/dev/null 2>&1; then
  echo "Optional: install yt-dlp for online video streaming and downloads."
fi
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Add $BIN_DIR to your PATH (e.g. export PATH=\"\$HOME/.local/bin:\$PATH\")." ;;
esac
