#!/usr/bin/env python3
"""Iron and silver catapult and ballista towers: the wooden towers (catapult.png, ballista.png)
with their dark wood frame recoloured to the metal ramps of draw_metal.py (the arm and bow stay
wood, so the mechanism still reads), standing on that metal's wall.
Run after draw_catapult.py, draw_ballista.py and draw_metal.py. Writes assets/src/metal_towers.png
(8x16 frames per metal: catapult loaded, fired, ballista loaded, fired; iron, silver, gold,
cobalt, adamant)."""
import os
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "src")
METALS = [  # wood shade -> metal shade, darkest to lightest (seam, plate, highlight, shine)
    ((70, 78, 98), (110, 125, 145), (170, 185, 200), (225, 235, 245)),  # iron
    ((96, 116, 168), (178, 200, 230), (236, 243, 252), (255, 255, 255)),  # silver
    ((140, 92, 30), (226, 172, 58), (255, 228, 130), (255, 250, 215)),  # gold
    ((28, 38, 108), (58, 88, 196), (120, 160, 250), (196, 214, 255)),  # cobalt
    ((86, 24, 78), (166, 60, 140), (232, 136, 206), (255, 206, 242)),  # adamant
]
WOOD = [(0x6E, 0x27, 0x27), (0x9E, 0x45, 0x39)]  # the two darkest wood shades: frame and base
WOOD_TO = [0, 1]  # index into the metal ramp

metal = Image.open(os.path.join(SRC, "metal.png")).convert("RGBA")
towers = [Image.open(os.path.join(SRC, f)).convert("RGBA") for f in ("catapult.png", "ballista.png")]
out = Image.new("RGBA", (32 * len(METALS), 16))
for m, ramp in enumerate(METALS):
    wall = metal.crop((m * 16, 0, m * 16 + 8, 8))
    for t, src in enumerate(towers):
        for f in range(2):
            frame = Image.new("RGBA", (8, 16))
            frame.alpha_composite(wall, (0, 8))
            for y in range(9):  # the tower's top, down through its base row on the wall
                for x in range(8):
                    p = src.getpixel((f * 8 + x, y))
                    if p[3] < 128:
                        continue
                    rgb = p[:3]
                    if rgb in WOOD:
                        rgb = ramp[WOOD_TO[WOOD.index(rgb)]]
                    frame.putpixel((x, y), rgb + (255,))
            out.alpha_composite(frame, (m * 32 + t * 16 + f * 8, 0))
out.save(os.path.join(SRC, "metal_towers.png"))
