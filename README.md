# Nightmason

A tiny top-down survival-craft game for the M5Stack Cardputer Zero. Punch rocks for stone and trees
for wood, build cobblestone walls, doors and catapult towers, and survive the nights. Every night, more zombies come.

Written in Rust with no dependencies: one ~620 KB static binary that draws straight to `/dev/fb0` and
reads the keyboard from evdev. It uses about 0.5 MB of RAM and 6-10% CPU at a locked 30 fps.
`make knulli` packages a different pair of builds for Batocera and Knulli: they link the system's
libSDL2, and `Nightmason.sh` picks the aarch64 or x86_64 one.

## Controls

| Key | Action |
| --- | --- |
| W A S D, arrow keys, or `;` `,` `.` `/` | Move (tap to turn without stepping) |
| Space, J, or Enter | Punch: rocks, trees, your own buildings, zombies |
| B, K, or E | Build the selected item on the marked tile |
| Tab or Q | Build menu: category tabs over a full-screen grid, one column per item with its higher tiers stacked underneath (Q/E switch tab, A/D pick a column, W/S pick a tier, B or Space confirm, Tab or Esc close) |
| 1-9 | Select a build item directly; press again to cycle through the tiers you've unlocked (wall, iron wall, back to wall) |
| P or Esc | Pause menu: resume, new world (asks to confirm), settings, save and quit |
| Hold Esc | Quit (saves) |

These are the defaults. The game opens on a title screen with the same menu: Continue (or Play
for a new world), New World, Settings, and Save and Quit.

**Settings** has sound and music volume (0-10) and lets you rebind move, punch, build, build menu
and pause: pick one, press Enter, then press the new key (Esc cancels). A key another action was
using swaps over to that action. The arrows, `;` `,` `.` `/`, Enter, Tab and Esc always keep
their jobs (shown grey) so the menus stay reachable, and 1-9 stay on build items. Settings are
saved in `settings.dat` next to the world and survive starting a new world.

## Rules

- Rocks take 3 punches and drop 2 stone. Trees take 4 punches and drop 3 wood.
- Build items: **wall** (1 stone, 12 zombie hits) and **door** (2 wood, 8 zombie hits). You can walk
  through doors; zombies can't. Punching your own buildings breaks them for a partial refund.
- **Catapult tower** (5 stone, 3 wood): automatically lobs a rock at the nearest zombie within
  7 tiles every ~1.7 s. Each shot costs 1 stone from your inventory, so keep mining. Rocks fly
  in an arc over walls, lead their target, and deal 2 splash damage. With no stone left it sits
  empty and warns you. Looking at a catapult, or getting ready to place one, shows its range
  for a few seconds.
- **Ballista tower** (2 stone, 5 wood): shoots a bolt at the nearest zombie within 9 tiles every
  ~1.3 s for 1 wood a shot. Bolts fly flat and fast and deal 3 damage, so a ballista is the
  harder hitter, but it can't shoot over walls. It only fires at zombies it can see in a straight
  line, and a bolt stops on anything zombies can't walk through (walls, doors, rocks, trees). Build
  it into your wall line, not behind it.
