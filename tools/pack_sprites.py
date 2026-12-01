#!/usr/bin/env python3
"""Pack the 8x8 sprites the game uses into assets/sprites.bin + src/sprites.rs.

sprites.bin layout:  [n: u8] [n x RGB565 LE palette]  [count x 64 bytes of palette indices]
Index 0 is transparent, so palette entry i lives at index i+1. Run: python3 tools/pack_sprites.py
"""
import os
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "src")
# (const name, sheet, tile x, tile y[, width, height in tiles]). Multi-tile sprites are stored as
# consecutive 8x8 blocks in row-major order; the constant is the first block.
SPRITES = [
    ("GRASS0", "TinyFarm_Tiles.png", 0, 1),
    ("GRASS1", "TinyFarm_Tiles.png", 0, 0),
    ("GRASS2", "TinyFarm_Tiles.png", 2, 1),
    ("GRASS3", "TinyFarm_Tiles.png", 3, 1),
    ("GRASS4", "TinyFarm_Tiles.png", 4, 1),
    ("ROCK0", "TinyFarm_MapDecorations.png", 5, 0),
    ("ROCK1", "TinyFarm_MapDecorations.png", 6, 0),
    ("WALL", "TinyFarm_Structures.png", 2, 3),
    ("DOOR", "TinyFarm_Structures.png", 3, 3),
    ("WOOD", "TinyFarm_Structures.png", 0, 10),
    ("PINE", "TinyFarm_MapDecorations.png", 6, 2, 2, 2),
    ("OAK", "TinyFarm_MapDecorations.png", 4, 4, 2, 2),
    ("CATAPULT", "catapult.png", 0, 0, 1, 2),  # hand-drawn, tools/draw_catapult.py
    ("CATAPULT_FIRED", "catapult.png", 1, 0, 1, 2),
    ("BALLISTA", "ballista.png", 0, 0, 1, 2),  # hand-drawn, tools/draw_ballista.py
    ("BALLISTA_FIRED", "ballista.png", 1, 0, 1, 2),
    ("BED", "bed.png", 0, 0),
    ("FLOOR", "floor.png", 0, 0),  # hand-drawn, tools/draw_floor.py
    ("TORCH", "torch.png", 0, 0),  # hand-drawn, tools/draw_torch.py
    ("TOOLBENCH", "tools.png", 0, 0),  # hand-drawn, tools/draw_tools.py
    ("PICKAXE", "tools.png", 1, 0),
    ("AXE", "tools.png", 2, 0),
    ("SWORD", "tools.png", 3, 0),
    ("IRON_PICKAXE", "tools.png", 4, 0),
    ("IRON_AXE", "tools.png", 5, 0),
    ("IRON_SWORD", "tools.png", 6, 0),
    ("SILVER_PICKAXE", "tools.png", 7, 0),
    ("SILVER_AXE", "tools.png", 8, 0),
    ("SILVER_SWORD", "tools.png", 9, 0),
    ("ORE0", "ore.png", 0, 0),  # Tiny Ranch rocks with rust specks, tools/draw_ore.py
    ("ORE1", "ore.png", 1, 0),
    ("SILVER_ORE0", "ore.png", 2, 0),
    ("SILVER_ORE1", "ore.png", 3, 0),
    ("IRON_WALL", "metal.png", 0, 0),  # tools/draw_metal.py
    ("IRON_DOOR", "metal.png", 1, 0),
    ("SILVER_WALL", "metal.png", 2, 0),
    ("SILVER_DOOR", "metal.png", 3, 0),
    ("PLAYER", "characters_8x8.png", 0, 0),
    ("ZOMBIE0", "characters_8x8.png", 13, 4),
    ("ZOMBIE1", "characters_8x8.png", 14, 4),
    ("BRUTE0", "brute.png", 0, 0, 2, 2),  # hand-drawn, tools/draw_brute.py
    ("BRUTE1", "brute.png", 2, 0, 2, 2),
    ("IRON_CATAPULT", "metal_towers.png", 0, 0, 1, 2),  # tools/draw_metal_towers.py
    ("IRON_CATAPULT_FIRED", "metal_towers.png", 1, 0, 1, 2),
    ("IRON_BALLISTA", "metal_towers.png", 2, 0, 1, 2),
    ("IRON_BALLISTA_FIRED", "metal_towers.png", 3, 0, 1, 2),
    ("SILVER_CATAPULT", "metal_towers.png", 4, 0, 1, 2),
    ("SILVER_CATAPULT_FIRED", "metal_towers.png", 5, 0, 1, 2),
    ("SILVER_BALLISTA", "metal_towers.png", 6, 0, 1, 2),
    ("SILVER_BALLISTA_FIRED", "metal_towers.png", 7, 0, 1, 2),
    ("GOLD_ORE0", "ore.png", 4, 0),
    ("GOLD_ORE1", "ore.png", 5, 0),
    ("GOLD_WALL", "metal.png", 4, 0),
    ("GOLD_DOOR", "metal.png", 5, 0),
    ("GOLD_CATAPULT", "metal_towers.png", 8, 0, 1, 2),
    ("GOLD_CATAPULT_FIRED", "metal_towers.png", 9, 0, 1, 2),
    ("GOLD_BALLISTA", "metal_towers.png", 10, 0, 1, 2),
    ("GOLD_BALLISTA_FIRED", "metal_towers.png", 11, 0, 1, 2),
    ("GOLD_PICKAXE", "tools.png", 10, 0),
    ("GOLD_AXE", "tools.png", 11, 0),
    ("GOLD_SWORD", "tools.png", 12, 0),
    ("COBALT_ORE0", "ore.png", 6, 0),
    ("COBALT_ORE1", "ore.png", 7, 0),
    ("COBALT_WALL", "metal.png", 6, 0),
    ("COBALT_DOOR", "metal.png", 7, 0),
    ("COBALT_CATAPULT", "metal_towers.png", 12, 0, 1, 2),
    ("COBALT_CATAPULT_FIRED", "metal_towers.png", 13, 0, 1, 2),
    ("COBALT_BALLISTA", "metal_towers.png", 14, 0, 1, 2),
    ("COBALT_BALLISTA_FIRED", "metal_towers.png", 15, 0, 1, 2),
    ("COBALT_PICKAXE", "tools.png", 13, 0),
    ("COBALT_AXE", "tools.png", 14, 0),
    ("COBALT_SWORD", "tools.png", 15, 0),
    ("ADAMANT_ORE0", "ore.png", 8, 0),
    ("ADAMANT_ORE1", "ore.png", 9, 0),
    ("ADAMANT_WALL", "metal.png", 8, 0),
    ("ADAMANT_DOOR", "metal.png", 9, 0),
    ("ADAMANT_CATAPULT", "metal_towers.png", 16, 0, 1, 2),
    ("ADAMANT_CATAPULT_FIRED", "metal_towers.png", 17, 0, 1, 2),
    ("ADAMANT_BALLISTA", "metal_towers.png", 18, 0, 1, 2),
    ("ADAMANT_BALLISTA_FIRED", "metal_towers.png", 19, 0, 1, 2),
    ("ADAMANT_PICKAXE", "tools.png", 16, 0),
    ("ADAMANT_AXE", "tools.png", 17, 0),
    ("ADAMANT_SWORD", "tools.png", 18, 0),
]

