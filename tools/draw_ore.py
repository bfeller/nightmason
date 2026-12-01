#!/usr/bin/env python3
"""Ores: the two Tiny Ranch rocks with specks in each metal's colours (rusty iron, blue-white
silver, gold, cobalt, adamant). Writes assets/src/ore.png (80x8: two rocks per metal)."""
import os
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUST, GLINT, DARK = (0xcd, 0x68, 0x3d), (0xfb, 0xb9, 0x54), (0x9e, 0x45, 0x39)
SPECKS = [  # (x, y, colour) per rock
    [(3, 3, GLINT), (4, 3, RUST), (2, 5, RUST), (5, 5, GLINT), (5, 6, DARK), (3, 6, RUST)],
    [(3, 3, GLINT), (2, 4, RUST), (5, 3, RUST), (4, 5, GLINT), (5, 5, RUST), (3, 6, DARK)],
]
# Silver: the same speck layout in cold white and blue.
SILVER = {RUST: (0x5f, 0x9c, 0xf0), GLINT: (0xff, 0xff, 0xff), DARK: (0x3a, 0x4c, 0xb0)}
GOLD = {RUST: (226, 172, 58), GLINT: (255, 240, 160), DARK: (140, 92, 30)}
COBALT = {RUST: (58, 88, 196), GLINT: (160, 196, 255), DARK: (28, 38, 108)}
ADAMANT = {RUST: (166, 60, 140), GLINT: (255, 190, 240), DARK: (86, 24, 78)}
sheet = Image.open(os.path.join(ROOT, "assets/src/TinyFarm_MapDecorations.png")).convert("RGBA")
RECOLOURS = [lambda c: c] + [lambda c, m=m: m[c] for m in (SILVER, GOLD, COBALT, ADAMANT)]
out = Image.new("RGBA", (16 * len(RECOLOURS), 8))
for n, recolour in enumerate(RECOLOURS):
    for i, specks in enumerate(SPECKS):
        rock = sheet.crop(((5 + i) * 8, 0, (6 + i) * 8, 8))
        for x, y, c in specks:
            rock.putpixel((x, y), recolour(c) + (255,))
        out.alpha_composite(rock, ((n * 2 + i) * 8, 0))
out.save(os.path.join(ROOT, "assets/src/ore.png"))
