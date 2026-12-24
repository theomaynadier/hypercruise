#!/usr/bin/python3
"""Police d'icônes de l'app Rust : les tracés Phosphor (MIT) de app/assets/icons-ui.js, mêmes noms.

Usage : /usr/bin/python3 tools/icons/build-rust-font.py
Écrit rust/crates/hc-ui/assets/HcIcons.ttf et rust/crates/hc-ui/src/glyphs.rs.
"""
import json
import pathlib
import re

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

ROOT = pathlib.Path(__file__).resolve().parents[2]
js = (ROOT / "app/assets/icons-ui.js").read_text()
icons = json.loads(re.search(r"const T = (\{.*?\});\n", js, re.S).group(1))
# Icônes du guidage et de la gamification absentes de l'app d'origine : ajoutées ici si besoin.
UPM = 1024
K = UPM / 256

names = sorted(icons)
glyphs = {".notdef": TTGlyphPen(None).glyph()}
for n in names:
    pen = TTGlyphPen(None)
    # SVG : y vers le bas ; police : y vers le haut. Le cadre 256 devient le cadratin.
    flip = TransformPen(Cu2QuPen(pen, 1.0), (K, 0, 0, -K, 0, UPM))
    for d in re.findall(r'<path d="([^"]*)"', icons[n]):
        parse_path(d, flip)
    glyphs[n] = pen.glyph()
order = [".notdef"] + names
fb = FontBuilder(UPM, isTTF=True)
fb.setupGlyphOrder(order)
fb.setupCharacterMap({0xE000 + i: n for i, n in enumerate(names)})
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({n: (UPM, 0) for n in order})
fb.setupHorizontalHeader(ascent=UPM, descent=0)
fb.setupNameTable({"familyName": "HcIcons", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=UPM, sTypoDescender=0, usWinAscent=UPM, usWinDescent=0)
fb.setupPost()
out = ROOT / "rust/crates/hc-ui/assets/HcIcons.ttf"
fb.save(out)
rs = "//! Généré par tools/icons/build-rust-font.py (Phosphor Icons, MIT) — ne pas modifier à la main.\n#![allow(dead_code)]\n\n"
rs += "".join(f"pub const {n.upper()}: char = '\\u{{{0xE000 + i:x}}}';\n" for i, n in enumerate(names))
(ROOT / "rust/crates/hc-ui/src/glyphs.rs").write_text(rs)
print(len(names), "icônes,", out.stat().st_size, "octets")
