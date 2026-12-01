//! Game content tables. To add something new:
//!   - a resource: add a `Res` variant and a `RESOURCES` entry (same order)
//!   - a tile: add an id constant and a `TILES` entry at that index (max 255 kinds);
//!     give it a `turret` to make it shoot at zombies
//!   - a build-menu category: add a `Cat` variant and a `CATEGORIES` name (same order)
//!   - a tool: add a `TOOLS` entry (and a `Tool` kind if it's a new line of tools); set `tool` on
//!     the tiles it helps with
//!   - a sound: add a `sfx` const (a few synth `Voice`s) and list it in `SOUNDS`; tiles name
//!     the sound they make when hit, turrets the sounds of firing and landing
//!   - music: make it in the music designer, `make music`, and point e.g. `TITLE_MUSIC` at it
//!   - a build item: add a `RECIPES` entry pointing at its tile, in a category, with a one-line `desc` (<= 40
//!     chars, using only glyphs in gfx.rs). Art up to 2x2 blocks fits a build-menu cell
//! Sprites come from tools/pack_sprites.py (`make sprites`).
use crate::audio::{Sfx, Song, Voice, Wave, VOICE};
use crate::gfx::rgb;
use crate::sprites as spr;

#[derive(Clone, Copy, PartialEq)]
pub enum Res {
    Stone,
    Wood,
    Iron,
    Silver,
    Gold,
    Cobalt,
    Adamant,
}

pub struct ResDef {
    pub name: &'static str,
    pub icon: usize,
}

pub const RESOURCES: &[ResDef] = &[
    ResDef { name: "STONE", icon: spr::ROCK0 },
    ResDef { name: "WOOD", icon: spr::WOOD },
    ResDef { name: "IRON", icon: spr::ORE0 },
    ResDef { name: "SILVER", icon: spr::SILVER_ORE0 },
    ResDef { name: "GOLD", icon: spr::GOLD_ORE0 },
    ResDef { name: "COBALT", icon: spr::COBALT_ORE0 },
    ResDef { name: "ADAMANT", icon: spr::ADAMANT_ORE0 },
];
pub const RES_COUNT: usize = RESOURCES.len();

pub type Tile = u8;
pub const GRASS: Tile = 0;
pub const ROCK: Tile = 1;
pub const WALL: Tile = 2;
pub const TREE: Tile = 3;
pub const DOOR: Tile = 4;
pub const CATAPULT: Tile = 5;
pub const BED: Tile = 6; // ids are saved on disk: append new tiles, never renumber
pub const BALLISTA: Tile = 7;
pub const WOOD_FLOOR: Tile = 8;
pub const TORCH: Tile = 9;
pub const TOOLBENCH: Tile = 10;
pub const IRON_ORE: Tile = 11;
pub const IRON_WALL: Tile = 12;
pub const IRON_DOOR: Tile = 13;
pub const SILVER_ORE: Tile = 14;
pub const SILVER_WALL: Tile = 15;
pub const SILVER_DOOR: Tile = 16;
pub const IRON_CATAPULT: Tile = 17;
pub const IRON_BALLISTA: Tile = 18;
pub const SILVER_CATAPULT: Tile = 19;
pub const SILVER_BALLISTA: Tile = 20;
pub const GOLD_ORE: Tile = 21;
pub const GOLD_WALL: Tile = 22;
pub const GOLD_DOOR: Tile = 23;
pub const GOLD_CATAPULT: Tile = 24;
pub const GOLD_BALLISTA: Tile = 25;
pub const COBALT_ORE: Tile = 26;
pub const COBALT_WALL: Tile = 27;
pub const COBALT_DOOR: Tile = 28;
pub const COBALT_CATAPULT: Tile = 29;
pub const COBALT_BALLISTA: Tile = 30;
pub const ADAMANT_ORE: Tile = 31;
pub const ADAMANT_WALL: Tile = 32;
pub const ADAMANT_DOOR: Tile = 33;
pub const ADAMANT_CATAPULT: Tile = 34;
pub const ADAMANT_BALLISTA: Tile = 35;