def rgb565(r, g, b):
    return ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)

blocks = []  # (name or None, sheet, tx, ty)
for name, sheet, tx, ty, *size in SPRITES:
    w, h = size or (1, 1)
    for j in range(h):
        for i in range(w):
            blocks.append((name if i == j == 0 else None, sheet, tx + i, ty + j))

pal, data, sheets = [], bytearray(), {}
for name, sheet, tx, ty in blocks:
    im = sheets.setdefault(sheet, Image.open(os.path.join(SRC, sheet)).convert("RGBA"))
    for y in range(8):
        for x in range(8):
            r, g, b, a = im.getpixel((tx * 8 + x, ty * 8 + y))
            if a < 128:
                data.append(0)
                continue
            c = rgb565(r, g, b)
            if c not in pal:
                pal.append(c)
            data.append(pal.index(c) + 1)
assert len(pal) <= 255, "palette overflow"

with open(os.path.join(ROOT, "assets", "sprites.bin"), "wb") as f:
    f.write(bytes([len(pal)]))
    for c in pal:
        f.write(c.to_bytes(2, "little"))
    f.write(data)
with open(os.path.join(ROOT, "src", "sprites.rs"), "w") as f:
    f.write("// Generated by tools/pack_sprites.py; do not edit.\n")
    for i, (name, *_ ) in enumerate(blocks):
        if name:
            f.write(f"pub const {name}: usize = {i};\n")
print(f"{len(blocks)} blocks, {len(pal)} colours, {1 + 2 * len(pal) + len(data)} bytes")
