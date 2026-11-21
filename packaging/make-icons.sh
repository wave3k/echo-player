#!/usr/bin/env bash
# Génère toutes les icônes de Groove depuis le SVG source (packaging/groove-icon.svg).
# Rien n'est fait à la main : l'icône est du vectoriel, on le rend aux tailles utiles.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SVG="$ROOT/packaging/groove-icon.svg"
OUT="$ROOT/packaging/icons"

if ! command -v rsvg-convert >/dev/null 2>&1; then
  echo "rsvg-convert est nécessaire (paquet librsvg2-bin)." >&2
  exit 1
fi

mkdir -p "$OUT"
install -m 644 "$SVG" "$OUT/groove.svg"

# Les tailles que les bureaux demandent réellement (hicolor), plus le tray.
for size in 16 24 32 48 64 128 256 512; do
  rsvg-convert -w "$size" -h "$size" "$SVG" -o "$OUT/groove-$size.png"
done
cp "$OUT/groove-512.png" "$OUT/groove.png"

# L'ancienne arborescence Tauri (encore présente dans le dépôt) suit la même source,
# pour que les deux versions ne divergent jamais.
TAURI="$ROOT/src-tauri/icons"
mkdir -p "$TAURI"
cp "$OUT/groove-512.png" "$TAURI/icon.png"
cp "$OUT/groove-128.png" "$TAURI/128x128.png"
cp "$OUT/groove-256.png" "$TAURI/128x128@2x.png"
cp "$OUT/groove-32.png" "$TAURI/32x32.png"
if command -v magick >/dev/null 2>&1; then
  magick "$OUT/groove-256.png" -define icon:auto-resize=256,128,64,48,32,16 "$TAURI/icon.ico"
fi

echo "Icônes générées dans $OUT"
ls "$OUT"