pub enum Look {
    /// Nothing drawn over the grass.
    Ground,
    /// Laid on the ground layer under everything else (floors): walkable, and you can build on
    /// top of it.
    Floor(&'static [usize]),
    /// 8x8 sprite; the variant is picked per tile by hash. `bool` = may be mirrored.
    Small(&'static [usize], bool),
    /// Multi-block sprite (w x h blocks of 8x8) standing on the tile, centred horizontally and
    /// overhanging the rows above (trees, towers). `bool` = may be mirrored.
    Big(&'static [usize], i32, i32, bool),
}

/// A tile that shoots the nearest zombie, paid for from the player's inventory.
pub struct Turret {
    /// true: lobbed in an arc, clearing walls. false: flies flat, so it needs a clear line to
    /// the target and stops on anything zombies can't walk through.
    pub arc: bool,
    /// Range in art pixels (8 per tile), measured from the tile centre.
    pub range: f32,
    /// Ticks between shots (30 ticks = 1 s).
    pub reload: u16,
    pub ammo: (Res, u32),
    pub damage: i32,
    /// Everything within this many pixels of the impact is hit.
    pub splash: f32,
    /// Ticks in the air.
    pub flight: u16,
    /// Sprite shown just after firing or when out of ammo (same block size as the tile's look).
    pub fired: usize,
    /// Sounds of the shot leaving and of it landing (or sticking in a wall).
    pub fire: Sfx,
    pub land: Sfx,
}

pub struct TileDef {
    pub name: &'static str,
    pub look: Look,
    pub blocks_player: bool,
    pub blocks_zombie: bool,
    /// Durability; 0 = can't be damaged.
    pub hp: u8,
    /// Punches the player needs to break it.
    pub punches: u8,
    /// Zombies claw through it when it's in their way.
    pub zombies_break: bool,
    /// What the player gets for breaking it.
    pub drops: &'static [(Res, u32)],
    /// Particle colour when hit.
    pub debris: u16,
    pub turret: Option<Turret>,
    /// Building one makes it your respawn point (while it stands).
    pub spawn: bool,
    /// Glow radius in art pixels at night (0 = none). Zombies never rise near a light.
    pub light: u8,
    /// The tool that breaks it faster (and, for natural things, yields more).
    pub tool: Option<Tool>,
    /// The tier of that tool you need to break it at all (0 = bare hands will do).
    pub min_tier: u8,
    /// Pressing B while facing it opens the toolbench.
    pub bench: bool,
    /// Sound when it's hit (by you or by zombies).
    pub sound: Sfx,
}

/// Defaults for new entries: `TileDef { name: "X", hp: 5, ..PLAIN }`.
const PLAIN: TileDef = TileDef {
    name: "", look: Look::Ground, blocks_player: false, blocks_zombie: false,
    hp: 0, punches: 0, zombies_break: false, drops: &[], debris: 0, turret: None, spawn: false,
    light: 0, tool: None, min_tier: 0, bench: false, sound: sfx::WOOD_HIT,
};

pub const TILES: &[TileDef] = &[
    TileDef { name: "GRASS", ..PLAIN },
    TileDef {
        name: "ROCK", sound: sfx::STONE_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::ROCK0, spr::ROCK1], true),
        blocks_player: true, blocks_zombie: true,
        hp: 3, punches: 3, zombies_break: false, drops: &[(Res::Stone, 2)], debris: rgb(160, 160, 180), turret: None, ..PLAIN
    },
    TileDef {
        name: "WALL", sound: sfx::STONE_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::WALL], false),
        blocks_player: true, blocks_zombie: true,
        hp: 12, punches: 4, zombies_break: true, drops: &[(Res::Stone, 1)], debris: rgb(200, 200, 210), turret: None, ..PLAIN
    },
    TileDef {
        name: "TREE", tool: Some(Tool::Axe), look: Look::Big(&[spr::PINE, spr::OAK], 2, 2, true),
        blocks_player: true, blocks_zombie: true,
        hp: 4, punches: 4, zombies_break: false, drops: &[(Res::Wood, 3)], debris: rgb(110, 170, 70), turret: None, ..PLAIN
    },
    TileDef {
        name: "DOOR", tool: Some(Tool::Axe), look: Look::Small(&[spr::DOOR], false),
        blocks_player: false, blocks_zombie: true,
        hp: 8, punches: 3, zombies_break: true, drops: &[(Res::Wood, 1)], debris: rgb(190, 110, 60), turret: None, ..PLAIN
    },
    TileDef {
        name: "CATAPULT", sound: sfx::STONE_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 10, punches: 4, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1)],
        debris: rgb(190, 110, 60),
        turret: Some(Turret {
            arc: true, range: 56.0, reload: 50, ammo: (Res::Stone, 1), damage: 2, splash: 9.0, flight: 24,
            fired: spr::CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "BED", tool: Some(Tool::Axe), look: Look::Small(&[spr::BED], false),
        blocks_player: false, blocks_zombie: true,
        hp: 6, punches: 2, zombies_break: true, drops: &[(Res::Wood, 2)], debris: rgb(77, 101, 180),
        spawn: true, ..PLAIN
    },
    TileDef {
        name: "BALLISTA", sound: sfx::STONE_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 10, punches: 4, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2)],
        debris: rgb(190, 110, 60),
        turret: Some(Turret {
            arc: false, range: 72.0, reload: 40, ammo: (Res::Wood, 1), damage: 3, splash: 5.0, flight: 9,
            fired: spr::BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "WOOD FLOOR", tool: Some(Tool::Axe), look: Look::Floor(&[spr::FLOOR]),
        hp: 2, punches: 2, drops: &[(Res::Wood, 1)], debris: rgb(205, 104, 61), ..PLAIN
    },
    TileDef {
        name: "TORCH", tool: Some(Tool::Axe), look: Look::Small(&[spr::TORCH], true),
        hp: 1, punches: 1, drops: &[(Res::Wood, 1)], debris: rgb(251, 185, 84), light: 28, ..PLAIN
    },
    TileDef {
        name: "TOOLBENCH", tool: Some(Tool::Axe), look: Look::Small(&[spr::TOOLBENCH], false),
        blocks_player: true, blocks_zombie: true, hp: 10, punches: 4, zombies_break: true,
        drops: &[(Res::Wood, 5), (Res::Stone, 2)], debris: rgb(205, 104, 61), bench: true, ..PLAIN
    },
    TileDef {
        name: "IRON ORE", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::ORE0, spr::ORE1], true),
        blocks_player: true, blocks_zombie: true, hp: 6, punches: 6, min_tier: 1,
        drops: &[(Res::Iron, 1)], debris: rgb(205, 104, 61), ..PLAIN
    },
    TileDef {
        name: "IRON WALL", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::IRON_WALL], false),
        blocks_player: true, blocks_zombie: true, hp: 36, punches: 6, zombies_break: true,
        drops: &[(Res::Stone, 1), (Res::Iron, 2)], debris: rgb(170, 185, 200), ..PLAIN
    },
    TileDef {
        name: "IRON DOOR", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::IRON_DOOR], false),
        blocks_zombie: true, hp: 24, punches: 5, zombies_break: true,
        drops: &[(Res::Wood, 1), (Res::Iron, 2)], debris: rgb(170, 185, 200), ..PLAIN
    },
    TileDef {
        name: "SILVER ORE", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::SILVER_ORE0, spr::SILVER_ORE1], true),
        blocks_player: true, blocks_zombie: true, hp: 9, punches: 9, min_tier: 2,
        drops: &[(Res::Silver, 1)], debris: rgb(200, 220, 245), ..PLAIN
    },
    TileDef {
        name: "SILVER WALL", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::SILVER_WALL], false),
        blocks_player: true, blocks_zombie: true, hp: 72, punches: 8, zombies_break: true,
        drops: &[(Res::Stone, 1), (Res::Iron, 2), (Res::Silver, 2)], debris: rgb(220, 232, 248), ..PLAIN
    },
    TileDef {
        name: "SILVER DOOR", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::SILVER_DOOR], false),
        blocks_zombie: true, hp: 48, punches: 6, zombies_break: true,
        drops: &[(Res::Wood, 1), (Res::Iron, 2), (Res::Silver, 2)], debris: rgb(220, 232, 248), ..PLAIN
    },
    TileDef {
        name: "IRON CATAPULT", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::IRON_CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 30, punches: 6, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1), (Res::Iron, 10)],
        debris: rgb(170, 185, 200),
        turret: Some(Turret {
            arc: true, range: 64.0, reload: 40, ammo: (Res::Stone, 1), damage: 3, splash: 11.0, flight: 24,
            fired: spr::IRON_CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "IRON BALLISTA", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::IRON_BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 30, punches: 6, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2), (Res::Iron, 10)],
        debris: rgb(170, 185, 200),
        turret: Some(Turret {
            arc: false, range: 80.0, reload: 30, ammo: (Res::Wood, 1), damage: 4, splash: 5.0, flight: 9,
            fired: spr::IRON_BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "SILVER CATAPULT", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::SILVER_CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 60, punches: 8, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1), (Res::Iron, 10), (Res::Silver, 8)],
        debris: rgb(220, 232, 248),
        turret: Some(Turret {
            arc: true, range: 72.0, reload: 32, ammo: (Res::Stone, 1), damage: 4, splash: 13.0, flight: 24,
            fired: spr::SILVER_CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "SILVER BALLISTA", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::SILVER_BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 60, punches: 8, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2), (Res::Iron, 10), (Res::Silver, 8)],
        debris: rgb(220, 232, 248),
        turret: Some(Turret {
            arc: false, range: 88.0, reload: 24, ammo: (Res::Wood, 1), damage: 6, splash: 5.0, flight: 9,
            fired: spr::SILVER_BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "GOLD ORE", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::GOLD_ORE0, spr::GOLD_ORE1], true),
        blocks_player: true, blocks_zombie: true, hp: 12, punches: 12, min_tier: 3,
        drops: &[(Res::Gold, 1)], debris: rgb(245, 200, 90), ..PLAIN
    },
    TileDef {
        name: "GOLD WALL", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::GOLD_WALL], false),
        blocks_player: true, blocks_zombie: true, hp: 120, punches: 9, zombies_break: true,
        drops: &[(Res::Stone, 1), (Res::Silver, 2), (Res::Gold, 2)], debris: rgb(245, 200, 90), ..PLAIN
    },
    TileDef {
        name: "GOLD DOOR", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::GOLD_DOOR], false),
        blocks_zombie: true, hp: 80, punches: 7, zombies_break: true,
        drops: &[(Res::Wood, 1), (Res::Silver, 2), (Res::Gold, 2)], debris: rgb(245, 200, 90), ..PLAIN
    },
    TileDef {
        name: "GOLD CATAPULT", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::GOLD_CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 100, punches: 9, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1), (Res::Silver, 8), (Res::Gold, 8)],
        debris: rgb(245, 200, 90),
        turret: Some(Turret {
            arc: true, range: 80.0, reload: 28, ammo: (Res::Stone, 1), damage: 5, splash: 15.0, flight: 24,
            fired: spr::GOLD_CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "GOLD BALLISTA", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::GOLD_BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 100, punches: 9, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2), (Res::Silver, 8), (Res::Gold, 8)],
        debris: rgb(245, 200, 90),
        turret: Some(Turret {
            arc: false, range: 96.0, reload: 20, ammo: (Res::Wood, 1), damage: 8, splash: 5.0, flight: 9,
            fired: spr::GOLD_BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "COBALT ORE", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::COBALT_ORE0, spr::COBALT_ORE1], true),
        blocks_player: true, blocks_zombie: true, hp: 15, punches: 15, min_tier: 4,
        drops: &[(Res::Cobalt, 1)], debris: rgb(110, 140, 230), ..PLAIN
    },
    TileDef {
        name: "COBALT WALL", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::COBALT_WALL], false),
        blocks_player: true, blocks_zombie: true, hp: 180, punches: 10, zombies_break: true,
        drops: &[(Res::Stone, 1), (Res::Gold, 2), (Res::Cobalt, 2)], debris: rgb(110, 140, 230), ..PLAIN
    },
    TileDef {
        name: "COBALT DOOR", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::COBALT_DOOR], false),
        blocks_zombie: true, hp: 120, punches: 8, zombies_break: true,
        drops: &[(Res::Wood, 1), (Res::Gold, 2), (Res::Cobalt, 2)], debris: rgb(110, 140, 230), ..PLAIN
    },
    TileDef {
        name: "COBALT CATAPULT", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::COBALT_CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 150, punches: 10, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1), (Res::Gold, 8), (Res::Cobalt, 8)],
        debris: rgb(110, 140, 230),
        turret: Some(Turret {
            arc: true, range: 88.0, reload: 24, ammo: (Res::Stone, 1), damage: 6, splash: 17.0, flight: 24,
            fired: spr::COBALT_CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "COBALT BALLISTA", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::COBALT_BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 150, punches: 10, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2), (Res::Gold, 8), (Res::Cobalt, 8)],
        debris: rgb(110, 140, 230),
        turret: Some(Turret {
            arc: false, range: 104.0, reload: 17, ammo: (Res::Wood, 1), damage: 10, splash: 5.0, flight: 9,
            fired: spr::COBALT_BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "ADAMANT ORE", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::ADAMANT_ORE0, spr::ADAMANT_ORE1], true),
        blocks_player: true, blocks_zombie: true, hp: 18, punches: 18, min_tier: 5,
        drops: &[(Res::Adamant, 1)], debris: rgb(200, 100, 180), ..PLAIN
    },
    TileDef {
        name: "ADAMANT WALL", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::ADAMANT_WALL], false),
        blocks_player: true, blocks_zombie: true, hp: 250, punches: 12, zombies_break: true,
        drops: &[(Res::Stone, 1), (Res::Cobalt, 2), (Res::Adamant, 2)], debris: rgb(200, 100, 180), ..PLAIN
    },
    TileDef {
        name: "ADAMANT DOOR", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Small(&[spr::ADAMANT_DOOR], false),
        blocks_zombie: true, hp: 170, punches: 10, zombies_break: true,
        drops: &[(Res::Wood, 1), (Res::Cobalt, 2), (Res::Adamant, 2)], debris: rgb(200, 100, 180), ..PLAIN
    },
    TileDef {
        name: "ADAMANT CATAPULT", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::ADAMANT_CATAPULT], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 220, punches: 12, zombies_break: true, drops: &[(Res::Stone, 2), (Res::Wood, 1), (Res::Cobalt, 8), (Res::Adamant, 8)],
        debris: rgb(200, 100, 180),
        turret: Some(Turret {
            arc: true, range: 96.0, reload: 20, ammo: (Res::Stone, 1), damage: 8, splash: 19.0, flight: 24,
            fired: spr::ADAMANT_CATAPULT_FIRED, fire: sfx::CATAPULT_FIRE, land: sfx::BOULDER_LAND,
        }),
        ..PLAIN
    },
    TileDef {
        name: "ADAMANT BALLISTA", sound: sfx::METAL_HIT, tool: Some(Tool::Pick), look: Look::Big(&[spr::ADAMANT_BALLISTA], 1, 2, false),
        blocks_player: true, blocks_zombie: true,
        hp: 220, punches: 12, zombies_break: true, drops: &[(Res::Stone, 1), (Res::Wood, 2), (Res::Cobalt, 8), (Res::Adamant, 8)],
        debris: rgb(200, 100, 180),
        turret: Some(Turret {
            arc: false, range: 112.0, reload: 14, ammo: (Res::Wood, 1), damage: 13, splash: 5.0, flight: 9,
            fired: spr::ADAMANT_BALLISTA_FIRED, fire: sfx::BALLISTA_FIRE, land: sfx::BOLT_LAND,
        }),
        ..PLAIN
    },
];

