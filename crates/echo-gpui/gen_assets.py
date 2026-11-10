#!/usr/bin/env python3
"""Fabrique les ressources embarquées de l'interface GPUI à partir de celles d'Écho :
icônes (src/icons.js, Hugeicons, MIT), polices (src/fonts/*.woff2 → TTF via woff2_decompress)
et le fichier Rust qui les embarque (src/embedded.rs)."""
import json, os, re, shutil, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.join(here, "..", "..")
icons_js = open(os.path.join(root, "src", "icons.js"), encoding="utf-8").read()

os.makedirs(os.path.join(here, "assets", "icons"), exist_ok=True)
names = []
for m in re.finditer(r'^\s+([a-z_0-9]+): ("<svg.*"),?\s*$', icons_js, flags=re.M):
    name, literal = m.group(1), m.group(2).rstrip(",")
    svg = json.loads(literal)
    open(os.path.join(here, "assets", "icons", name + ".svg"), "w", encoding="utf-8").write(svg)
    names.append(name)
    # Variantes pleines (la feuille de style met « fill: currentColor » sur ces icônes).
    if name in ("play", "pause", "heart"):
        open(os.path.join(here, "assets", "icons", name + "_fill.svg"), "w", encoding="utf-8").write(svg.replace("<path ", '<path fill="currentColor" '))
        names.append(name + "_fill")

os.makedirs(os.path.join(here, "assets", "fonts"), exist_ok=True)
fonts = []
src_fonts = os.path.join(root, "src", "fonts")
for f in sorted(os.listdir(src_fonts)):
    if not f.endswith(".woff2"):
        continue
    dest = os.path.join(here, "assets", "fonts", f.replace(".woff2", ".woff2"))
    shutil.copy(os.path.join(src_fonts, f), dest)
    subprocess.run(["woff2_decompress", dest], check=True, capture_output=True)
    os.remove(dest)
    fonts.append(f.replace(".woff2", ".ttf"))

lines = ["// Fichier fabriqué par gen_assets.py : ne pas modifier à la main.", "", "pub static FILES: &[(&str, &[u8])] = &["]
for n in names:
    lines.append(f'    ("icons/{n}.svg", include_bytes!("../assets/icons/{n}.svg")),')
for f in fonts:
    lines.append(f'    ("fonts/{f}", include_bytes!("../assets/fonts/{f}")),')
lines.append("];")
lines.append("")
lines.append("pub static FONTS: &[&str] = &[" + ", ".join(f'"fonts/{f}"' for f in fonts) + "];")
open(os.path.join(here, "src", "embedded.rs"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
print(len(names), "icônes,", len(fonts), "polices")