- Walking straight into a corner slides you into line with the tile ahead (corner assist).
- A day lasts about 3 minutes: 90 s of daylight, then dusk, about 75 s of night, then dawn.
- Zombies get more dangerous the farther you are from the world spawn, not as the days go by.
  Every 40 tiles is one danger tier (shown under the clock once you're past tier 1). A tier-*n* night
  brings `1 + 2n` zombies (up to 60), and they're faster each tier up to tier 10 and tougher every
  4th tier. Home stays as safe as night 1. They trickle in from off-screen, path-find around rocks
  and trees, and claw through walls, doors and catapults only when that's shorter than walking
  around. Daylight burns them away. Zombies only exist around you: they rise 12-16 tiles away
  (never near a torch) and are dropped past 40 tiles, and nothing attacks a base you're away from.
- **Swarms**: every 10th night is a swarm, with 3x the zombies plus 4. The HUD warns you the day
  before (`SWARM TOMORROW`) and the day of (`SWARM TONIGHT`). From danger tier 2, swarms also
  bring **brutes**: big, half-speed zombies with enough health that it takes two ballistae shooting
  at nothing else to kill one before it reaches them, of the kind you should have by that tier:
  wooden at tier 2, iron at 3, silver at 4, gold at 5, cobalt at 6 and adamant at 7 (each metal's
  ballista one tier after its ore turns up). Past tier 7 they gain another 20% health per tier
  up to tier 10. That's 60 health at tier 2, about 100 at 3, 200 at 4, 340 at 5, 520 at 6,
  830 at 7 and 1160 at 10. A brute's bite takes 2 hearts and it claws
  through walls more than twice as fast as a zombie. One brute at tiers 2-3, then one more
  every 2 tiers (up to 4).
- **Torch** (1 wood, 1 stone): lights about 3 tiles around it at night, and no zombie rises
  within 8 tiles of one. Zombies that are already out still walk through the light, so
  torches thin out a night rather than stopping one. Punch it to pick it up.
- **Iron ore**: rocks with rusty specks. There's none within 40 tiles of spawn (danger tier 1); past
  that about 6% of rocks are ore at tier 2, rising ~6% per tier to about 40% at tier 7 and beyond,
  so the iron is out where the zombies are tougher. You need at least a stone pickaxe to mine it
  (fists just clink off); it drops 1 iron, plus the pickaxe's bonus.
- **Silver ore**: rocks with blue-white specks, only from 80 tiles out (danger tier 3): about 4%
  of rocks there, rising ~4% per tier to about 16%. It takes an iron pickaxe to mine and drops
  1 silver, plus the pickaxe's bonus.
- **Deeper ores**, each needing the pickaxe of the metal before it and dropping 1 plus the
  pickaxe's bonus: **gold** (yellow specks) from 120 tiles out (tier 4), about 3% more of the rocks
  each tier up to ~12%; **cobalt** (deep blue) from tier 5, ~2% a tier up to ~9%; **adamant**
  (violet) from tier 6, ~1.5% a tier up to ~6%. The inventory shows stone and wood always and a
  metal once you hold some, in a second column past four rows.
- **Toolbench** (10 wood, 5 stone): face it and press B to make tools. A/D picks, B makes,
  Tab/Esc closes. The bench is a grid like the build menu: one column per tool line (A/D), tiers
  going down (W/S). Tools are permanent (you keep them when you die), and there's nothing to switch
  between: your best tool of the right kind is used automatically on whatever you punch, and it
  shows next to your hearts.

  | Tool | Cost | Effect |
  | --- | --- | --- |
  | Stone pickaxe | 50 wood, 50 stone | rocks, walls and towers break 2x faster; +1 from rocks and ore; lets you mine iron ore |
  | Stone axe | 50 wood, 50 stone | trees and wooden things break 2x faster; +1 wood from trees |
  | Iron pickaxe | 40 iron, 20 wood, 20 stone (needs the stone pickaxe) | 4x faster; +2 from rocks and ore; lets you mine silver ore |
  | Iron axe | 40 iron, 20 wood, 20 stone (needs the stone axe) | 4x faster; +2 wood from trees |
  | Stone sword | 50 wood, 50 stone | punches hit zombies for 2 instead of 1 |
  | Iron sword | 40 iron, 20 wood, 20 stone (needs the stone sword) | punches hit zombies for 3 |
  | Silver pickaxe | 30 silver, 20 iron (needs the iron pickaxe) | 6x faster; +3 from rocks and ore |
  | Silver axe | 30 silver, 20 iron (needs the iron axe) | 6x faster; +3 wood from trees |
  | Silver sword | 30 silver, 20 iron (needs the iron sword) | punches hit zombies for 5 |
  | Gold pickaxe / axe | 30 gold, 20 silver | 8x faster; +4; the pickaxe mines cobalt |
  | Gold sword | 30 gold, 20 silver | punches hit zombies for 7 |
  | Cobalt pickaxe / axe | 30 cobalt, 20 gold | 10x faster; +5; the pickaxe mines adamant |
  | Cobalt sword | 30 cobalt, 20 gold | punches hit zombies for 9 |
  | Adamant pickaxe / axe | 30 adamant, 20 cobalt | 12x faster; +6 |
  | Adamant sword | 30 adamant, 20 cobalt | punches hit zombies for 12 |

  Each tier needs the one below it in that line. The silver pickaxe mines gold. The bench and
  the build menu show three tiers at a time and scroll to follow the selection (yellow arrows
  mark more above or below).

  Extra drops only come from things that grow in the world, never from breaking your own buildings.
- **Wood floor** (1 wood): laid on the ground under everything else. Anyone can walk on it, and
  you can build walls, beds and towers on top. You can also lay one under something you've
  already built (a torch, a wall, a toolbench), but not under trees or rocks. Punch an empty floor twice to take it up for
  1 wood. Floors live on their own ground layer, so they aren't lost when you build over them.
- **Bed** (4 wood): building one makes it your respawn point (the newest bed wins). You can stand
  on it; zombies can't, and they'll claw it apart (6 hits), which resets your spawn.
- **Repairs**: face a cracked building (or a cracked floor with nothing on it) and press B to mend
  it fully. It costs the building's price scaled by how damaged it is, rounded up, and the
  bottom-right box shows REPAIR and that cost while the target marker turns green. At a cracked
  toolbench you can't afford to fix, B opens the bench instead. When the selected item can't go on
  the tile you're facing (or is still locked), the box shows it crossed out with no cost.
- **Iron wall** (2 iron, 1 stone, 36 zombie hits) and **iron door** (2 iron, 2 wood, 24 zombie
  hits) unlock once you've made any iron tool; until then they show locked in the build menu,
  under the wall and door. They share the wall's and door's number keys (press 1 twice for the
  iron wall).
  You can build them outright, or upgrade in place: face a wall (or door) with any tier of that
  line selected, and the box shows UPGRADE and the difference in price (2 iron) with a gold target
  marker. B swaps it for the next tier up at full strength, keeping any floor under it.
  A cracked building is repaired first, and the next B upgrades it.
- **Silver wall** (2 silver, 2 iron, 1 stone, 72 zombie hits) and **silver door** (2 silver,
  2 iron, 2 wood, 48 zombie hits) unlock with any silver tool and sit under the iron ones. They
  upgrade from iron for 2 silver, so a plain wall goes up one tier per B: wall, iron, silver.
- **Gold, cobalt and adamant walls and doors** carry on the line, each costing 2 of its metal and
  2 of the one before (plus 1 stone, or 2 wood for a door) and upgrading the tier below for 2 of
  its metal. Walls take 120 / 180 / 250 zombie hits, doors 80 / 120 / 170. They unlock with any
  gold, cobalt or adamant tool.
- **Iron and silver towers**: the catapult and ballista upgrade the same way, and they're
  expensive. Each still costs the same ammo per shot.

  | Tower | Cost | Range | Shot every | Damage | Zombie hits |
  |---|---|---|---|---|---|
  | Catapult | 5 stone, 3 wood | 7 tiles | 1.7 s | 2, splash 9 px | 10 |
  | Iron catapult | +25 iron | 8 tiles | 1.4 s | 3, splash 11 px | 30 |
  | Silver catapult | +20 silver | 9 tiles | 1.1 s | 4, splash 13 px | 60 |
  | Ballista | 2 stone, 5 wood | 9 tiles | 1.4 s | 3 | 10 |
  | Iron ballista | +25 iron | 10 tiles | 1.0 s | 4 | 30 |
  | Silver ballista | +20 silver | 11 tiles | 0.8 s | 6 | 60 |
  | Gold catapult | +20 gold | 10 tiles | 1.0 s | 5, splash 15 px | 100 |
  | Cobalt catapult | +20 cobalt | 11 tiles | 0.8 s | 6, splash 17 px | 150 |
  | Adamant catapult | +20 adamant | 12 tiles | 0.7 s | 8, splash 19 px | 220 |
  | Gold ballista | +20 gold | 12 tiles | 0.7 s | 8 | 100 |
  | Cobalt ballista | +20 cobalt | 13 tiles | 0.6 s | 10 | 150 |
  | Adamant ballista | +20 adamant | 14 tiles | 0.5 s | 13 | 220 |

  From gold up, a tower's full price is 20 of its metal and 20 of the one before, plus the
  wooden tower's stone and wood; the "+" column is the upgrade price from the tier below.

  Iron towers unlock with any iron tool, silver ones with any silver tool.
- You have 5 hearts and regenerate during the day. If you die you respawn at your bed, or at the
  world spawn if you have none, with your inventory; everything you built stays.

## Saving

The world is persistent. It autosaves every 20 s and again on quit (hold Esc, SIGINT or SIGTERM)
to `~/.local/share/nightmason/` (override with `NM_SAVE=<dir>`; `NM_SAVE=` disables saving).

- `world.dat`: a short text file with the seed, clock, player, inventory, stats and the zombies
  that are out.
- `r.<x>.<y>` (tiles) and `g.<x>.<y>` (ground layer: floors): region files of 8x8 chunks. Each has a 64-byte presence header followed by 64 fixed
  256-byte slots, written sparsely, so a chunk is one `pread`/`pwrite`. Only chunks you've
  changed are stored. Everything else regenerates from the seed.

## Building

```sh
make cross     # static aarch64-musl binary for the Cardputer (Rust's bundled lld, no extra toolchain)
make deploy    # install into the APPLaunch launcher on the device (DEVICE=cardputer)
make knulli    # SDL2 port: x86_64 and aarch64 binaries plus Nightmason.sh, in dist/knulli/
make           # host build for headless testing
make sprites   # repack the art (needs the source sheets, see Art below)
```

Needs `rustup target add aarch64-unknown-linux-musl` for `make cross`. `make knulli` also needs
`aarch64-unknown-linux-gnu`, Docker, and libSDL2 on the machine that builds the x86_64 binary.

## Knulli

The port is for two machines from one launcher. The handheld is an Anbernic RG35XX+ / RG35XX 2024
running Knulli (Allwinner H700, aarch64, 640×480). The desk test is Batocera x86_64 in VirtualBox,
same screen and the same kind of pad. Copy the contents of `dist/knulli/` into `roms/ports/`
(so `Nightmason.sh`, `nightmason/nightmason.aarch64`, `nightmason/nightmason.x86_64` and
`images/Nightmason.png` sit directly inside `roms/ports/`). Update the gamelist and launch
Nightmason from Ports. Batocera runs `bash Nightmason.sh`, the script `exec`s the matching
binary, and the menu returns when that process exits.

The world is saved to `/userdata/saves/ports/nightmason`. The picture is one SDL2 fullscreen
window, 640×480, with the 160×85 playfield integer-scaled and centered on black. Sound goes
through SDL. The binary links the system's `libSDL2`; it does not open `/dev/fb0`.

| Button | Action |
| --- | --- |
| D-pad | Move (tap to turn without stepping). No stick |
| Bottom face button | Punch, and confirm in menus |
| Right face button | Build the selected item. Also confirms in menus |
| Left face button | Build menu; press again to close |
| Top face button | Cycle the selected item's tier |
| L / R | Previous / next build item. In the build menu, previous / next category |
| Start | Pause. Hold to save and quit |

Select+Start is left for the firmware's quit hotkey. A SIGTERM (that hotkey) saves and exits.
If punch and build feel swapped, uncomment `NM_SWAP_AB=1` in `Nightmason.sh`.

The on-screen hints use these positions while `NM_HANDHELD=1`, which the script sets. Rebinding
in Settings is for a USB keyboard. The fixed keys (Enter, Tab, Esc, the arrows) can't be taken.

## Layout

- `src/world.rs`: infinite world in 16x16 chunks, 1 byte per tile (256 B per chunk, up to 255 tile
  kinds), plus a ground layer for floors that's only allocated in chunks that have one. Chunks within 2 chunks of the player are loaded. Past 3 they're written out if edited
  and dropped, so at most 49 chunks (about 13 KB) are ever resident. `get` pages a chunk in on
  demand, so it's correct anywhere.
- `src/save.rs`: region files and `world.dat`.
- `src/content.rs`: the data tables. `TILES` defines each tile's look, collision for players and
  zombies, durability, punches to break, whether zombies claw through it, and drops. `RESOURCES`
  defines resources and their HUD icons. `RECIPES` defines build-menu entries, their category tab (`CATEGORIES`) and costs. `TOOLS`
  defines what the toolbench makes (speed and yield bonus per tool line), and each tile's `tool`
  says which tool line helps break it.
  Adding a build item takes a sprite, a tile id plus `TILES` entry, and one `RECIPES` line. The
  menu, HUD, costs and drops all follow from the tables.
  Giving a tile a `turret` spec (lobbed or flat, range, reload, ammo, damage, splash, flight
  time, fired sprite) makes it shoot, so a new tower type is just another table entry.
- `src/game.rs`: player, punching and building, the day/night cycle, the HUD and the build menu.
  Zombies follow a Dijkstra flow field (49x49 tiles around the player, rebuilt twice a second).
  Turrets fire arcing projectiles.
- `src/gfx.rs`: a 160x85 canvas (20x10 tiles of 8x8), palette sprites, a 3x5 font, and banded
  lantern lighting. `present` scales it 2x to the Cardputer's 320x170 panel; `blit` integer-scales
  it into a framebuffer. The Knulli port scales that same canvas into a 640×480 SDL window.
- `src/fb.rs`: the Cardputer and host-test output. Opens `/dev/fb0` (or `NM_FB`), or falls back to
  the 320x170 dump when the target isn't a framebuffer.
- `src/sdl.rs`: the Batocera/Knulli window, game controller and audio device. Built with `--features sdl`.
- `src/input.rs`: raw evdev reader on the Cardputer. The SDL build polls the game controller instead
  and turns the d-pad and face buttons into the game's keys.
- `src/audio.rs`: a small sfxr-style synth (square/saw/triangle/sine/noise voices with pitch
  slides, envelopes and filters) mixed on its own thread. The Cardputer pipes 24 kHz mono to `pw-cat`
  (or `aplay`). The Knulli port queues the same stream to SDL.
  Sounds are parameter lists in `content.rs` (`sfx`), a few dozen bytes each, with no sample
  data. Tiles name the sound they make when hit, and turrets the sounds of firing and landing.
  The mixer also steps through songs (`src/music.rs`, generated by `make music`), starting each
  note's instrument voices at the note's pitch.
- `assets/sprites.bin`: every sprite packed as one palette-index byte per pixel (50 8x8 blocks, 47 colours,
  3 KB). Sprites can span several tiles (the 16x16 trees), generated by `tools/pack_sprites.py` from `assets/src/`.

## Testing without the device

Environment hooks: `NM_FB` (write frames to a file instead of `/dev/fb0`), `NM_INPUT` (evdev
source), `NM_SAVE` (save dir), `NM_SEED` (new worlds only), `NM_TICK` (start time, e.g. 3300 = night 1), `NM_INV` (e.g. `20,10,5,2` = stone,wood,iron,silver), `NM_FRAMES` (exit after
N frames), `NM_AUDIO` (`off`, or a file to write the raw 24 kHz s16 mono output to; drive.py
defaults it to `off`). `NM_HANDHELD` and `NM_SWAP_AB` are the handheld hooks described under Knulli.
`tools/drive.py` feeds scripted key presses through a FIFO and saves screenshots;
`tools/fbshot.py` turns a framebuffer dump into a PNG. drive.py saves to `<workdir>/save`, so
running it again with the same workdir continues that world. The game starts on the title
screen, so scripts usually begin with `tap enter`. `cargo test` checks chunk and floor paging, turret line of sight, torch spawn blocking,
tool effects, swords, and iron ore placement and gating.

```sh
NM_SEED=7 NM_TICK=2900 NM_INV=20,20 python3 tools/drive.py target/release/nightmason /tmp/nm \
  "wait 5; tap enter; tap s; tap b; tap w; tap b; wait 300; shot night"
```

## Art

The repo ships only what the game needs: `assets/sprites.bin` (packed sprites, built into the
binary) and `assets/icon_100.png` (launcher icon). The source sheets aren't redistributed here. To
change the art and run `make sprites`, download them from the links below into `assets/src/`
(git-ignored) under these names:

| File in `assets/src/` | From |
| --- | --- |
| `TinyFarm_Tiles.png`, `TinyFarm_MapDecorations.png`, `TinyFarm_Structures.png` | "Tiny Ranch" by gvituri: https://gvituri.itch.io/tiny-ranch |
| `characters_8x8.png` | "8x8 Character and Sprite Sheet", OpenGameArt: https://opengameart.org/content/8x8-character-and-sprite-sheet |
| `catapult.png`, `ballista.png`, `bed.png`, `floor.png`, `torch.png`, `tools.png`, `ore.png` | Generated by the `tools/draw_*.py` scripts (`make sprites` runs them) |

Credits:

- Characters (player, zombies): "8x8 Character and Sprite Sheet", OpenGameArt
  (https://opengameart.org/content/8x8-character-and-sprite-sheet)
- Tiles, rocks, trees, walls, doors and wood: "Tiny Ranch" by gvituri (https://gvituri.itch.io/tiny-ranch)
- Catapult tower: hand-drawn in the Tiny Ranch palette on a Tiny Ranch wall block
  (`tools/draw_catapult.py`), composed from a PixelLab sketch
- Ballista tower: hand-drawn in the Tiny Ranch palette on a Tiny Ranch wall block
  (`tools/draw_ballista.py`)
- Bed: hand-drawn in the Tiny Ranch palette (`tools/draw_bed.py`)
- Wood floor: hand-drawn in the Tiny Ranch palette (`tools/draw_floor.py`)
- Torch: hand-drawn in the Tiny Ranch palette (`tools/draw_torch.py`)
- Toolbench, pickaxes, axes and swords: hand-drawn in the Tiny Ranch palette (`tools/draw_tools.py`)
- Iron ore: the Tiny Ranch rocks with hand-added rust specks (`tools/draw_ore.py`)
- Launcher icon (`assets/icon_100.png`): made from the character and Tiny Ranch wall sprites above

## Sound effects

The game's sounds are synth parameters in `src/content.rs` (`sfx`). To design them by ear:

    python3 tools/sfx_designer.py

That opens a local page (127.0.0.1:8765) listing the game's sounds. It plays them with a JavaScript
copy of `src/audio.rs`, which matches the game's output sample for sample. Edit voices with the
sliders, start new sounds from the Hit/Pickup/Blip/Explosion/Shoot/Random generators, press M to
mutate, then **Save designs** (writes `tools/sfx_designs.json`). **Rust for changed** shows the
`content.rs` entries for everything new or changed. Edits also persist in the browser between
sessions; **Reload from game** starts over from `content.rs`.

### Music

The same server has a sequencer at http://127.0.0.1:8765/music (`python3 tools/sfx_designer.py
--music` opens it directly). Songs are tracks (each playing one instrument), 8–64-step patterns
of 16th notes edited on a piano roll, and an arrangement of patterns that loops. Instruments are
the sound-effect synth played at the note's pitch, plus two switches per voice: **fixed pitch**
(drums) and **hold for note length** (off = one-shot). Start from the built-in presets (leads,
bass, pads, organ, bell, kick, snare, hats...) or make your own; instruments are shared by all
songs. The keyboard plays the selected instrument like a piano (Z–M and Q–U), and **step record**
writes notes as you play. **Save** writes `tools/music_designs.json`; then `make music` turns
every song there into `src/music.rs` (about 4 bytes a note) for the game to play. The title screen
plays `TITLE_MUSIC` (`content.rs`), currently Night Theme; there's no music in the game itself.

### Generated samples (fal)


`tools/gen_sfx.py` generates sound effects on the host with fal's
`cassetteai/sound-effects-generator` model (text-to-WAV, 1–30 s, about $0.01 per run):

    python3 tools/gen_sfx.py axe_chop "short wooden thunk of an axe hitting a tree" --duration 1

It writes `assets/sfx/<name>.wav`. It reads `FAL_KEY` from the environment or from `.env` in the
repo root (git-ignored; keys are managed at https://fal.ai/dashboard/keys). The game's own sounds are
synthesized (see `src/audio.rs`), so these files are only reference material for now.
