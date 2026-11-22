#!/usr/bin/env bash
# Installe Groove pour ton compte utilisateur : binaire, icône et entrée de menu.
# Rien n'est écrit en dehors de ton dossier personnel, aucun droit administrateur n'est demandé.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_SRC="$ROOT/crates/echo-gpui/target/release/groove"

if [ ! -x "$BIN_SRC" ]; then
  echo "Le programme n'est pas encore compilé."
  echo "Lance d'abord :  cd $ROOT && ./packaging/build.sh"
  exit 1
fi

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

install -m 755 "$BIN_SRC" "$BIN_DIR/groove"

# L'icône existe en vectoriel et pour chaque taille que le bureau demande : les
# barres des tâches, les menus et les sélecteurs de fichiers la prennent de là.
for size in 16 24 32 48 64 128 256 512; do
  mkdir -p "$ICON_DIR/${size}x${size}/apps"
  install -m 644 "$ROOT/packaging/icons/groove-$size.png" "$ICON_DIR/${size}x${size}/apps/groove.png"
done
mkdir -p "$ICON_DIR/scalable/apps"
install -m 644 "$ROOT/packaging/icons/groove.svg" "$ICON_DIR/scalable/apps/groove.svg"

sed "s|@BIN@|$BIN_DIR/groove|" "$ROOT/packaging/groove.desktop.in" > "$APP_DIR/groove.desktop"

# Anciennes versions : Écho (Tauri puis GPUI) et MusicApp. On ne retire que leurs fichiers.
# Anciennes versions (Écho Tauri, Écho GPUI, MusicApp) : on ne retire que leurs fichiers.
removed=0
for old in \
  "$BIN_DIR/echo-player" "$BIN_DIR/echo-gpui" \
  "$APP_DIR/echo.desktop" "$APP_DIR/musicapp.desktop" \
  "$BIN_DIR/musicapp"; do
  if [ -e "$old" ]; then
    rm -f "$old"
    removed=1
  fi
done
for old_icon in "$ICON_DIR"/*/apps/echo.png "$ICON_DIR"/*/apps/musicapp.png "$ICON_DIR"/scalable/apps/echo.svg; do
  [ -e "$old_icon" ] && { rm -f "$old_icon"; removed=1; }
done
if [ "$removed" = "1" ]; then
  echo "L'ancienne version (Écho, MusicApp) a été désinstallée."
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo
echo "Groove est installé."
echo "Tu la trouveras dans ton menu d'applications, ou en tapant : groove"