/// Lines of tools. You own at most one of each (your best), and it's used automatically on
/// whatever it helps with.
#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Pick,
    Axe,
    /// Doesn't break tiles: its `speed` is your punch damage against zombies.
    Sword,
}
pub const TOOL_KINDS: usize = 3;

pub struct ToolDef {
    pub kind: Tool,
    /// 1 = first tool of its line; higher tiers replace lower ones (for future upgrades).
    pub tier: u8,
    pub name: &'static str,
    pub icon: usize,
    /// Multiplies punch damage on tiles it helps with (for a sword: damage per hit on zombies).
    pub speed: u8,
    /// Extra of each drop from natural tiles (not from your own buildings).
    pub bonus: u32,
    pub cost: &'static [(Res, u32)],
    pub desc: &'static str,
}

/// Made at a toolbench. A tier above 1 upgrades the tier below it, which you need first.
pub const TOOLS: &[ToolDef] = &[
    ToolDef {
        kind: Tool::Pick, tier: 1, name: "STONE PICKAXE", icon: spr::PICKAXE, speed: 2, bonus: 1,
        cost: &[(Res::Wood, 50), (Res::Stone, 50)], desc: "MINES 2X FASTER, +1 DROP. MINES IRON",
    },
    ToolDef {
        kind: Tool::Axe, tier: 1, name: "STONE AXE", icon: spr::AXE, speed: 2, bonus: 1,
        cost: &[(Res::Wood, 50), (Res::Stone, 50)], desc: "CHOPS 2X FASTER. +1 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 1, name: "STONE SWORD", icon: spr::SWORD, speed: 2, bonus: 0,
        cost: &[(Res::Wood, 50), (Res::Stone, 50)], desc: "HITS ZOMBIES FOR 2 INSTEAD OF 1",
    },
    ToolDef {
        kind: Tool::Pick, tier: 2, name: "IRON PICKAXE", icon: spr::IRON_PICKAXE, speed: 4, bonus: 2,
        cost: &[(Res::Iron, 40), (Res::Wood, 20), (Res::Stone, 20)],
        desc: "MINES 4X FASTER, +2 DROPS. MINES SILVER",
    },
    ToolDef {
        kind: Tool::Axe, tier: 2, name: "IRON AXE", icon: spr::IRON_AXE, speed: 4, bonus: 2,
        cost: &[(Res::Iron, 40), (Res::Wood, 20), (Res::Stone, 20)],
        desc: "CHOPS 4X FASTER. +2 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 2, name: "IRON SWORD", icon: spr::IRON_SWORD, speed: 3, bonus: 0,
        cost: &[(Res::Iron, 40), (Res::Wood, 20), (Res::Stone, 20)],
        desc: "HITS ZOMBIES FOR 3 INSTEAD OF 1",
    },
    ToolDef {
        kind: Tool::Pick, tier: 3, name: "SILVER PICKAXE", icon: spr::SILVER_PICKAXE, speed: 6, bonus: 3,
        cost: &[(Res::Silver, 30), (Res::Iron, 20)],
        desc: "MINES 6X FASTER, +3 DROPS. MINES GOLD",
    },
    ToolDef {
        kind: Tool::Axe, tier: 3, name: "SILVER AXE", icon: spr::SILVER_AXE, speed: 6, bonus: 3,
        cost: &[(Res::Silver, 30), (Res::Iron, 20)],
        desc: "CHOPS 6X FASTER. +3 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 3, name: "SILVER SWORD", icon: spr::SILVER_SWORD, speed: 5, bonus: 0,
        cost: &[(Res::Silver, 30), (Res::Iron, 20)],
        desc: "SILVER BITES THE DEAD. HITS FOR 5",
    },
    ToolDef {
        kind: Tool::Pick, tier: 4, name: "GOLD PICKAXE", icon: spr::GOLD_PICKAXE, speed: 8, bonus: 4,
        cost: &[(Res::Gold, 30), (Res::Silver, 20)],
        desc: "MINES 8X FASTER, +4 DROPS. MINES COBALT",
    },
    ToolDef {
        kind: Tool::Axe, tier: 4, name: "GOLD AXE", icon: spr::GOLD_AXE, speed: 8, bonus: 4,
        cost: &[(Res::Gold, 30), (Res::Silver, 20)],
        desc: "CHOPS 8X FASTER. +4 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 4, name: "GOLD SWORD", icon: spr::GOLD_SWORD, speed: 7, bonus: 0,
        cost: &[(Res::Gold, 30), (Res::Silver, 20)],
        desc: "HITS ZOMBIES FOR 7",
    },
    ToolDef {
        kind: Tool::Pick, tier: 5, name: "COBALT PICKAXE", icon: spr::COBALT_PICKAXE, speed: 10, bonus: 5,
        cost: &[(Res::Cobalt, 30), (Res::Gold, 20)],
        desc: "10X FASTER, +5 DROPS. MINES ADAMANT",
    },
    ToolDef {
        kind: Tool::Axe, tier: 5, name: "COBALT AXE", icon: spr::COBALT_AXE, speed: 10, bonus: 5,
        cost: &[(Res::Cobalt, 30), (Res::Gold, 20)],
        desc: "CHOPS 10X FASTER. +5 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 5, name: "COBALT SWORD", icon: spr::COBALT_SWORD, speed: 9, bonus: 0,
        cost: &[(Res::Cobalt, 30), (Res::Gold, 20)],
        desc: "HITS ZOMBIES FOR 9",
    },
    ToolDef {
        kind: Tool::Pick, tier: 6, name: "ADAMANT PICKAXE", icon: spr::ADAMANT_PICKAXE, speed: 12, bonus: 6,
        cost: &[(Res::Adamant, 30), (Res::Cobalt, 20)],
        desc: "MINES 12X FASTER. +6 FROM ROCKS AND ORE",
    },
    ToolDef {
        kind: Tool::Axe, tier: 6, name: "ADAMANT AXE", icon: spr::ADAMANT_AXE, speed: 12, bonus: 6,
        cost: &[(Res::Adamant, 30), (Res::Cobalt, 20)],
        desc: "CHOPS 12X FASTER. +6 WOOD FROM TREES",
    },
    ToolDef {
        kind: Tool::Sword, tier: 6, name: "ADAMANT SWORD", icon: spr::ADAMANT_SWORD, speed: 12, bonus: 0,
        cost: &[(Res::Adamant, 30), (Res::Cobalt, 20)],
        desc: "HITS ZOMBIES FOR 12",
    },
];

