#!/usr/bin/env bash
# Instalação local (sem sudo) do Zap Sender.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-${CARGO_TARGET_DIR:-$ROOT/target}/release/zap-sender}"

DEST_BIN="$HOME/.local/bin/zap-sender"
DEST_ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
DEST_ICON="$DEST_ICON_DIR/zap-sender.png"
DEST_DESKTOP="$HOME/.local/share/applications/zap-sender.desktop"

if [[ ! -x "$BIN" ]]; then
  echo "Binário não encontrado: $BIN" >&2
  echo "Rode: cargo build --release" >&2
  exit 1
fi

install -Dm755 "$BIN" "$DEST_BIN"
install -Dm644 "$ROOT/assets/icon-256.png" "$DEST_ICON"
sed "s|@EXEC@|$DEST_BIN|" "$ROOT/packaging/zap-sender.desktop" > "$DEST_DESKTOP"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
fi

echo "Instalado:"
echo "  $DEST_BIN"
echo "  $DEST_ICON"
echo "  $DEST_DESKTOP"
