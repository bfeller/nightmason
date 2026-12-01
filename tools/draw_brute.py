#!/usr/bin/env python3
"""Hand-drawn 16x16 brute (the swarm-night boss zombie), two walk frames side by side, in the
zombie's own colours plus shading and red eyes. Writes assets/src/brute.png (32x16)."""
import os
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAL = {
    "a": "45283c",  # hair
    "b": "99e550",  # skin
    "s": "5a8a2e",  # skin shade, mouth
    "r": "d34549",  # eyes
    "d": "8f974a",  # shirt
    "D": "636b32",  # shirt shade
    "e": "663931",  # trousers
    "E": "45283c",  # boots
}
FRAMES = [
    [
        "................",
        ".....aaaaaa.....",
        "....aaaaaaaa....",
        "....bbbbbbbb....",
        "....brrbbrrb....",
        "....bbbbbbbs....",
        ".....bsssbbs....",
        "..dddddddddddd..",
        ".dddddddddddddD.",
        "bbddddddddddDDbb",
        "bb.dddddddddD.bb",
        "bb.ddddddddDD.bs",
        "...eeeeeeeeee...",
        "...eeeeEEeeee...",
        "...eeee..eeee...",
        "...EEE....EEE...",
    ],
    [
        "................",
        ".....aaaaaa.....",
        "....aaaaaaaa....",
        "....bbbbbbbb....",
        "....brrbbrrb....",
        "....bbbbbbbs....",
        ".....bsssbbs....",
        "..dddddddddddd..",
        "bbdddddddddddDbb",
        "bbddddddddddDDbb",
        "bs.dddddddddD.bb",
        "...ddddddddDD...",
        "...eeeeeeeeee...",
        "..eeeee..eeeee..",
        "..eeee....eeee..",
        "..EEE......EEE..",
    ],
]
im = Image.new("RGBA", (32, 16))
for n, frame in enumerate(FRAMES):
    assert len(frame) == 16 and all(len(row) == 16 for row in frame), f"frame {n} isn't 16x16"
    for y, row in enumerate(frame):
        for x, ch in enumerate(row):
            if ch != ".":
                im.putpixel((n * 16 + x, y), tuple(int(PAL[ch][i:i + 2], 16) for i in (0, 2, 4)) + (255,))
im.save(os.path.join(ROOT, "assets", "src", "brute.png"))