pub fn affordable(cost: &[(Res, u32)], inv: &[u32; RES_COUNT]) -> bool {
    cost.iter().all(|&(r, n)| inv[r as usize] >= n)
}

/// Something you can build (as opposed to something that grows in the world).
pub fn buildable(id: Tile) -> bool {
    RECIPES.iter().any(|r| r.tile == id)
}

impl TileDef {
    pub fn is_floor(&self) -> bool {
        matches!(self.look, Look::Floor(_))
    }
}

pub fn tile(id: Tile) -> &'static TileDef {
    TILES.get(id as usize).unwrap_or(&TILES[0])
}

/// Build-menu tabs.
#[derive(Clone, Copy, PartialEq)]
pub enum Cat {
    Defense,
    Towers,
    Home,
}

pub const CATEGORIES: &[&str] = &["DEFENSE", "TOWERS", "HOME"];

pub struct Recipe {
    pub cat: Cat,
    pub tile: Tile,
    pub cost: &'static [(Res, u32)],
    /// One line (up to 40 characters) shown in the build menu.
    pub desc: &'static str,
    /// Locked until you've made a tool of at least this tier (any line); 0 = always open.
    pub tier: u8,
    /// A building this one can replace in place, for the difference in cost (B on it, with
    /// either of them selected).
    pub upgrades: Option<Tile>,
}

/// Defaults for new entries: `Recipe { cat: .., tile: .., cost: .., desc: .., ..BASIC }`.
const BASIC: Recipe = Recipe { cat: Cat::Home, tile: GRASS, cost: &[], desc: "", tier: 0, upgrades: None };

/// Build menu entries. Base items are in menu order (number keys 1-9 pick the first nine lines);
/// an item with `upgrades` sits under the item it upgrades (see `lines`).
pub const RECIPES: &[Recipe] = &[
    Recipe { cat: Cat::Defense, tile: WALL, cost: &[(Res::Stone, 1)], desc: "STOPS ZOMBIES UNTIL THEY CLAW THROUGH", ..BASIC },
    Recipe { cat: Cat::Defense, tile: DOOR, cost: &[(Res::Wood, 2)], desc: "YOU WALK THROUGH. ZOMBIES DO NOT", ..BASIC },
    Recipe {
        cat: Cat::Towers, tile: CATAPULT, cost: &[(Res::Stone, 5), (Res::Wood, 3)],
        desc: "LOBS ROCKS AT ZOMBIES. 1 STONE A SHOT", ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: BALLISTA, cost: &[(Res::Stone, 2), (Res::Wood, 5)],
        desc: "1 WOOD A SHOT. CANT SHOOT OVER WALLS", ..BASIC
    },
    Recipe { cat: Cat::Home, tile: BED, cost: &[(Res::Wood, 4)], desc: "YOU RESPAWN HERE. ZOMBIES CAN BREAK IT", ..BASIC },
    Recipe {
        cat: Cat::Home, tile: TORCH, cost: &[(Res::Wood, 1), (Res::Stone, 1)],
        desc: "LIGHTS THE NIGHT. NO ZOMBIES RISE NEAR", ..BASIC
    },
    Recipe {
        cat: Cat::Home, tile: TOOLBENCH, cost: &[(Res::Wood, 10), (Res::Stone, 5)],
        desc: "MAKE TOOLS HERE. FACE IT AND PRESS B", ..BASIC
    },
    Recipe { cat: Cat::Home, tile: WOOD_FLOOR, cost: &[(Res::Wood, 1)], desc: "LAY IT DOWN, THEN BUILD ON TOP OF IT", ..BASIC },
    // Iron tier. These sit under what they upgrade in the menu, wherever they're listed here.
    Recipe {
        cat: Cat::Defense, tile: IRON_WALL, cost: &[(Res::Iron, 2), (Res::Stone, 1)],
        desc: "3X TOUGHER. UPGRADE A WALL FOR 2 IRON", tier: 2, upgrades: Some(WALL), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: IRON_DOOR, cost: &[(Res::Iron, 2), (Res::Wood, 2)],
        desc: "3X TOUGHER. UPGRADE A DOOR FOR 2 IRON", tier: 2, upgrades: Some(DOOR), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: SILVER_WALL, cost: &[(Res::Silver, 2), (Res::Iron, 2), (Res::Stone, 1)],
        desc: "2X IRON. UPGRADE IRON WALL FOR 2 SILVER", tier: 3, upgrades: Some(IRON_WALL), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: SILVER_DOOR, cost: &[(Res::Silver, 2), (Res::Iron, 2), (Res::Wood, 2)],
        desc: "2X IRON. UPGRADE IRON DOOR FOR 2 SILVER", tier: 3, upgrades: Some(IRON_DOOR), ..BASIC
    },
    // Metal towers: tougher, longer reach, harder hitting, and expensive.
    Recipe {
        cat: Cat::Towers, tile: IRON_CATAPULT, cost: &[(Res::Iron, 25), (Res::Stone, 5), (Res::Wood, 3)],
        desc: "WIDER BLASTS, FASTER. 3X TOUGHER", tier: 2, upgrades: Some(CATAPULT), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: IRON_BALLISTA, cost: &[(Res::Iron, 25), (Res::Stone, 2), (Res::Wood, 5)],
        desc: "HITS 4, FASTER, LONGER. 3X TOUGHER", tier: 2, upgrades: Some(BALLISTA), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: SILVER_CATAPULT,
        cost: &[(Res::Silver, 20), (Res::Iron, 25), (Res::Stone, 5), (Res::Wood, 3)],
        desc: "HITS 4. HUGE BLASTS, FAR. 6X TOUGHER", tier: 3, upgrades: Some(IRON_CATAPULT), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: SILVER_BALLISTA,
        cost: &[(Res::Silver, 20), (Res::Iron, 25), (Res::Stone, 2), (Res::Wood, 5)],
        desc: "HITS 6, RAPID, LONG REACH. 6X TOUGHER", tier: 3, upgrades: Some(IRON_BALLISTA), ..BASIC
    },
    // Gold tier.
    Recipe {
        cat: Cat::Defense, tile: GOLD_WALL, cost: &[(Res::Gold, 2), (Res::Silver, 2), (Res::Stone, 1)],
        desc: "120 HITS. UPGRADE SILVER FOR 2 GOLD", tier: 4, upgrades: Some(SILVER_WALL), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: GOLD_DOOR, cost: &[(Res::Gold, 2), (Res::Silver, 2), (Res::Wood, 2)],
        desc: "80 HITS. UPGRADE SILVER FOR 2 GOLD", tier: 4, upgrades: Some(SILVER_DOOR), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: GOLD_CATAPULT,
        cost: &[(Res::Gold, 20), (Res::Silver, 20), (Res::Stone, 5), (Res::Wood, 3)],
        desc: "HITS 5 IN A WIDE BLAST. 10 TILES", tier: 4, upgrades: Some(SILVER_CATAPULT), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: GOLD_BALLISTA,
        cost: &[(Res::Gold, 20), (Res::Silver, 20), (Res::Stone, 2), (Res::Wood, 5)],
        desc: "HITS 8. 12 TILES. FIRES EVERY 0.7S", tier: 4, upgrades: Some(SILVER_BALLISTA), ..BASIC
    },
    // Cobalt tier.
    Recipe {
        cat: Cat::Defense, tile: COBALT_WALL, cost: &[(Res::Cobalt, 2), (Res::Gold, 2), (Res::Stone, 1)],
        desc: "180 HITS. UPGRADE GOLD FOR 2 COBALT", tier: 5, upgrades: Some(GOLD_WALL), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: COBALT_DOOR, cost: &[(Res::Cobalt, 2), (Res::Gold, 2), (Res::Wood, 2)],
        desc: "120 HITS. UPGRADE GOLD FOR 2 COBALT", tier: 5, upgrades: Some(GOLD_DOOR), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: COBALT_CATAPULT,
        cost: &[(Res::Cobalt, 20), (Res::Gold, 20), (Res::Stone, 5), (Res::Wood, 3)],
        desc: "HITS 6 IN A WIDE BLAST. 11 TILES", tier: 5, upgrades: Some(GOLD_CATAPULT), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: COBALT_BALLISTA,
        cost: &[(Res::Cobalt, 20), (Res::Gold, 20), (Res::Stone, 2), (Res::Wood, 5)],
        desc: "HITS 10. 13 TILES. FIRES EVERY 0.6S", tier: 5, upgrades: Some(GOLD_BALLISTA), ..BASIC
    },
    // Adamant tier.
    Recipe {
        cat: Cat::Defense, tile: ADAMANT_WALL, cost: &[(Res::Adamant, 2), (Res::Cobalt, 2), (Res::Stone, 1)],
        desc: "250 HITS. UPGRADE COBALT FOR 2 ADAMANT", tier: 6, upgrades: Some(COBALT_WALL), ..BASIC
    },
    Recipe {
        cat: Cat::Defense, tile: ADAMANT_DOOR, cost: &[(Res::Adamant, 2), (Res::Cobalt, 2), (Res::Wood, 2)],
        desc: "170 HITS. UPGRADE COBALT FOR 2 ADAMANT", tier: 6, upgrades: Some(COBALT_DOOR), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: ADAMANT_CATAPULT,
        cost: &[(Res::Adamant, 20), (Res::Cobalt, 20), (Res::Stone, 5), (Res::Wood, 3)],
        desc: "HITS 8 IN A WIDE BLAST. 12 TILES", tier: 6, upgrades: Some(COBALT_CATAPULT), ..BASIC
    },
    Recipe {
        cat: Cat::Towers, tile: ADAMANT_BALLISTA,
        cost: &[(Res::Adamant, 20), (Res::Cobalt, 20), (Res::Stone, 2), (Res::Wood, 5)],
        desc: "HITS 13. 14 TILES. FIRES EVERY 0.5S", tier: 6, upgrades: Some(COBALT_BALLISTA), ..BASIC
    },
];

/// Build lines: each starts at a base recipe (one that upgrades nothing) and runs up through
/// the recipes that upgrade it, tier by tier. Lines are in RECIPES order of their bases; the
/// number keys pick lines, and the build menu shows each as a column.
pub fn lines() -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    for (i, r) in RECIPES.iter().enumerate() {
        if r.upgrades.is_some_and(|t| RECIPES.iter().any(|b| b.tile == t)) {
            continue;
        }
        let mut line = vec![i];
        while let Some(next) = RECIPES.iter().position(|u| u.upgrades == Some(RECIPES[*line.last().unwrap()].tile)) {
            line.push(next);
        }
        out.push(line);
    }
    out
}

impl Recipe {
    pub fn name(&self) -> &'static str {
        tile(self.tile).name
    }
    pub fn icon(&self) -> usize {
        match tile(self.tile).look {
            Look::Small(v, _) | Look::Big(v, ..) | Look::Floor(v) => v[0],
            Look::Ground => spr::GRASS0,
        }
    }
    /// Full-size art: sprite id and size in 8x8 blocks.
    pub fn art(&self) -> (usize, i32, i32) {
        match tile(self.tile).look {
            Look::Small(v, _) | Look::Floor(v) => (v[0], 1, 1),
            Look::Big(v, w, h, _) => (v[0], w, h),
            Look::Ground => (spr::GRASS0, 1, 1),
        }
    }
    pub fn affordable(&self, inv: &[u32; RES_COUNT]) -> bool {
        affordable(self.cost, inv)
    }
}

/// Music on the title screen (songs come from the music designer via `make music`).
pub const TITLE_MUSIC: &Song = &crate::music::NIGHT_THEME;

/// Sound effects, as synth parameters (see audio.rs `Voice`): times in seconds, pitch in Hz,
/// slides in octaves per second. A sound is its voices played together. Statics, not consts, so
/// each effect has one address and a second copy in the same tick is the same sound.
pub mod sfx {
    use super::{Sfx, Voice, Wave::*, VOICE};

    /// Axe on wood: a filtered noise crack over a falling low thunk.
    pub static WOOD_HIT: Sfx = &[
        Voice { wave: Noise, freq: 6000.0, lp: 1400.0, lp_slide: -3.0, decay: 0.06, vol: 0.6, ..VOICE },
        Voice { wave: Tri, freq: 190.0, slide: -3.0, decay: 0.09, vol: 0.8, ..VOICE },
    ];
    /// Pick on stone: bright hiss with a short high tick.
    pub static STONE_HIT: Sfx = &[
        Voice { wave: Noise, freq: 12000.0, hp: 1500.0, decay: 0.05, vol: 0.6, ..VOICE },
        Voice { wave: Square, freq: 900.0, duty: 0.3, slide: -2.0, lp: 3000.0, decay: 0.03, vol: 0.4, ..VOICE },
    ];
    /// Pick on metal: a click and a ringing two-tone clink.
    pub static METAL_HIT: Sfx = &[
        Voice { wave: Noise, freq: 12000.0, hp: 3000.0, decay: 0.03, vol: 0.4, ..VOICE },
        Voice { wave: Square, freq: 1760.0, lp: 5000.0, decay: 0.18, vol: 0.25, ..VOICE },
        Voice { wave: Square, freq: 2640.0, lp: 5000.0, decay: 0.12, vol: 0.15, ..VOICE },
    ];
    /// Something gives way: a longer crumbling rumble.
    pub static BREAK: Sfx = &[
        Voice { wave: Noise, freq: 8000.0, lp: 3000.0, lp_slide: -4.0, hold: 0.02, decay: 0.22, vol: 0.6, ..VOICE },
        Voice { wave: Tri, freq: 120.0, slide: -2.0, decay: 0.16, vol: 0.6, ..VOICE },
    ];
    /// Resources in hand: two rising notes.
    pub static PICKUP: Sfx = &[
        Voice { wave: Square, freq: 988.0, duty: 0.25, jump: (0.06, 1.335), lp: 6000.0, hold: 0.1, decay: 0.08, vol: 0.3, ..VOICE },
    ];
    /// Something goes up (or is repaired): a soft thump and a wooden tock.
    pub static BUILD: Sfx = &[
        Voice { wave: Tri, freq: 95.0, slide: -1.0, decay: 0.12, vol: 0.8, ..VOICE },
        Voice { wave: Noise, freq: 4000.0, lp: 1500.0, decay: 0.08, vol: 0.4, ..VOICE },
        Voice { wave: Square, freq: 660.0, duty: 0.3, lp: 2500.0, delay: 0.07, decay: 0.05, vol: 0.25, ..VOICE },
    ];
    /// Can't do that: a low falling buzz.
    pub static DENIED: Sfx = &[
        Voice { wave: Square, freq: 150.0, jump: (0.07, 0.75), lp: 1500.0, hold: 0.12, decay: 0.04, vol: 0.3, ..VOICE },
    ];
    /// A tool is made: a quick rising arpeggio.
    pub static CRAFT: Sfx = &[
        Voice { wave: Square, freq: 523.0, duty: 0.25, lp: 5000.0, hold: 0.05, decay: 0.1, vol: 0.25, ..VOICE },
        Voice { wave: Square, freq: 659.0, duty: 0.25, lp: 5000.0, delay: 0.06, hold: 0.05, decay: 0.1, vol: 0.25, ..VOICE },
        Voice { wave: Square, freq: 784.0, duty: 0.25, lp: 5000.0, delay: 0.12, hold: 0.05, decay: 0.1, vol: 0.25, ..VOICE },
        Voice { wave: Square, freq: 1047.0, duty: 0.25, lp: 5000.0, delay: 0.18, hold: 0.08, decay: 0.2, vol: 0.25, ..VOICE },
    ];
    /// Punching a zombie: a wet smack.
    pub static ZOMBIE_HIT: Sfx = &[
        Voice { wave: Noise, freq: 3000.0, lp: 2000.0, decay: 0.07, vol: 0.6, ..VOICE },
        Voice { wave: Saw, freq: 220.0, slide: -4.0, lp: 1500.0, decay: 0.1, vol: 0.5, ..VOICE },
    ];
    /// A zombie falls: a sagging, wobbling groan.
    pub static ZOMBIE_DIE: Sfx = &[
        Voice { wave: Saw, freq: 160.0, slide: -1.5, vib: (8.0, 0.06), lp: 900.0, attack: 0.02, hold: 0.15, decay: 0.35, vol: 0.6, ..VOICE },
        Voice { wave: Noise, freq: 2000.0, lp: 800.0, decay: 0.3, vol: 0.3, ..VOICE },
    ];
    /// You're bitten.
    pub static HURT: Sfx = &[
        Voice { wave: Square, freq: 440.0, slide: -5.0, lp: 3000.0, decay: 0.15, vol: 0.4, ..VOICE },
        Voice { wave: Noise, freq: 6000.0, hp: 800.0, decay: 0.05, vol: 0.5, ..VOICE },
    ];
    /// Catapult arm: a whoosh over a wooden knock.
    pub static CATAPULT_FIRE: Sfx = &[
        Voice { wave: Noise, freq: 3000.0, slide: -1.344, attack: 0.082, decay: 0.2, lp: 2500.0, lp_slide: -3.0, ..VOICE },
        Voice { wave: Tri, freq: 70.0, attack: 0.014, vol: 0.7, ..VOICE },
    ];
    pub static BOULDER_LAND: Sfx = &[
        Voice { wave: Noise, freq: 1083.0, hold: 0.113, decay: 0.3234, lp: 1800.0, lp_slide: -3.0, vol: 0.561, ..VOICE },
        Voice { wave: Tri, freq: 60.0, slide: -1.0, decay: 0.15, vol: 0.8, ..VOICE },
    ];
    /// Ballista string: a twang and the hiss of the bolt.
    pub static BALLISTA_FIRE: Sfx = &[
        Voice { freq: 300.0, slide: -1.0, duty: 0.2, vib: (30.0, 0.05), attack: 0.107, decay: 0.12, lp: 2000.0, vol: 0.35, ..VOICE },
        Voice { wave: Noise, freq: 9000.0, attack: 0.071, hp: 2000.0, vol: 0.3, ..VOICE },
    ];
    pub static BOLT_LAND: Sfx = &[
        Voice { wave: Noise, freq: 3628.0, decay: 0.05, lp: 2500.0, ..VOICE },
        Voice { wave: Tri, freq: 367.4, slide: -2.0, decay: 0.06, vol: 0.6, ..VOICE },
    ];
}

/// Every sound by name (checked by a test; for tools that preview sounds).
#[cfg_attr(not(test), allow(dead_code))]
pub const SOUNDS: &[(&str, Sfx)] = &[
    ("wood_hit", sfx::WOOD_HIT),
    ("stone_hit", sfx::STONE_HIT),
    ("metal_hit", sfx::METAL_HIT),
    ("break", sfx::BREAK),
    ("pickup", sfx::PICKUP),
    ("build", sfx::BUILD),
    ("denied", sfx::DENIED),
    ("craft", sfx::CRAFT),
    ("zombie_hit", sfx::ZOMBIE_HIT),
    ("zombie_die", sfx::ZOMBIE_DIE),
    ("hurt", sfx::HURT),
    ("catapult_fire", sfx::CATAPULT_FIRE),
    ("boulder_land", sfx::BOULDER_LAND),
    ("ballista_fire", sfx::BALLISTA_FIRE),
    ("bolt_land", sfx::BOLT_LAND),
];
