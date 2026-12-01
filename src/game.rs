//! Game rules: player, punching, building, day/night and zombies.
//! What exists (tiles, resources, build items) lives in content.rs.
use crate::audio::{self, Sfx, Song};
use crate::content::{
    sfx, affordable, ADAMANT_BALLISTA, BALLISTA, COBALT_BALLISTA, GOLD_BALLISTA, IRON_BALLISTA, SILVER_BALLISTA, buildable, lines, tile, Look, Recipe, Res, Tile, TileDef, Tool, ToolDef, CATEGORIES, GRASS, RECIPES, RESOURCES, RES_COUNT,
    TOOLS, TOOL_KINDS,
};
use crate::gfx::{rgb, Canvas, H, W};
use crate::input::Input;
use crate::save::Store;
use crate::settings::{key_name, Action, Keys, Settings, ACTIONS, K_E, K_ESC, K_Q, MAX_VOL};
use crate::sprites as spr;
use crate::world::{hash, tier_at, World};

// Fixed keys (Linux key codes). Everything else is bound in settings.rs (`Game::keys`).
const NUM1: u16 = 2; // KEY_1..KEY_9 = 2..10
/// Shoulders on a handheld: previous / next build line. KEY_PAGEUP / KEY_PAGEDOWN.
const LINE_PREV: u16 = 104;
const LINE_NEXT: u16 = 109;
/// Face button X: cycle the selected line's tier. KEY_F.
const TIER_KEY: u16 = 33;
// Inside the build menu Q/E, and the shoulders, switch category tabs
// (so `keys.ok`/`keys.close` leave them out).
const TAB_PREV: &[u16] = &[K_Q, LINE_PREV];
const TAB_NEXT: &[u16] = &[K_E, LINE_NEXT];

fn pad() -> bool {
    crate::input::handheld()
}

// One day is 190 s at 30 ticks/s.
pub const DAY_LEN: u64 = 5700;
const DUSK: u64 = 2700; // light starts fading
const NIGHT: u64 = 3150; // fully dark
const DAWN: u64 = 5400; // light returns
const SPAWN_START: u64 = 2925; // zombies rise halfway through dusk
const NIGHT_AMBIENT: i32 = 56;
/// Every SWARM_EVERY-th night is a swarm: SWARM_MULT times the zombies, plus SWARM_EXTRA.
const SWARM_EVERY: u64 = 10;
const SWARM_MULT: u64 = 3;
const SWARM_EXTRA: u64 = 4;
const SWARM_C: u16 = rgb(230, 70, 60);
/// Brutes join swarms from danger tier BRUTE_TIER: one, and one more every BRUTE_TIER_STEP tiers
/// beyond it, up to BRUTE_MAX. They walk at BRUTE_SPEED times a zombie's pace, and their health
/// is what BRUTE_BALLISTAE ballistae deal to one walking straight at them (`brute_hp`), of the
/// kind a player that far out should have by now (BRUTE_SIZED_BY).
const BRUTE_TIER: u64 = 2;
const BRUTE_TIER_STEP: u64 = 2;
const BRUTE_MAX: u64 = 4;
const BRUTE_SPEED: f32 = 0.5;
const BRUTE_BALLISTAE: i32 = 2;
/// The ballista brutes are sized against at danger tiers 2, 3, 4...: each metal's ballista one
/// tier after its ore starts turning up (iron ore from tier 2, so iron ballistae from tier 3).
/// Tier 1 uses the first entry; past the last, the last.
const BRUTE_SIZED_BY: [Tile; 6] = [BALLISTA, IRON_BALLISTA, SILVER_BALLISTA, GOLD_BALLISTA, COBALT_BALLISTA, ADAMANT_BALLISTA];
/// Past the last ballista's tier, brutes gain this many percent more health per tier, up to
/// BRUTE_GROWTH_CAP (where zombies stop getting faster).
const BRUTE_GROWTH: u64 = 20;
const BRUTE_GROWTH_CAP: u64 = 10;
/// Hearts a bite takes, and ticks between claws at a wall (a zombie's are 1 and ZOMBIE_CLAW).
const BRUTE_BITE: i32 = 2;
const BRUTE_CLAW: u16 = 20;
const ZOMBIE_CLAW: u16 = 45;

const MAX_HP: i32 = 10;
const PLAYER_SPEED: f32 = 0.9;
const HALF: f32 = 3.0; // entity collision box half-size (art pixels)
/// Build menu grid: cells of MENU_CELL px, MENU_COLS x MENU_ROWS visible, scrolling by row to
/// keep the selected tier in view (`menu_scroll`).
const MENU_COLS: usize = 8;
/// Target marker and label colours for repairs (green) and upgrades (gold).
const REPAIR_C: u16 = rgb(140, 230, 120);
const UPGRADE_C: u16 = rgb(255, 220, 90);
const MENU_ROWS: usize = 3;
const MENU_CELL: i32 = 19;
/// Autosave interval (the game also saves on quit).
const SAVE_EVERY: u64 = 600;

/// Zombies path-find on a flow field this many tiles around the player.
const FLOW_R: i32 = 24;
const FLOW_N: usize = (2 * FLOW_R + 1) as usize;
/// Path cost of a tile zombies must break through (vs 1 for open ground).
const BREAK_COST: u16 = 10;

/// Zombies never rise within this many art pixels (8 per tile) of a light such as a torch.
const LIGHT_SAFE: f32 = 64.0;

const DIRS: [(i32, i32); 4] = [(0, 1), (0, -1), (-1, 0), (1, 0)]; // down, up, left, right

struct Zombie {
    x: f32,
    y: f32,
    hp: i32,
    flash: u8,
    cooldown: u16,
    stuck: u16,
    wander: (f32, f32, u16),
    left: bool,
    /// A swarm-night boss: bigger, slower, much tougher (see `brute_hp`).
    brute: bool,
}

impl Zombie {
    fn new(x: f32, y: f32, hp: i32, brute: bool) -> Zombie {
        Zombie { x, y, hp, flash: 0, cooldown: 0, stuck: 0, wander: (0.0, 0.0, 0), left: false, brute }
    }
    fn speed(&self) -> f32 {
        zombie_speed(self.x, self.y) * if self.brute { BRUTE_SPEED } else { 1.0 }
    }
}

/// Runtime state of a turret tile (the spec lives in content.rs).
struct TurretState {
    tx: i32,
    ty: i32,
    cooldown: u16,
    fired: u16,
}

/// A shot travelling along the ground from (x0, y0) to (x1, y1). Lobbed shots (`arc`) rise and
/// fall, passing over walls; flat ones fly at tower height and stop on anything that blocks
/// zombies.
struct Projectile {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    t: u16,
    dur: u16,
    damage: i32,
    splash: f32,
    arc: bool,
    /// Sound when it lands.
    land: Sfx,
    /// The tile it was fired from (a flat shot doesn't hit its own tower).
    from: (i32, i32),
}

impl Projectile {
    /// Ground position and height above it.
    fn pos(&self) -> (f32, f32, f32) {
        let f = self.t as f32 / self.dur as f32;
        let x = self.x0 + (self.x1 - self.x0) * f;
        let y = self.y0 + (self.y1 - self.y0) * f;
        let z = if self.arc { (1.0 - f) * 10.0 + 72.0 * f * (1.0 - f) } else { 8.0 };
        (x, y, z)
    }
}

/// First point on the segment (sampled every 2 px) inside a tile that blocks zombies, ignoring
/// the `skip` tile. None means the line is clear.
fn first_blocked(w: &World, (x0, y0): (f32, f32), (x1, y1): (f32, f32), skip: (i32, i32)) -> Option<(f32, f32)> {
    let steps = (((x1 - x0).abs().max((y1 - y0).abs())) / 2.0).ceil().max(1.0) as i32;
    (1..=steps).map(|i| i as f32 / steps as f32).map(|f| (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f)).find(|&(x, y)| {
        let t = (tile_of(x), tile_of(y));
        t != skip && w.blocks(t.0, t.1, true)
    })
}

/// What pressing B at the target tile would do.
enum Plan {
    /// Mend the damaged building there (`id` is the thing being mended) for `cost`.
    Repair { id: Tile, cost: Vec<(Res, u32)> },
    /// Replace the building there with RECIPES[`to`] for `cost` (the difference in price).
    Upgrade { to: usize, cost: Vec<(Res, u32)> },
    /// Build the selected item.
    Build,
    /// The selected item doesn't fit there, or is still locked.
    Nothing,
}

/// The start menu, which is also the pause menu.
struct PauseMenu {
    /// Shown at launch (title screen) rather than mid-game.
    title: bool,
    sel: usize,
    /// "New world" was picked once; picking it again deletes this world.
    confirm: bool,
    /// The settings page, when open over this menu.
    settings: Option<SettingsPage>,
}

const PAUSE_ITEMS: usize = 4; // play/continue/resume, new world, settings, quit

struct SettingsPage {
    sel: usize,
    /// First row shown (the list scrolls).
    top: usize,
    /// Waiting for the key to bind to the selected action.
    waiting: bool,
    note: (String, u16),
}

/// Settings rows: sound and music volume, one per action, then reset and back.
const SET_ROWS: usize = 2 + ACTIONS.len() + 2;
const SET_VISIBLE: usize = 8;

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    c: u16,
}

pub struct Game {
    pub tick: u64,
    world: World,
    rng: u32,
    x: f32,
    y: f32,
    face: usize,
    walking: bool,
    turn: u8,
    hp: i32,
    pub inv: [u32; RES_COUNT],
    selected: usize,
    menu: bool,
    hurt: u8,
    punch: u8,
    regen: u16,
    zombies: Vec<Zombie>,
    particles: Vec<Particle>,
    turrets: Vec<TurretState>,
    projectiles: Vec<Projectile>,
    ammo_warn: u16,
    /// Path distance to the player per tile in a window around them (u16::MAX = unreachable).
    flow: Vec<u16>,
    flow_origin: (i32, i32),
    /// Last targeted tile and when it became the target (range rings show briefly).
    aim: ((i32, i32), u64),
    spawn_night: u64,
    spawned: u32,
    nights: u32,
    kills: u32,
    banner: (String, u16),
    note: (String, u16),
    dead: Option<u16>,
    pause: Option<PauseMenu>,
    esc: u16,
    /// Respawn point set by building a bed (a tile with `spawn`); None = the world spawn.
    bed: Option<(i32, i32)>,
    /// Light-giving tiles (torches) in resident chunks.
    lights: Vec<(i32, i32)>,
    /// Best tier owned of each tool line (0 = none).
    tools: [u8; TOOL_KINDS],
    /// Toolbench screen, when open: the selected TOOLS entry.
    bench: Option<usize>,
    /// Sounds to play this tick, with their volume (main.rs hands them to audio.rs).
    pub sounds: Vec<(Sfx, f32)>,
    /// Volumes and key bindings (saved on their own, not with the world).
    pub settings: Settings,
    /// The keys for each action, from `settings`.
    keys: Keys,
}

fn tile_of(v: f32) -> i32 {
    (v / 8.0).floor() as i32
}

fn box_free(w: &World, x: f32, y: f32, zombie: bool) -> bool {
    let (l, r) = (tile_of(x - HALF), tile_of(x + HALF - 0.01));
    let (t, b) = (tile_of(y - HALF), tile_of(y + HALF - 0.01));
    !(w.blocks(l, t, zombie) || w.blocks(r, t, zombie) || w.blocks(l, b, zombie) || w.blocks(r, b, zombie))
}

/// Axis-separated move; returns which axes were blocked.
fn slide(w: &World, x: &mut f32, y: &mut f32, dx: f32, dy: f32, zombie: bool) -> (bool, bool) {
    let bx = dx != 0.0 && !box_free(w, *x + dx, *y, zombie);
    if dx != 0.0 && !bx {
        *x += dx;
    }
    let by = dy != 0.0 && !box_free(w, *x, *y + dy, zombie);
    if dy != 0.0 && !by {
        *y += dy;
    }
    (bx, by)
}

fn overlaps_tile(x: f32, y: f32, tx: i32, ty: i32) -> bool {
    let (l, t) = (tx as f32 * 8.0, ty as f32 * 8.0);
    x + HALF > l && x - HALF < l + 8.0 && y + HALF > t && y - HALF < t + 8.0
}

/// Danger tier at a point in art pixels: 1 around spawn, rising with distance (world::TIER_TILES).
/// Difficulty depends on where you are, not how long you've played, so home stays safe.
fn tier(x: f32, y: f32) -> u64 {
    tier_at(x / 8.0, y / 8.0)
}

/// Zombies are faster in more dangerous ground.
fn zombie_speed(x: f32, y: f32) -> f32 {
    0.30 + 0.02 * tier(x, y).min(10) as f32
}

/// The ballista a brute at danger tier `t` is sized against (see BRUTE_SIZED_BY).
fn brute_ballista(t: u64) -> Tile {
    BRUTE_SIZED_BY[(t.saturating_sub(2) as usize).min(BRUTE_SIZED_BY.len() - 1)]
}

/// A brute's health at danger tier `t`: the damage BRUTE_BALLISTAE of that tier's ballistae land
/// on it while it walks head-on from the edge of their range to touching them (when it starts
/// clawing), if they shoot at nothing else. So that many barely kill it in time, and fewer don't.
/// Beyond the best ballista's tier it keeps growing by BRUTE_GROWTH percent a tier.
fn brute_hp(t: u64) -> i32 {
    let spec = tile(brute_ballista(t)).turret.as_ref().expect("brutes are sized by a turret");
    let speed = (0.30 + 0.02 * t.min(10) as f32) * BRUTE_SPEED;
    // From range to touching: the brute's box edge meets the ballista's tile edge.
    let approach_ticks = ((spec.range - 4.0 - HALF) / speed) as i32;
    // Fires the tick it comes in range, then every reload + 1 ticks (the cooldown counts down to
    // 0 and fires on the next tick); counts only shots that land in time.
    let shots = (approach_ticks - spec.flight as i32).max(0) / (spec.reload as i32 + 1) + 1;
    let last = BRUTE_SIZED_BY.len() as u64 + 1; // the tier the last ballista is expected at
    let growth = 100 + BRUTE_GROWTH * t.min(BRUTE_GROWTH_CAP).saturating_sub(last);
    (BRUTE_BALLISTAE * shots * spec.damage) * growth as i32 / 100
}

/// How many brutes a swarm brings at danger tier `t`.
fn brutes_at(t: u64) -> u64 {
    if t < BRUTE_TIER { 0 } else { (1 + (t - BRUTE_TIER) / BRUTE_TIER_STEP).min(BRUTE_MAX) }
}

fn tile_center(tx: i32, ty: i32) -> (f32, f32) {
    (tx as f32 * 8.0 + 4.0, ty as f32 * 8.0 + 4.0)
}

impl Game {
    /// A fresh world.
    pub fn new(seed: u32, store: Option<Store>) -> Game {
        let seed = seed.max(1);
        let mut g = Game {
            tick: 0,
            world: World::new(seed, store),
            rng: seed,
            x: 4.0,
            y: 4.0,
            face: 0,
            walking: false,
            turn: 0,
            hp: MAX_HP,
            inv: [0; RES_COUNT],
            selected: 0,
            menu: false,
            hurt: 0,
            punch: 0,
            regen: 0,
            zombies: Vec::new(),
            particles: Vec::new(),
            turrets: Vec::new(),
            projectiles: Vec::new(),
            ammo_warn: 0,
            flow: vec![u16::MAX; FLOW_N * FLOW_N],
            flow_origin: (0, 0),
            aim: ((0, 0), 0),
            spawn_night: 0,
            spawned: 0,
            nights: 0,
            kills: 0,
            banner: ("DAY 1".into(), 90),
            note: (String::new(), 0),
            dead: None,
            pause: None,
            esc: 0,
            bed: None,
            lights: Vec::new(),
            tools: [0; TOOL_KINDS],
            bench: None,
            sounds: Vec::new(),
            keys: Keys::new(&Settings::default()),
            settings: Settings::default(),
        };
        g.maintain();
        g
    }

    /// Continue the world saved in `store`, or start a new one with `seed`.
    pub fn open(store: Option<Store>, seed: u32) -> Game {
        let Some(m) = store.as_ref().and_then(|s| s.read_meta()) else {
            let mut g = Game::new(seed, store);
            g.save();
            g.pause = Some(PauseMenu { title: true, sel: 0, confirm: false, settings: None });
            return g;
        };
        let mut g = Game::new(m.one("seed").unwrap_or(seed), store);
        g.tick = m.one("tick").unwrap_or(0);
        if let [x, y, hp, face, ..] = m.get::<f32>("player")[..] {
            (g.x, g.y, g.hp, g.face) = (x, y, (hp as i32).min(MAX_HP), (face as usize).min(3));
        }
        if g.hp <= 0 {
            g.dead = Some(45); // quit on the death screen: back to it
        }
        for (slot, n) in g.inv.iter_mut().zip(m.get("inv")) {
            *slot = n;
        }
        g.selected = m.one::<usize>("selected").unwrap_or(0).min(RECIPES.len() - 1);
        if let [n, k, ..] = m.get("stats")[..] {
            (g.nights, g.kills) = (n, k);
        }
        if let [night, n, ..] = m.get("night")[..] {
            (g.spawn_night, g.spawned) = (night, n as u32);
        }
        for (slot, t) in g.tools.iter_mut().zip(m.get("tools")) {
            *slot = t;
        }
        if let [x, y, ..] = m.get("bed")[..] {
            g.bed = Some((x, y));
        }
        for z in m.get::<f32>("zombies").chunks_exact(3) {
            g.zombies.push(Zombie::new(z[0], z[1], z[2] as i32, false));
        }
        for z in m.get::<f32>("brutes").chunks_exact(3) {
            g.zombies.push(Zombie::new(z[0], z[1], z[2] as i32, true));
        }
        g.banner = (g.clock_label(), 90);
        g.maintain();
        g.pause = Some(PauseMenu { title: true, sel: 0, confirm: false, settings: None });
        g
    }

    /// Write changed chunks and the player/world state. False if there's no save or it failed.
    pub fn save(&mut self) -> bool {
        let chunks_ok = self.world.flush();
        let inv: Vec<String> = self.inv.iter().map(|n| n.to_string()).collect();
        let list = |brute: bool| -> Vec<String> {
            self.zombies.iter().filter(|z| z.brute == brute).map(|z| format!("{:.1} {:.1} {}", z.x, z.y, z.hp)).collect()
        };
        let (zombies, brutes) = (list(false), list(true));
        let meta = format!(
            "seed {}\ntick {}\nplayer {:.2} {:.2} {} {}\ninv {}\nselected {}\nstats {} {}\nnight {} {}\nzombies {}\nbrutes {}\n",
            self.world.seed, self.tick, self.x, self.y, self.hp, self.face, inv.join(" "), self.selected,
            self.nights, self.kills, self.spawn_night, self.spawned, zombies.join(" "), brutes.join(" "),
        );
        let tools: Vec<String> = self.tools.iter().map(|t| t.to_string()).collect();
        let meta = format!("{meta}tools {}\n", tools.join(" "));
        let meta = match self.bed {
            Some((x, y)) => format!("{meta}bed {x} {y}\n"),
            None => meta,
        };
        let meta_ok = self.world.store().as_ref().is_some_and(|s| s.write_meta(&meta).is_ok());
        chunks_ok && meta_ok
    }

    /// Page chunks in and out around the player and pick up turrets and lights in newly loaded
    /// ones.
    fn maintain(&mut self) {
        self.world.maintain(tile_of(self.x), tile_of(self.y));
        self.lights = self.world.find(|t| tile(t).light > 0);
        for (tx, ty) in self.world.find(|t| tile(t).turret.is_some()) {
            if !self.turrets.iter().any(|s| s.tx == tx && s.ty == ty) {
                self.turrets.push(TurretState { tx, ty, cooldown: 30, fired: 0 });
            }
        }
    }

    /// Back at your bed (or the world spawn) with full health; the world and your stuff stay.
    fn respawn(&mut self) {
        let bed = self.bed.filter(|&(x, y)| tile(self.world.get(x, y)).spawn);
        let (ox, oy) = bed.unwrap_or((0, 0));
        let (tx, ty) = (0..12)
            .flat_map(|r: i32| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| (ox + x, oy + y))))
            .find(|&(x, y)| !self.world.blocks(x, y, false))
            .unwrap_or((ox, oy));
        (self.x, self.y) = tile_center(tx, ty);
        self.hp = MAX_HP;
        self.hurt = 60;
        self.dead = None;
        self.zombies.clear();
        self.projectiles.clear();
        (self.nights, self.kills) = (0, 0);
        self.banner = (if bed.is_some() { "RESPAWNED AT BED" } else { "RESPAWNED" }.into(), 60);
        if self.bed.is_some() && bed.is_none() {
            self.bed = None;
            self.say("YOUR BED IS GONE".into(), 90);
        }
        self.maintain();
        self.save();
    }

    /// Delete the save and start over with a new seed.
    fn new_world(&mut self) {
        let mut store = self.world.take_store();
        if let Some(s) = &mut store {
            s.wipe();
        }
        let seed = self.rand();
        let settings = std::mem::take(&mut self.settings);
        *self = Game::new(seed, store);
        self.set_settings(settings);
        self.save();
    }

    pub fn set_settings(&mut self, s: Settings) {
        self.keys = Keys::new(&s);
        self.settings = s;
    }

    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }
    fn randf(&mut self) -> f32 {
        (self.rand() & 0xFFFF) as f32 / 65535.0
    }

    fn day(&self) -> u64 {
        self.tick / DAY_LEN + 1
    }
    fn phase(&self) -> u64 {
        self.tick % DAY_LEN
    }
    /// The night of `day()` is a swarm.
    fn swarm(&self) -> bool {
        self.day() % SWARM_EVERY == 0
    }
    fn is_night(&self) -> bool {
        (SPAWN_START..DAWN).contains(&self.phase())
    }
    /// The HUD's heads-up during the daylight before a swarm: the day before it, and the day
    /// whose night it falls on. None at night (the clock already says SWARM) and other days.
    fn swarm_warning(&self) -> Option<(&'static str, u16)> {
        if self.is_night() {
            return None;
        }
        // After dawn the cycle's counter hasn't ticked over yet, but the next night is tomorrow's.
        let next_night = self.day() + (self.phase() >= DAWN) as u64;
        match next_night % SWARM_EVERY {
            0 => Some(("SWARM TONIGHT", SWARM_C)),
            d if d == SWARM_EVERY - 1 => Some(("SWARM TOMORROW", rgb(240, 150, 70))),
            _ => None,
        }
    }
    /// "DAY n", "NIGHT n" or "SWARM n", as the HUD clock and banners show it.
    fn clock_label(&self) -> String {
        let what = match (self.is_night(), self.swarm()) {
            (false, _) => "DAY",
            (true, false) => "NIGHT",
            (true, true) => "SWARM",
        };
        format!("{what} {}", self.day())
    }
    fn ambient(&self) -> i32 {
        let p = self.phase() as i32;
        let lerp = |a: i32, b: i32, t: i32, len: i32| a + (b - a) * t / len;
        match self.phase() {
            p2 if p2 < DUSK => 256,
            p2 if p2 < NIGHT => lerp(256, NIGHT_AMBIENT, p - DUSK as i32, (NIGHT - DUSK) as i32),
            p2 if p2 < DAWN => NIGHT_AMBIENT,
            _ => lerp(NIGHT_AMBIENT, 256, p - DAWN as i32, (DAY_LEN - DAWN) as i32),
        }
    }

    fn target(&self) -> (i32, i32) {
        let (dx, dy) = DIRS[self.face];
        (tile_of(self.x) + dx, tile_of(self.y) + dy)
    }

    fn say(&mut self, msg: String, ticks: u16) {
        self.note = (msg, ticks);
    }

    /// The song that should be playing: the title music on the title screen, else none.
    pub fn music(&self) -> Option<&'static Song> {
        self.pause.as_ref().filter(|m| m.title).map(|_| crate::content::TITLE_MUSIC)
    }

    /// Queue a sound for this tick; the same sound twice in one tick plays once.
    fn sound(&mut self, s: Sfx, gain: f32) {
        if gain <= 0.0 {
            return;
        }
        match self.sounds.iter_mut().find(|q| audio::same(q.0, s)) {
            Some(q) => q.1 = q.1.max(gain),
            None => self.sounds.push((s, gain)),
        }
    }

    /// A sound from a spot in the world: full volume near the player, silent well off screen.
    fn sound_at(&mut self, s: Sfx, x: f32, y: f32) {
        let d = ((x - self.x).powi(2) + (y - self.y).powi(2)).sqrt();
        self.sound(s, (1.0 - (d - 48.0) / 96.0).clamp(0.0, 1.0));
    }

    fn burst(&mut self, x: f32, y: f32, n: usize, c: u16) {
        for _ in 0..n {
            let (vx, vy) = (self.randf() * 2.0 - 1.0, self.randf() * -1.5 - 0.2);
            let life = 8 + (self.rand() % 10) as u8;
            self.particles.push(Particle { x, y, vx, vy, life, c });
        }
    }

    /// Damage a tile; the player collects its drops when it breaks.
    /// Damage what stands on a tile or, if nothing does and the player is punching, the floor.
    fn damage_tile(&mut self, tx: i32, ty: i32, by_player: bool) {
        let on_top = self.world.get(tx, ty);
        let floor = on_top == GRASS && by_player && self.world.ground(tx, ty) != GRASS;
        let id = if floor { self.world.ground(tx, ty) } else { on_top };
        let def = tile(id);
        if def.hp == 0 {
            return;
        }
        // Some things (ore) need at least a certain tool to break at all.
        if let (true, Some(kind)) = (by_player && def.min_tier > 0, def.tool) {
            if self.tools[kind as usize] < def.min_tier {
                let need = TOOLS.iter().find(|t| t.kind == kind && t.tier == def.min_tier).map_or("", |t| t.name);
                self.say(format!("{} NEEDS {} {}", def.name, a_or_an(need), need), 60);
                self.sound(sfx::DENIED, 1.0);
                let (cx, cy) = tile_center(tx, ty);
                self.burst(cx, cy, 2, rgb(170, 170, 190));
                return;
            }
        }
        let tool = if by_player { self.tool_for(def) } else { None };
        let speed = tool.map_or(1, |t| t.speed);
        let amount = if by_player { def.hp.div_ceil(def.punches.max(1)).saturating_mul(speed) } else { 1 };
        let (cx, cy) = tile_center(tx, ty);
        self.sound_at(def.sound, cx, cy);
        if self.world.hit(tx, ty, amount) >= def.hp {
            self.sound_at(sfx::BREAK, cx, cy);
            if floor {
                self.world.set_ground(tx, ty, GRASS);
            } else {
                self.world.set(tx, ty, GRASS);
            }
            if def.light > 0 {
                self.lights.retain(|&l| l != (tx, ty));
            }
            if self.bed == Some((tx, ty)) {
                self.bed = None;
                self.say(if by_player { "SPAWN POINT RESET" } else { "ZOMBIES BROKE YOUR BED!" }.into(), 90);
            }
            if by_player {
                // Tools only add to what grows in the world, never to refunds from your buildings.
                let bonus = tool.filter(|_| !buildable(id)).map_or(0, |t| t.bonus);
                for &(r, n) in def.drops {
                    self.inv[r as usize] += n + bonus;
                }
                if !def.drops.is_empty() {
                    self.sound(sfx::PICKUP, 1.0);
                }
            }
            self.burst(cx, cy, 12, def.debris);
        } else {
            self.burst(cx, cy, if by_player { 4 } else { 2 }, def.debris);
        }
    }

    /// Advance one tick. Returns false when the player quits.
    pub fn update(&mut self, inp: &Input) -> bool {
        if inp.held(&[K_ESC]) {
            self.esc += 1;
            if self.esc >= 20 {
                return false;
            }
        } else {
            self.esc = 0;
        }
        if self.pause.is_some() {
            return self.update_pause(inp);
        }
        if let Some(t) = &mut self.dead {
            *t = t.saturating_add(1);
            if *t > 45 && inp.pressed(&self.keys.punch) {
                self.respawn();
            }
            self.update_particles();
            return true;
        }
        if self.bench.is_some() {
            self.update_bench(inp);
            self.note.1 = self.note.1.saturating_sub(1);
            return true;
        }
        for (k, line) in lines().iter().enumerate().take(9) {
            if inp.pressed(&[NUM1 + k as u16]) {
                self.select_line(line);
            }
        }
        if self.menu {
            self.update_menu(inp);
            return true;
        }
        // Shoulders step through build lines; X cycles the tier the number keys cycle.
        if inp.pressed(&[LINE_PREV]) {
            self.shift_line(-1);
        }
        if inp.pressed(&[LINE_NEXT]) {
            self.shift_line(1);
        }
        if inp.pressed(&[TIER_KEY]) {
            if let Some(line) = lines().into_iter().find(|l| l.contains(&self.selected)) {
                self.select_line(&line);
            }
        }
        if inp.pressed(&self.keys.menu) {
            self.menu = true;
            return true;
        }
        if inp.pressed(&self.keys.pause) {
            self.pause = Some(PauseMenu { title: false, sel: 0, confirm: false, settings: None });
            self.save();
            return true;
        }
        self.tick += 1;
        let phase = self.phase();
        if phase == 0 {
            let tonight = if self.swarm() { " - SWARM TONIGHT" } else { "" };
            self.banner = (format!("DAY {}{tonight}", self.day()), if self.swarm() { 150 } else { 90 });
        } else if phase == SPAWN_START {
            self.banner = (self.clock_label(), 90);
        } else if phase == DAWN {
            self.nights += 1;
        }
        self.banner.1 = self.banner.1.saturating_sub(1);
        self.note.1 = self.note.1.saturating_sub(1);

        self.update_player(inp);
        self.spawn_zombies();
        self.update_zombies();
        self.update_turrets();
        self.update_projectiles();
        self.update_particles();
        if self.tick % 30 == 0 {
            self.maintain();
        }
        if self.tick % SAVE_EVERY == 0 && !self.save() && self.world.store().is_some() {
            self.say("SAVE FAILED".into(), 90);
        }
        if self.hp <= 0 {
            self.dead = Some(0);
            self.burst(self.x, self.y, 14, rgb(200, 30, 40));
        }
        true
    }

    /// Start/pause menu. Returns false on Quit.
    fn update_pause(&mut self, inp: &Input) -> bool {
        if self.pause.as_ref().is_some_and(|m| m.settings.is_some()) {
            self.update_settings(inp);
            return true;
        }
        let Some(m) = &mut self.pause else { return true };
        if inp.pressed(&self.keys.up) {
            (m.sel, m.confirm) = ((m.sel + PAUSE_ITEMS - 1) % PAUSE_ITEMS, false);
        }
        if inp.pressed(&self.keys.down) {
            (m.sel, m.confirm) = ((m.sel + 1) % PAUSE_ITEMS, false);
        }
        if !m.title && inp.pressed(&self.keys.pause) {
            self.pause = None;
            return true;
        }
        if !(inp.pressed(&self.keys.punch) || inp.pressed(&self.keys.build)) {
            return true;
        }
        match m.sel {
            0 => self.pause = None,
            1 if !m.confirm => m.confirm = true,
            1 => self.new_world(), // leaves the menu closed
            2 => m.settings = Some(SettingsPage { sel: 0, top: 0, waiting: false, note: (String::new(), 0) }),
            _ => return false,
        }
        true
    }

    /// The settings page: volumes with left/right, rebinding with OK then the new key.
    fn update_settings(&mut self, inp: &Input) {
        let Some(p) = self.pause.as_mut().and_then(|m| m.settings.as_mut()) else { return };
        p.note.1 = p.note.1.saturating_sub(1);
        let mut beep = false;
        if p.waiting {
            let Some(k) = inp.first_pressed() else { return };
            p.waiting = false;
            if k == K_ESC {
                return;
            }
            let a = ACTIONS[p.sel - 2].action;
            if self.settings.bind(a, k) {
                self.keys = Keys::new(&self.settings);
                p.note = (format!("{} IS NOW {}", ACTIONS[p.sel - 2].name, key_name(k)), 60);
            } else {
                p.note = (format!("{} IS RESERVED", key_name(k)), 60);
            }
            return;
        }
        if inp.pressed(&self.keys.up) {
            p.sel = (p.sel + SET_ROWS - 1) % SET_ROWS;
        }
        if inp.pressed(&self.keys.down) {
            p.sel = (p.sel + 1) % SET_ROWS;
        }
        p.top = p.top.min(p.sel).max((p.sel + 1).saturating_sub(SET_VISIBLE));
        let step = inp.pressed(&self.keys.right) as i32 - inp.pressed(&self.keys.left) as i32;
        let ok = inp.pressed(&self.keys.ok);
        let mut close = inp.pressed(&self.keys.pause);
        match p.sel {
            0 | 1 => {
                let v = if p.sel == 0 { &mut self.settings.sound } else { &mut self.settings.music };
                let nv = (*v as i32 + step).clamp(0, MAX_VOL as i32) as u8;
                beep = p.sel == 0 && nv != *v;
                *v = nv;
            }
            r if r < 2 + ACTIONS.len() => p.waiting = ok,
            r if r == SET_ROWS - 2 => {
                if ok {
                    self.settings.reset_keys();
                    self.keys = Keys::new(&self.settings);
                    p.note = ("CONTROLS RESET".into(), 60);
                }
            }
            _ => close |= ok,
        }
        if close {
            if let Some(m) = &mut self.pause {
                m.settings = None;
            }
            if self.settings.save().is_err() {
                self.say("SETTINGS NOT SAVED".into(), 90);
            }
        }
        if beep {
            self.sound(sfx::PICKUP, 1.0);
        }
    }

    /// Indices into RECIPES in the selected item's category, in menu order.
    /// The build lines in the selected item's category (the menu's columns), and where the
    /// selection is among them: (lines, column, row).
    fn menu_items(&self) -> (Vec<Vec<usize>>, usize, usize) {
        let cat = RECIPES[self.selected].cat;
        let cols: Vec<Vec<usize>> = lines().into_iter().filter(|l| RECIPES[l[0]].cat == cat).collect();
        for (c, l) in cols.iter().enumerate() {
            if let Some(r) = l.iter().position(|&i| i == self.selected) {
                return (cols, c, r);
            }
        }
        (cols, 0, 0)
    }

    /// A number key: select that line's base item, or if it's already selected, its next tier
    /// you've unlocked (wrapping back to the base).
    fn select_line(&mut self, line: &[usize]) {
        let next = match line.iter().position(|&i| i == self.selected) {
            Some(p) => (1..=line.len()).map(|k| line[(p + k) % line.len()]).find(|&i| self.unlocked(&RECIPES[i])),
            None => None,
        };
        self.selected = next.unwrap_or(line[0]);
        self.menu = false;
        self.aim.1 = self.tick;
        self.say(format!("{} SELECTED", RECIPES[self.selected].name()), 45);
    }

    /// Move to the neighbouring build line, keeping the same tier row when that tier is unlocked.
    fn shift_line(&mut self, dir: i32) {
        let all = lines();
        let n = all.len() as i32;
        if n == 0 {
            return;
        }
        let cur = all.iter().position(|l| l.contains(&self.selected)).unwrap_or(0);
        let row = all[cur].iter().position(|&i| i == self.selected).unwrap_or(0);
        let line_i = (cur as i32 + dir).rem_euclid(n) as usize;
        let line = &all[line_i];
        let pick = line.iter().copied().take(row + 1).rev().find(|&i| self.unlocked(&RECIPES[i]))
            .or_else(|| line.iter().copied().find(|&i| self.unlocked(&RECIPES[i])))
            .unwrap_or(line[0]);
        self.selected = pick;
        self.menu = false;
        self.aim.1 = self.tick;
        self.say(format!("{} SELECTED", RECIPES[self.selected].name()), 45);
    }

    /// The build menu pauses the game while it's open. Q/E (L/R on a handheld) switch category
    /// tabs; arrows move around that category's grid.
    fn update_menu(&mut self, inp: &Input) {
        let tabs = CATEGORIES.len();
        let step = (inp.pressed(TAB_NEXT) as usize) + (inp.pressed(TAB_PREV) as usize) * (tabs - 1);
        if step % tabs != 0 {
            // Next category that has something in it; select its first item.
            let mut c = RECIPES[self.selected].cat as usize;
            for _ in 0..tabs {
                c = (c + step) % tabs;
                if let Some(i) = RECIPES.iter().position(|r| r.cat as usize == c) {
                    self.selected = i;
                    break;
                }
            }
        }
        // Left/right across lines, up/down through a line's tiers (staying on the same tier row
        // when moving sideways, where the next line goes that high).
        let (cols, mut c, mut r) = self.menu_items();
        let n = cols.len();
        if inp.pressed(&self.keys.left) {
            c = (c + n - 1) % n;
        }
        if inp.pressed(&self.keys.right) {
            c = (c + 1) % n;
        }
        if inp.pressed(&self.keys.up) {
            r = r.saturating_sub(1);
        }
        if inp.pressed(&self.keys.down) {
            r += 1;
        }
        self.selected = cols[c][r.min(cols[c].len() - 1)];
        if inp.pressed(&self.keys.ok) || inp.pressed(&self.keys.close) {
            self.menu = false;
            self.aim.1 = self.tick;
        }
    }

    fn update_player(&mut self, inp: &Input) {
        let mut dx = 0.0;
        let mut dy = 0.0;
        if inp.held(&self.keys.left) {
            dx -= 1.0;
        }
        if inp.held(&self.keys.right) {
            dx += 1.0;
        }
        if inp.held(&self.keys.up) {
            dy -= 1.0;
        }
        if inp.held(&self.keys.down) {
            dy += 1.0;
        }
        let was_walking = self.walking;
        self.walking = false;
        if dx != 0.0 || dy != 0.0 {
            let want = if dx < 0.0 { 2 } else if dx > 0.0 { 3 } else if dy < 0.0 { 1 } else { 0 };
            // From a standstill, a quick tap only turns; hold to walk.
            if !was_walking && self.turn == 0 && want != self.face {
                self.turn = 5;
            }
            self.face = want;
        } else {
            self.turn = 0;
        }
        if self.turn > 0 {
            self.turn -= 1;
        } else if dx != 0.0 || dy != 0.0 {
            self.walking = true;
            let s = if dx != 0.0 && dy != 0.0 { PLAYER_SPEED * 0.707 } else { PLAYER_SPEED };
            let (mut x, mut y) = (self.x, self.y);
            let (bx, by) = slide(&self.world, &mut x, &mut y, dx * s, dy * s, false);
            // Corner assist: clipped by a neighbouring tile while walking straight? Slide into
            // line with our own row/column so we either pass it or face it squarely.
            let w = &self.world;
            if by && dx == 0.0 {
                let ax = tile_of(x) as f32 * 8.0 + 4.0;
                if box_free(w, ax, y + dy * s, false) {
                    x += (ax - x).clamp(-s, s);
                }
            } else if bx && dy == 0.0 {
                let ay = tile_of(y) as f32 * 8.0 + 4.0;
                if box_free(w, x + dx * s, ay, false) {
                    y += (ay - y).clamp(-s, s);
                }
            }
            (self.x, self.y) = (x, y);
        }
        self.hurt = self.hurt.saturating_sub(1);
        self.punch = self.punch.saturating_sub(1);

        let aim = self.target();
        if aim != self.aim.0 || inp.pressed(&self.keys.menu) {
            self.aim = (aim, self.tick);
        }
        if inp.pressed(&self.keys.punch) && self.punch == 0 {
            self.punch = 8;
            self.do_punch();
        }
        if inp.pressed(&self.keys.build) {
            self.do_build();
        }
        if self.ambient() >= 200 && self.hp < MAX_HP {
            self.regen += 1;
            if self.regen >= 240 {
                self.regen = 0;
                self.hp += 1;
            }
        }
    }

    fn do_punch(&mut self) {
        let (dx, dy) = DIRS[self.face];
        let (fx, fy) = (self.x + dx as f32 * 7.0, self.y + dy as f32 * 7.0);
        let hit = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| (z.x - fx).abs() < 6.0 && (z.y - fy).abs() < 7.0)
            .min_by(|a, b| {
                let d = |z: &Zombie| (z.x - fx).abs() + (z.y - fy).abs();
                d(a.1).total_cmp(&d(b.1))
            })
            .map(|(i, _)| i);
        if let Some(i) = hit {
            let damage = self.best(Tool::Sword).map_or(1, |s| s.speed as i32);
            let z = &mut self.zombies[i];
            z.hp -= damage;
            z.flash = 6;
            if z.hp <= 0 {
                self.kills += 1;
            }
            let (mut zx, mut zy) = (z.x, z.y);
            slide(&self.world, &mut zx, &mut zy, dx as f32 * 5.0, dy as f32 * 5.0, true);
            (z.x, z.y) = (zx, zy);
            self.sound(sfx::ZOMBIE_HIT, 1.0);
            self.burst(fx, fy, 4, rgb(150, 230, 80));
            return;
        }
        let (tx, ty) = self.target();
        self.damage_tile(tx, ty, true);
    }

    /// What B would do at the target: repair a damaged building (or the floor, if nothing stands
    /// on it), else build the selected item if it fits there.
    fn plan(&self) -> Plan {
        let (tx, ty) = self.target();
        let on_top = self.world.get(tx, ty);
        let ground = self.world.ground(tx, ty);
        // Damage belongs to what stands on the tile, or to the floor when nothing does.
        let hurt = if on_top != GRASS { on_top } else { ground };
        let d = self.world.damage(tx, ty) as u32;
        if let (true, Some(r)) = (d > 0, RECIPES.iter().find(|r| r.tile == hurt && hurt != GRASS)) {
            let hp = tile(hurt).hp.max(1) as u32;
            let cost = r.cost.iter().map(|&(res, n)| (res, (n * d).div_ceil(hp))).collect();
            return Plan::Repair { id: hurt, cost };
        }
        // Upgrade a building in place, one tier at a time, when the selection is anywhere in its
        // line (wall, iron wall, silver wall...) and the next tier is unlocked.
        let sel = &RECIPES[self.selected];
        let same_line = lines().iter().any(|l| l.contains(&self.selected) && l.iter().any(|&i| RECIPES[i].tile == on_top));
        if let Some((to, up)) = RECIPES.iter().enumerate().find(|(_, r)| same_line && r.upgrades == Some(on_top) && self.unlocked(r)) {
            let base = RECIPES.iter().find(|r| r.tile == on_top).map_or(&[][..], |r| r.cost);
            let cost = up
                .cost
                .iter()
                .map(|&(res, n)| (res, n.saturating_sub(base.iter().find(|b| b.0 == res).map_or(0, |b| b.1))))
                .filter(|&(_, n)| n > 0)
                .collect();
            return Plan::Upgrade { to, cost };
        }
        if !self.unlocked(sel) {
            return Plan::Nothing;
        }
        // Floors go on bare ground, under nothing or under something you built (a torch, a wall);
        // everything else goes on an empty tile, floored or not.
        let placing = RECIPES[self.selected].tile;
        let fits = if tile(placing).is_floor() {
            ground == GRASS && (on_top == GRASS || buildable(on_top))
        } else {
            on_top == GRASS
        };
        if fits { Plan::Build } else { Plan::Nothing }
    }

    /// Whether a recipe's tier is open: you've made a tool of at least that tier.
    fn unlocked(&self, r: &Recipe) -> bool {
        self.tools.iter().any(|&t| t >= r.tier)
    }

    /// "MAKE AN IRON TOOL TO UNLOCK", naming the material from that tier's tools.
    fn unlock_hint(r: &Recipe) -> String {
        let material = TOOLS.iter().find(|t| t.tier == r.tier).and_then(|t| t.name.split(' ').next()).unwrap_or("BETTER");
        format!("MAKE {} {material} TOOL TO UNLOCK", a_or_an(material))
    }

    fn needs(what: &str, cost: &[(Res, u32)]) -> String {
        let need: Vec<String> = cost.iter().map(|&(r, n)| format!("{} {}", n, RESOURCES[r as usize].name)).collect();
        format!("{} NEEDS {}", what, need.join(" "))
    }

    fn do_build(&mut self) {
        let recipe = &RECIPES[self.selected];
        let (tx, ty) = self.target();
        let bench = tile(self.world.get(tx, ty)).bench;
        match self.plan() {
            Plan::Repair { id, cost } => {
                if affordable(&cost, &self.inv) {
                    for &(r, n) in &cost {
                        self.inv[r as usize] -= n;
                    }
                    self.world.heal(tx, ty);
                    self.sound(sfx::BUILD, 1.0);
                    let (cx, cy) = tile_center(tx, ty);
                    self.burst(cx, cy, 6, rgb(140, 230, 120));
                    self.say(format!("{} REPAIRED", tile(id).name), 45);
                } else if bench {
                    self.open_bench(); // can't mend it yet, but you can still use it
                } else {
                    self.say(Self::needs("REPAIR", &cost), 60);
                    self.sound(sfx::DENIED, 1.0);
                }
                return;
            }
            Plan::Upgrade { to, cost } => {
                if !affordable(&cost, &self.inv) {
                    self.say(Self::needs("UPGRADE", &cost), 60);
                    self.sound(sfx::DENIED, 1.0);
                    return;
                }
                for &(r, n) in &cost {
                    self.inv[r as usize] -= n;
                }
                let new = RECIPES[to].tile;
                // Swap the building (which also clears its damage); the floor under it stays.
                self.lights.retain(|&l| l != (tx, ty));
                self.turrets.retain(|t| (t.tx, t.ty) != (tx, ty));
                self.world.set(tx, ty, new);
                self.placed(tx, ty, new);
                self.say(format!("UPGRADED TO {}", tile(new).name), 60);
                return;
            }
            Plan::Nothing => {
                if bench {
                    self.open_bench();
                } else if !self.unlocked(recipe) {
                    self.say(Self::unlock_hint(recipe), 60);
                    self.sound(sfx::DENIED, 1.0);
                }
                return;
            }
            Plan::Build => {}
        }
        if !recipe.affordable(&self.inv) {
            self.say(Self::needs(recipe.name(), recipe.cost), 60);
            self.sound(sfx::DENIED, 1.0);
            return;
        }
        let floor = tile(recipe.tile).is_floor();
        if floor {
            for &(r, n) in recipe.cost {
                self.inv[r as usize] -= n;
            }
            self.world.set_ground(tx, ty, recipe.tile);
            self.sound(sfx::BUILD, 1.0);
            let (cx, cy) = tile_center(tx, ty);
            self.burst(cx, cy + 3.0, 4, tile(recipe.tile).debris);
            return;
        }
        if overlaps_tile(self.x, self.y, tx, ty) {
            // Step back out of the tile if we're only slightly inside it.
            let (dx, dy) = DIRS[self.face];
            for k in 1..=4 {
                let (nx, ny) = (self.x - (dx * k) as f32, self.y - (dy * k) as f32);
                if !overlaps_tile(nx, ny, tx, ty) && box_free(&self.world, nx, ny, false) {
                    (self.x, self.y) = (nx, ny);
                    break;
                }
            }
        }
        if overlaps_tile(self.x, self.y, tx, ty) || self.zombies.iter().any(|z| overlaps_tile(z.x, z.y, tx, ty)) {
            self.say("BLOCKED".into(), 30);
            self.sound(sfx::DENIED, 1.0);
            return;
        }
        for &(r, n) in recipe.cost {
            self.inv[r as usize] -= n;
        }
        self.world.set(tx, ty, recipe.tile);
        self.placed(tx, ty, recipe.tile);
    }

    /// Bookkeeping after a building goes up: spawn point, lights, turrets, and some dust.
    fn placed(&mut self, tx: i32, ty: i32, t: Tile) {
        let def = tile(t);
        if def.spawn {
            self.bed = Some((tx, ty));
            self.say("SPAWN POINT SET".into(), 75);
        }
        if def.light > 0 {
            self.lights.push((tx, ty));
        }
        if def.turret.is_some() {
            self.turrets.push(TurretState { tx, ty, cooldown: 30, fired: 0 });
        }
        let (cx, cy) = tile_center(tx, ty);
        self.burst(cx, cy + 4.0, 6, def.debris);
        self.sound(sfx::BUILD, 1.0);
    }

    fn open_bench(&mut self) {
        self.bench = Some(0);
        self.note.1 = 0; // the bench shows its own messages in place of the description
    }

    /// The player's best tool of a kind, if they own one.
    fn best(&self, kind: Tool) -> Option<&'static ToolDef> {
        let tier = self.tools[kind as usize];
        TOOLS.iter().find(|t| t.kind == kind && t.tier == tier)
    }

    /// The player's tool for breaking this kind of tile, if they own one.
    fn tool_for(&self, def: &TileDef) -> Option<&'static ToolDef> {
        self.best(def.tool?)
    }

    fn owns(&self, t: &ToolDef) -> bool {
        self.tools[t.kind as usize] >= t.tier
    }

    /// Toolbench screen: A/D choose, B/Space/Enter make, Tab/Esc close.
    fn update_bench(&mut self, inp: &Input) {
        let Some(sel) = self.bench else { return };
        // One column per tool line, tiers going down (like the build menu): A/D pick a line, W/S a
        // tier. Moving sideways keeps the tier where the other line has one.
        let (mut col, mut tier) = (TOOLS[sel].kind as usize, TOOLS[sel].tier);
        if inp.pressed(&self.keys.left) {
            col = (col + TOOL_KINDS - 1) % TOOL_KINDS;
        }
        if inp.pressed(&self.keys.right) {
            col = (col + 1) % TOOL_KINDS;
        }
        if inp.pressed(&self.keys.up) {
            tier = tier.saturating_sub(1).max(1);
        }
        if inp.pressed(&self.keys.down) {
            tier += 1;
        }
        let line = |c: usize| TOOLS.iter().enumerate().filter(move |(_, t)| t.kind as usize == c);
        let sel = line(col)
            .filter(|(_, t)| t.tier <= tier)
            .max_by_key(|(_, t)| t.tier)
            .or_else(|| line(col).min_by_key(|(_, t)| t.tier))
            .map_or(sel, |(i, _)| i);
        self.bench = Some(sel);
        if inp.pressed(&self.keys.close) || inp.pressed(&self.keys.menu) {
            self.bench = None;
        } else if inp.pressed(&self.keys.ok) && self.craft(sel) {
            self.bench = None;
        }
    }

    /// Make TOOLS[i] if you don't have it and can pay. Returns whether it was made.
    fn craft(&mut self, i: usize) -> bool {
        let made = self.try_craft(i);
        self.sound(if made { sfx::CRAFT } else { sfx::DENIED }, 1.0);
        made
    }

    fn try_craft(&mut self, i: usize) -> bool {
        let t = &TOOLS[i];
        if self.owns(t) {
            self.say(format!("YOU HAVE THE {}", t.name), 60);
            return false;
        }
        if self.tools[t.kind as usize] + 1 < t.tier {
            let prev = TOOLS.iter().find(|p| p.kind == t.kind && p.tier + 1 == t.tier).map_or("", |p| p.name);
            self.say(format!("MAKE THE {} FIRST", prev), 60);
            return false;
        }
        if !affordable(t.cost, &self.inv) {
            let short: Vec<String> = t
                .cost
                .iter()
                .filter(|&&(r, n)| self.inv[r as usize] < n)
                .map(|&(r, n)| format!("{} {}", n - self.inv[r as usize], RESOURCES[r as usize].name))
                .collect();
            self.say(format!("NEED {} MORE", short.join(" ")), 60);
            return false;
        }
        for &(r, n) in t.cost {
            self.inv[r as usize] -= n;
        }
        self.tools[t.kind as usize] = t.tier;
        self.say(format!("{} MADE!", t.name), 90);
        true
    }

    /// Too close to a light for zombies to rise.
    fn lit(&self, x: f32, y: f32) -> bool {
        self.lights.iter().any(|&(tx, ty)| {
            let (cx, cy) = tile_center(tx, ty);
            (cx - x).powi(2) + (cy - y).powi(2) < LIGHT_SAFE * LIGHT_SAFE
        })
    }

    fn spawn_zombies(&mut self) {
        let (phase, day) = (self.phase(), self.day());
        if !(SPAWN_START..DAWN).contains(&phase) {
            return;
        }
        if self.spawn_night != day {
            self.spawn_night = day;
            self.spawned = 0;
        }
        // A tier-n night brings 1 + 2n zombies, trickling in over the first 60% of the night.
        // Swarm nights bring SWARM_MULT times that, plus SWARM_EXTRA.
        let mut total = (1 + 2 * tier(self.x, self.y)).min(60);
        let mut brutes = 0;
        if self.swarm() {
            total = total * SWARM_MULT + SWARM_EXTRA;
            // Brutes take the place of zombies spread evenly through the swarm.
            brutes = brutes_at(tier(self.x, self.y)).min(total);
        }
        let window = (DAWN - SPAWN_START) * 6 / 10;
        let due = ((phase - SPAWN_START) * total / window + 1).min(total) as u32;
        while self.spawned < due {
            self.spawned += 1;
            let n = self.spawned as u64;
            let brute = (1..=brutes).any(|j| n == (j * total / (brutes + 1)).max(1));
            for _ in 0..12 {
                let a = self.randf() * std::f32::consts::TAU;
                let d = (12.0 + self.randf() * 4.0) * 8.0;
                let (zx, zy) = (self.x + a.cos() * d, self.y + a.sin() * d);
                if box_free(&self.world, zx, zy, true) && !self.lit(zx, zy) {
                    let t = tier(zx, zy);
                    let hp = if brute { brute_hp(t) } else { 3 + (t / 4) as i32 };
                    self.zombies.push(Zombie::new(zx, zy, hp, brute));
                    break;
                }
            }
        }
    }

    /// Dijkstra from the player's tile: open ground costs 1, breakable blocks BREAK_COST, and
    /// rocks/trees are impassable. Zombies walk downhill, so they go around obstacles and only
    /// claw through walls when that's shorter than the detour.
    fn build_flow(&mut self) {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let (px, py) = (tile_of(self.x), tile_of(self.y));
        let (ox, oy) = (px - FLOW_R, py - FLOW_R);
        self.flow_origin = (ox, oy);
        self.flow.fill(u16::MAX);
        let start = (FLOW_R as usize) * FLOW_N + FLOW_R as usize;
        self.flow[start] = 0;
        let mut heap = BinaryHeap::new();
        heap.push(Reverse((0u16, start as u32)));
        while let Some(Reverse((d, i))) = heap.pop() {
            let i = i as usize;
            if d > self.flow[i] {
                continue;
            }
            let (cx, cy) = ((i % FLOW_N) as i32, (i / FLOW_N) as i32);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= FLOW_N as i32 || ny >= FLOW_N as i32 {
                    continue;
                }
                let def = tile(self.world.get(ox + nx, oy + ny));
                let cost = if !def.blocks_zombie {
                    1
                } else if def.zombies_break {
                    BREAK_COST
                } else {
                    continue;
                };
                let j = ny as usize * FLOW_N + nx as usize;
                if d + cost < self.flow[j] {
                    self.flow[j] = d + cost;
                    heap.push(Reverse((d + cost, j as u32)));
                }
            }
        }
    }

    fn flow_at(&self, tx: i32, ty: i32) -> u16 {
        let (x, y) = (tx - self.flow_origin.0, ty - self.flow_origin.1);
        if x < 0 || y < 0 || x >= FLOW_N as i32 || y >= FLOW_N as i32 {
            return u16::MAX;
        }
        self.flow[y as usize * FLOW_N + x as usize]
    }

    /// Direction toward the centre of the neighbouring tile closest to the player by path.
    fn flow_dir(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (tx, ty) = (tile_of(x), tile_of(y));
        let here = self.flow_at(tx, ty);
        if here == u16::MAX || here <= 1 {
            return None; // off the map or next to the player: go straight for them
        }
        let (bx, by) = DIRS
            .iter()
            .map(|&(dx, dy)| (tx + dx, ty + dy))
            .min_by_key(|&(nx, ny)| self.flow_at(nx, ny))?;
        if self.flow_at(bx, by) >= here {
            return None;
        }
        let (cx, cy) = tile_center(bx, by);
        let (dx, dy) = (cx - x, cy - y);
        let d = (dx * dx + dy * dy).sqrt().max(0.01);
        Some((dx / d, dy / d))
    }

    fn update_zombies(&mut self) {
        if !self.zombies.is_empty() && self.tick % 15 == 0 {
            self.build_flow();
        }
        let steer: Vec<Option<(f32, f32)>> = self.zombies.iter().map(|z| self.flow_dir(z.x, z.y)).collect();
        let burning = self.ambient() >= 200;
        let mut puffs = Vec::new();
        let mut clawed: Vec<(i32, i32)> = Vec::new();
        for i in 0..self.zombies.len() {
            let r = self.randf();
            let r2 = self.randf();
            let z = &mut self.zombies[i];
            let speed = z.speed();
            z.flash = z.flash.saturating_sub(1);
            z.cooldown = z.cooldown.saturating_sub(1);
            if burning && self.tick % 15 == 0 {
                z.hp -= 1;
                z.flash = 4;
                puffs.push((z.x, z.y - 4.0, 3, rgb(255, 140, 30)));
            }
            let (ddx, ddy) = (self.x - z.x, self.y - z.y);
            let dist = (ddx * ddx + ddy * ddy).sqrt().max(0.01);
            let (mx, my) = if z.wander.2 > 0 {
                z.wander.2 -= 1;
                (z.wander.0, z.wander.1)
            } else {
                steer[i].unwrap_or((ddx / dist, ddy / dist))
            };
            let (ox, oy) = (z.x, z.y);
            let (bx, by) = slide(&self.world, &mut z.x, &mut z.y, mx * speed, my * speed, true);
            if mx.abs() > 0.1 {
                z.left = mx < 0.0;
            }
            // Blocked by something breakable (walls, doors): claw at it.
            let mut attacking = false;
            for (blocked, tx, ty) in [
                (bx, tile_of(z.x + mx.signum() * (HALF + 1.0)), tile_of(z.y)),
                (by, tile_of(z.x), tile_of(z.y + my.signum() * (HALF + 1.0))),
            ] {
                if blocked && tile(self.world.get(tx, ty)).zombies_break {
                    attacking = true;
                    if z.cooldown == 0 {
                        z.cooldown = if z.brute { BRUTE_CLAW } else { ZOMBIE_CLAW };
                        clawed.push((tx, ty));
                    }
                    break;
                }
            }
            let moved = (z.x - ox).abs() + (z.y - oy).abs();
            if moved < speed * 0.3 && !attacking {
                z.stuck += 1;
                if z.stuck > 20 {
                    let a = r * std::f32::consts::TAU;
                    z.wander = (a.cos(), a.sin(), 20 + (r2 * 30.0) as u16);
                    z.stuck = 0;
                }
            } else {
                z.stuck = 0;
            }
            // Bite.
            if ddx.abs() < 6.0 && ddy.abs() < 6.0 && self.hurt == 0 && self.dead.is_none() {
                self.hp -= if z.brute { BRUTE_BITE } else { 1 };
                self.hurt = 30;
                self.sounds.push((sfx::HURT, 1.0));
                let (mut px, mut py) = (self.x, self.y);
                slide(&self.world, &mut px, &mut py, ddx / dist * 6.0, ddy / dist * 6.0, false);
                (self.x, self.y) = (px, py);
                puffs.push((self.x, self.y, 5, rgb(220, 40, 50)));
            }
        }
        for (tx, ty) in clawed {
            self.damage_tile(tx, ty, false);
        }
        // Keep zombies from stacking on one spot.
        for i in 0..self.zombies.len() {
            for j in i + 1..self.zombies.len() {
                let (dx, dy) = (self.zombies[j].x - self.zombies[i].x, self.zombies[j].y - self.zombies[i].y);
                let d2 = dx * dx + dy * dy;
                if d2 < 36.0 && d2 > 0.0001 {
                    let d = d2.sqrt();
                    let (px, py) = (dx / d * 0.3, dy / d * 0.3);
                    let w = &self.world;
                    let (a, b) = self.zombies.split_at_mut(j);
                    slide(w, &mut a[i].x, &mut a[i].y, -px, -py, true);
                    slide(w, &mut b[0].x, &mut b[0].y, px, py, true);
                }
            }
        }
        let (px, py) = (self.x, self.y);
        let mut deaths = Vec::new();
        self.zombies.retain(|z| {
            let keep = z.hp > 0 && (z.x - px).abs() < 320.0 && (z.y - py).abs() < 320.0;
            if !keep && z.hp <= 0 {
                puffs.push((z.x, z.y, 10, rgb(110, 160, 70)));
                deaths.push((z.x, z.y));
            }
            keep
        });
        for (x, y, n, c) in puffs {
            self.burst(x, y, n, c);
        }
        for (x, y) in deaths {
            self.sound_at(sfx::ZOMBIE_DIE, x, y);
        }
    }

    /// Turrets fire at the nearest zombie in range, spending ammo from the player's inventory.
    fn update_turrets(&mut self) {
        let w = &self.world;
        // Turrets in chunks that were paged out go idle; maintain() finds them again.
        self.turrets.retain(|t| w.peek(t.tx, t.ty).is_some_and(|id| tile(id).turret.is_some()));
        self.ammo_warn = self.ammo_warn.saturating_sub(1);
        for i in 0..self.turrets.len() {
            let (tx, ty) = (self.turrets[i].tx, self.turrets[i].ty);
            let def = tile(self.world.get(tx, ty));
            let Some(spec) = &def.turret else { continue };
            let ts = &mut self.turrets[i];
            ts.fired = ts.fired.saturating_sub(1);
            if ts.cooldown > 0 {
                ts.cooldown -= 1;
                continue;
            }
            let (cx, cy) = tile_center(tx, ty);
            let r2 = spec.range * spec.range;
            let w = &self.world;
            let target = self
                .zombies
                .iter()
                .filter(|z| z.hp > 0)
                .map(|z| (z.x, z.y, (z.x - cx).powi(2) + (z.y - cy).powi(2), z.speed()))
                .filter(|t| t.2 <= r2)
                // Flat shots need a clear line to the zombie's tile.
                .filter(|t| spec.arc || first_blocked(w, (cx, cy), (t.0, t.1), (tx, ty)).is_none())
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let Some((zx, zy, _, zspeed)) = target else { continue };
            let (res, n) = spec.ammo;
            if self.inv[res as usize] < n {
                if self.ammo_warn == 0 {
                    self.ammo_warn = 300;
                    self.say(format!("{} NEEDS {}", def.name, RESOURCES[res as usize].name), 75);
                }
                continue;
            }
            self.inv[res as usize] -= n;
            // Lead the shot: zombies walk toward the player.
            let (dx, dy) = (self.x - zx, self.y - zy);
            let d = (dx * dx + dy * dy).sqrt().max(0.01);
            let lead = (zspeed * spec.flight as f32).min(d);
            let ts = &mut self.turrets[i];
            ts.cooldown = spec.reload;
            ts.fired = 20;
            self.projectiles.push(Projectile {
                x0: cx,
                y0: cy,
                x1: zx + dx / d * lead,
                y1: zy + dy / d * lead,
                t: 0,
                dur: spec.flight,
                damage: spec.damage,
                splash: spec.splash,
                arc: spec.arc,
                from: (tx, ty),
                land: spec.land,
            });
            self.burst(cx, cy - 10.0, 3, rgb(190, 110, 60));
            self.sound_at(spec.fire, cx, cy);
        }
    }

    fn update_projectiles(&mut self) {
        let mut impacts = Vec::new();
        let mut thuds = Vec::new();
        let w = &self.world;
        for p in &mut self.projectiles {
            let (ox, oy, _) = p.pos();
            p.t += 1;
            let (nx, ny, _) = p.pos();
            if !p.arc {
                if let Some((bx, by)) = first_blocked(w, (ox, oy), (nx, ny), p.from) {
                    thuds.push((bx, by, p.land));
                    p.t = u16::MAX; // stuck in a wall
                    continue;
                }
            }
            if p.t >= p.dur {
                impacts.push((p.x1, p.y1, p.damage, p.splash, p.land));
            }
        }
        self.projectiles.retain(|p| p.t < p.dur);
        for (x, y, land) in thuds {
            self.burst(x, y, 4, rgb(190, 110, 60));
            self.sound_at(land, x, y);
        }
        for (x, y, damage, splash, land) in impacts {
            self.sound_at(land, x, y);
            for z in &mut self.zombies {
                if z.hp > 0 && (z.x - x).powi(2) + (z.y - y).powi(2) <= splash * splash {
                    z.hp -= damage;
                    z.flash = 6;
                    if z.hp <= 0 {
                        self.kills += 1;
                    }
                }
            }
            self.burst(x, y, 10, rgb(170, 170, 190));
            self.burst(x, y, 5, rgb(120, 100, 80));
        }
    }

    fn update_particles(&mut self) {
        for p in &mut self.particles {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.15;
            p.life -= 1;
        }
        self.particles.retain(|p| p.life > 0);
    }

    // ---------------------------------------------------------------- drawing

    /// Turrets show their "fired" sprite right after a shot and while out of ammo.
    fn state_sprite(&self, t: Tile, tx: i32, ty: i32, normal: usize) -> usize {
        let Some(spec) = &tile(t).turret else { return normal };
        let fired = self.turrets.iter().any(|s| s.tx == tx && s.ty == ty && s.fired > 0);
        if fired || self.inv[spec.ammo.0 as usize] < spec.ammo.1 { spec.fired } else { normal }
    }

    fn draw_tile_object(&self, cv: &mut Canvas, t: Tile, tx: i32, ty: i32, sx: i32, sy: i32) {
        let def = tile(t);
        let h = hash(tx, ty, self.world.seed);
        let pick = |v: &[usize]| v[(h >> 6) as usize % v.len()];
        match def.look {
            Look::Ground | Look::Floor(_) => return, // floors are drawn with the ground
            Look::Small(v, flip) => {
                cv.sprite(self.state_sprite(t, tx, ty, pick(v)), sx, sy, flip && h & 128 != 0, None)
            }
            Look::Big(v, w, bh, flip) => {
                let id = self.state_sprite(t, tx, ty, pick(v));
                cv.sprite_big(id, w, bh, sx - (w * 8 - 8) / 2, sy - (bh - 1) * 8, flip && h & 128 != 0)
            }
        }
        let d = self.world.damage(tx, ty);
        if d > 0 && def.hp > 0 {
            draw_cracks(cv, sx, sy, (d as u32 * 4 / def.hp as u32).clamp(1, 3));
        }
    }

    fn draw_zombie(&self, cv: &mut Canvas, i: usize, camx: i32, camy: i32) {
        let z = &self.zombies[i];
        let step = (self.tick / 10 + i as u64) % 2 == 0;
        let flash = (z.flash > 0).then_some(rgb(255, 255, 255));
        if z.brute {
            // 16x16, feet on the same line as a zombie's: 2x2 blocks, flipped block by block.
            let (sx, sy) = (z.x.round() as i32 - 8 - camx, z.y.round() as i32 - 12 - camy);
            cv.darken(sx + 2, sy + 15, 12, 1);
            let frame = if step { spr::BRUTE0 } else { spr::BRUTE1 };
            for (b, (bx, by)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
                let col = if z.left { 1 - bx } else { bx };
                cv.sprite(frame + b, sx + col * 8, sy + by * 8, z.left, flash);
            }
            // Health bar once it's been hurt, so you can see it soaking up hits.
            let max = brute_hp(tier(z.x, z.y)).max(z.hp);
            if z.hp < max {
                cv.fill(sx + 2, sy - 3, 12, 2, rgb(40, 20, 20));
                cv.fill(sx + 2, sy - 3, (12 * z.hp / max).max(1), 2, SWARM_C);
            }
            return;
        }
        let (sx, sy) = (z.x.round() as i32 - 4 - camx, z.y.round() as i32 - 4 - camy);
        cv.darken(sx + 1, sy + 7, 6, 1);
        let frame = if step { spr::ZOMBIE0 } else { spr::ZOMBIE1 };
        cv.sprite(frame, sx, sy, z.left, flash);
    }

    pub fn render(&self, cv: &mut Canvas) {
        let camx = self.x.round() as i32 - W / 2;
        let camy = self.y.round() as i32 - H / 2;
        let seed = self.world.seed;
        let (tx0, ty0) = (camx.div_euclid(8), camy.div_euclid(8));
        let (tx1, ty1) = (tx0 + W / 8 + 1, ty0 + H / 8 + 2); // +1 row below: tall sprites overhang upward

        // Ground: floors where they've been laid, grass elsewhere.
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                let h = hash(tx, ty, seed);
                let (sx, sy) = (tx * 8 - camx, ty * 8 - camy);
                let floor = tile(self.world.ground(tx, ty));
                if let Look::Floor(v) = floor.look {
                    cv.sprite(v[(h >> 6) as usize % v.len()], sx, sy, false, None);
                    let d = self.world.damage(tx, ty);
                    if d > 0 && self.world.get(tx, ty) == GRASS {
                        draw_cracks(cv, sx, sy, (d as u32 * 4 / floor.hp.max(1) as u32).clamp(1, 3));
                    }
                    continue;
                }
                let g = match h % 24 {
                    0 => spr::GRASS1,
                    1 => spr::GRASS2,
                    2 => spr::GRASS3,
                    3 => spr::GRASS4,
                    _ => spr::GRASS0,
                };
                cv.sprite(g, tx * 8 - camx, ty * 8 - camy, h & 32 != 0, None);
            }
        }

        // Objects and creatures, row by row, so whatever is further south is drawn on top.
        let mut ents: Vec<(f32, usize)> = self.zombies.iter().enumerate().map(|(i, z)| (z.y, i)).collect();
        if self.dead.is_none() {
            ents.push((self.y, usize::MAX));
        }
        ents.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut next = 0;
        let draw_until = |cv: &mut Canvas, row: i32, next: &mut usize| {
            while *next < ents.len() && tile_of(ents[*next].0) <= row {
                match ents[*next].1 {
                    usize::MAX => self.draw_player(cv, camx, camy),
                    i => self.draw_zombie(cv, i, camx, camy),
                }
                *next += 1;
            }
        };
        draw_until(cv, ty0 - 1, &mut next);
        for ty in ty0..=ty1 {
            for tx in tx0 - 1..=tx1 {
                let t = self.world.get(tx, ty);
                if t != GRASS {
                    self.draw_tile_object(cv, t, tx, ty, tx * 8 - camx, ty * 8 - camy);
                }
            }
            draw_until(cv, ty, &mut next);
        }
        draw_until(cv, i32::MAX, &mut next);
        // Show the player through tall things standing in front of them.
        if self.dead.is_none() {
            let row = tile_of(self.y) + 1;
            let hidden = [tile_of(self.x - HALF), tile_of(self.x + HALF - 0.01)]
                .iter()
                .any(|&tx| matches!(tile(self.world.get(tx, row)).look, Look::Big(_, _, h, _) if h > 1));
            if hidden {
                let (sx, sy) = (self.x.round() as i32 - 4 - camx, self.y.round() as i32 - 4 - camy);
                cv.sprite_ghost(spr::PLAYER, sx, sy, self.face == 2, rgb(255, 240, 200));
            }
        }
        for p in &self.particles {
            cv.pixel(p.x.round() as i32 - camx, p.y.round() as i32 - camy, p.c);
        }
        for p in &self.projectiles {
            let (x, y, _) = p.pos();
            cv.darken(x.round() as i32 - 1 - camx, y.round() as i32 - camy, 3, 1);
        }

        // Lighting: ambient plus the player's lantern and any lights on screen (which flicker).
        let amb = self.ambient();
        if amb < 256 {
            let mut lights = Vec::new();
            if self.dead.is_none() {
                lights.push((self.x.round() as i32 - camx, self.y.round() as i32 - camy, 34));
            }
            for &(tx, ty) in &self.lights {
                let r = tile(self.world.get(tx, ty)).light as i32;
                let (sx, sy) = (tx * 8 + 4 - camx, ty * 8 + 1 - camy);
                if sx > -r && sy > -r && sx < W + r && sy < H + r {
                    let flicker = ((self.tick / 5) as u32 ^ hash(tx, ty, seed)) % 3;
                    lights.push((sx, sy, r + flicker as i32 - 1));
                }
            }
            cv.light(amb, &lights);
            if amb < 160 {
                // Glowing eyes in the dark.
                for z in &self.zombies {
                    let (sx, sy) = (z.x.round() as i32 - 4 - camx, z.y.round() as i32 - 4 - camy);
                    let eye = rgb(255, 60, 40);
                    let (a, b) = if z.left { (2, 4) } else { (3, 5) };
                    cv.pixel(sx + a, sy + 3, eye);
                    cv.pixel(sx + b, sy + 3, eye);
                }
            }
        }

        // Projectiles in flight stay visible at night: rocks, or bolts drawn along their path.
        for p in &self.projectiles {
            let (x, y, z) = p.pos();
            let (rx, ry) = (x.round() as i32 - 1 - camx, (y - z).round() as i32 - 1 - camy);
            if p.arc {
                cv.fill(rx, ry, 2, 2, rgb(200, 205, 215));
                cv.pixel(rx + 1, ry + 1, rgb(110, 100, 130));
            } else {
                let (dx, dy) = (p.x1 - p.x0, p.y1 - p.y0);
                let d = (dx * dx + dy * dy).sqrt().max(0.01);
                for k in 0..4 {
                    let (bx, by) = (x - dx / d * k as f32, y - z - dy / d * k as f32);
                    let c = if k == 0 { rgb(220, 225, 235) } else { rgb(160, 90, 50) };
                    cv.pixel(bx.round() as i32 - camx, by.round() as i32 - camy, c);
                }
            }
        }

        // Target marker, plus turret range when looking at (or about to build) one.
        if self.dead.is_none() && !self.menu {
            let (tx, ty) = self.target();
            let t = self.world.get(tx, ty);
            let placing = RECIPES[self.selected].tile;
            let range = match (&tile(t).turret, &tile(placing).turret) {
                (Some(spec), _) => Some(spec.range),
                (None, Some(spec)) if t == GRASS => Some(spec.range),
                _ => None,
            };
            if let (Some(r), true) = (range, self.tick.saturating_sub(self.aim.1) < 90) {
                let (cx, cy) = (tx * 8 + 4 - camx, ty * 8 + 4 - camy);
                for i in 0..256 {
                    let a = i as f32 / 256.0 * std::f32::consts::TAU;
                    if (i + (self.tick / 2) as i32) % 8 < 5 {
                        cv.pixel(cx + (a.cos() * r) as i32, cy + (a.sin() * r) as i32, rgb(255, 230, 140));
                    }
                }
            }
            let (sx, sy) = (tx * 8 - camx, ty * 8 - camy);
            let c = match self.plan() {
                Plan::Repair { .. } => REPAIR_C,
                Plan::Upgrade { .. } => UPGRADE_C,
                _ => rgb(255, 255, 220),
            };
            for (x, y) in [(0, 0), (1, 0), (0, 1), (7, 0), (6, 0), (7, 1), (0, 7), (1, 7), (0, 6), (7, 7), (6, 7), (7, 6)] {
                cv.pixel(sx + x, sy + y, c);
            }
        }
        match &self.pause {
            Some(m) if m.title => self.draw_pause(cv, m), // title screen: no HUD
            Some(m) => {
                self.draw_hud(cv);
                self.draw_pause(cv, m);
            }
            None => self.draw_hud(cv),
        }
    }

    /// Title screen at launch, pause menu in game: same list, different heading.
    fn draw_pause(&self, cv: &mut Canvas, m: &PauseMenu) {
        cv.darken(0, 0, W, H);
        if let Some(p) = &m.settings {
            return self.draw_settings(cv, p);
        }
        if m.title {
            cv.darken(0, 0, W, H);
            cv.text_centered(14, "NIGHTMASON", rgb(255, 220, 90), 3);
            let sub = if self.tick > 0 { format!("DAY {}", self.day()) } else { "A NEW WORLD".into() };
            cv.text_centered(34, &sub, rgb(170, 170, 190), 1);
        } else {
            cv.text_centered(16, "PAUSED", rgb(255, 255, 255), 2);
        }
        let first = match (m.title, self.tick > 0) {
            (false, _) => "RESUME",
            (true, true) => "CONTINUE",
            (true, false) => "PLAY",
        };
        let new = if m.confirm { "DELETE THIS WORLD?" } else { "NEW WORLD" };
        for (i, label) in [first, new, "SETTINGS", "SAVE AND QUIT"].iter().enumerate() {
            let y = 45 + i as i32 * 8;
            let c = match (i == m.sel, i == 1 && m.confirm) {
                (true, true) => rgb(255, 110, 90),
                (true, false) => rgb(255, 230, 120),
                _ => rgb(150, 150, 170),
            };
            let text = if i == m.sel { format!("> {label} <") } else { label.to_string() };
            cv.text_centered(y, &text, c, 1);
        }
        let hint = if m.confirm && m.sel == 1 {
            if pad() { "BOTTOM AGAIN TO DELETE".into() } else { "ENTER AGAIN TO DELETE".into() }
        } else if pad() {
            "UP/DOWN PICK  BOTTOM OK".into()
        } else {
            format!("{}/{} PICK  ENTER OK", self.settings.hint(Action::Up), self.settings.hint(Action::Down))
        };
        cv.text_centered(H - 8, &hint, rgb(120, 120, 140), 1);
    }

    fn draw_settings(&self, cv: &mut Canvas, p: &SettingsPage) {
        cv.darken(0, 0, W, H);
        cv.text_centered(3, "SETTINGS", rgb(255, 255, 255), 2);
        let (on, off, dim) = (rgb(255, 230, 120), rgb(150, 150, 170), rgb(95, 95, 115));
        for (i, r) in (p.top..SET_ROWS.min(p.top + SET_VISIBLE)).enumerate() {
            let y = 17 + i as i32 * 7;
            let sel = r == p.sel;
            let c = if sel { on } else { off };
            if sel {
                cv.text(3, y, ">", on, 1);
            }
            let label = match r {
                0 => "SOUND",
                1 => "MUSIC",
                r if r < 2 + ACTIONS.len() => ACTIONS[r - 2].name,
                r if r == SET_ROWS - 2 => "RESET CONTROLS",
                _ => "BACK",
            };
            cv.text(9, y, label, c, 1);
            if r < 2 {
                let v = if r == 0 { self.settings.sound } else { self.settings.music };
                for k in 0..MAX_VOL as i32 {
                    let filled = k < v as i32;
                    cv.fill(66 + k * 6, y, 5, 5, if filled { c } else { rgb(55, 55, 70) });
                }
                cv.text(128, y, &v.to_string(), c, 1);
            } else if r < 2 + ACTIONS.len() {
                let a = &ACTIONS[r - 2];
                if sel && p.waiting {
                    cv.text(66, y, "PRESS A KEY", rgb(140, 230, 120), 1);
                    continue;
                }
                let mut x = 66;
                for &k in &self.settings.binds[r - 2] {
                    let n = key_name(k);
                    cv.text(x, y, &n, c, 1);
                    x += n.len() as i32 * 4 + 4;
                }
                for &k in a.locked {
                    let n = key_name(k);
                    cv.text(x, y, &n, dim, 1);
                    x += n.len() as i32 * 4 + 4;
                }
            }
        }
        if p.top > 0 {
            cv.text(W - 6, 17, "↑", off, 1);
        }
        if p.top + SET_VISIBLE < SET_ROWS {
            cv.text(W - 6, 17 + (SET_VISIBLE as i32 - 1) * 7, "↓", off, 1);
        }
        let hint = if p.note.1 > 0 {
            p.note.0.clone()
        } else if pad() {
            if p.waiting {
                "PRESS THE NEW KEY  START CANCELS".into()
            } else if p.sel < 2 {
                "LEFT/RIGHT CHANGE  START BACK".into()
            } else if p.sel < 2 + ACTIONS.len() {
                "KEYBOARD REBINDS  START BACK".into()
            } else {
                "BOTTOM OK  START BACK".into()
            }
        } else if p.waiting {
            "PRESS THE NEW KEY  ESC CANCELS".into()
        } else if p.sel < 2 {
            format!("{}/{} CHANGE  ESC BACK", self.settings.hint(Action::Left), self.settings.hint(Action::Right))
        } else if p.sel < 2 + ACTIONS.len() {
            "ENTER REBIND  GREY KEYS ARE FIXED".into()
        } else {
            "ENTER OK  ESC BACK".into()
        };
        cv.text_centered(H - 8, &hint, if p.note.1 > 0 { on } else { rgb(120, 120, 140) }, 1);
    }

    fn draw_player(&self, cv: &mut Canvas, camx: i32, camy: i32) {
        let bob = if self.walking && (self.tick / 6) % 2 == 0 { -1 } else { 0 };
        let (sx, sy) = (self.x.round() as i32 - 4 - camx, self.y.round() as i32 - 4 - camy);
        cv.darken(sx + 1, sy + 7, 6, 1);
        if self.hurt > 0 && self.hurt % 6 < 3 {
            cv.sprite(spr::PLAYER, sx, sy + bob, self.face == 2, Some(rgb(255, 80, 80)));
        } else {
            cv.sprite(spr::PLAYER, sx, sy + bob, self.face == 2, None);
        }
        if self.punch > 4 {
            // Fist thrown toward the facing direction.
            let (dx, dy) = DIRS[self.face];
            let reach = 5 + (8 - self.punch as i32);
            let (fx, fy) = (sx + 3 + dx * reach, sy + 4 + dy * reach);
            cv.fill(fx, fy, 2, 2, rgb(238, 195, 154));
            cv.pixel(fx - dx * 2, fy - dy * 2, rgb(255, 255, 255));
        }
    }

    /// Draw "<icon><n>" cost entries starting at x; returns the end x.
    fn draw_cost(&self, cv: &mut Canvas, mut x: i32, y: i32, cost: &[(Res, u32)]) -> i32 {
        for &(r, n) in cost {
            let enough = self.inv[r as usize] >= n;
            cv.sprite(RESOURCES[r as usize].icon, x, y - 2, false, None);
            let s = n.to_string();
            cv.text(x + 9, y, &s, if enough { rgb(255, 255, 255) } else { rgb(255, 90, 90) }, 1);
            x += 9 + s.len() as i32 * 4 + 2;
        }
        x
    }

    /// Bottom-right box for a repair or upgrade: "<LABEL> <icon> <cost>".
    /// Returns the box's left edge.
    fn draw_labelled_cost(&self, cv: &mut Canvas, label: &str, c: u16, icon: usize, cost: &[(Res, u32)]) -> i32 {
        let w: i32 = cost.iter().map(|&(_, n)| 11 + n.to_string().len() as i32 * 4).sum();
        let bx = W - w - 12;
        let lx = bx - label.len() as i32 * 4 - 2;
        cv.darken(lx - 2, H - 11, W - lx + 2, 11);
        cv.text(lx, H - 7, label, c, 1);
        cv.sprite(icon, bx, H - 10, false, None);
        self.draw_cost(cv, bx + 10, H - 7, cost);
        lx - 2
    }

    fn draw_hud(&self, cv: &mut Canvas) {
        let white = rgb(255, 255, 255);
        // Hearts.
        const HEART: [u8; 5] = [0b01010, 0b11111, 0b11111, 0b01110, 0b00100];
        for i in 0..MAX_HP / 2 {
            let fill = (self.hp - i * 2).clamp(0, 2);
            for (r, bits) in HEART.iter().enumerate() {
                for b in 0..5 {
                    if bits >> (4 - b) & 1 == 1 {
                        let lit = fill == 2 || (fill == 1 && b < 3);
                        let c = if lit { rgb(230, 40, 60) } else { rgb(60, 20, 30) };
                        let (x, y) = (2 + i * 7 + b, 2 + r as i32);
                        cv.pixel(x + 1, y + 1, 0);
                        cv.pixel(x, y, c);
                    }
                }
            }
        }

        // Tools you own, after the hearts.
        let mut x = 2 + MAX_HP / 2 * 7 + 2;
        for t in TOOLS.iter().filter(|t| self.tools[t.kind as usize] == t.tier) {
            cv.sprite(t.icon, x, 1, false, None);
            x += 9;
        }

        // Inventory, right-aligned along the top: stone and wood always, metals once you hold
        // some. Up to INV_ROWS rows a column; more spill into a column to the left.
        const INV_ROWS: usize = 4;
        let shown: Vec<usize> = (0..RES_COUNT).filter(|&i| i < 2 || self.inv[i] > 0).collect();
        let mut right = W;
        for col in shown.chunks(INV_ROWS) {
            let texts: Vec<String> = col.iter().map(|&i| self.inv[i].to_string()).collect();
            let cw = texts.iter().map(|s| s.len() as i32 * 4).max().unwrap_or(0) + 13;
            for (row, (&i, s)) in col.iter().zip(&texts).enumerate() {
                let y = row as i32 * 10;
                cv.darken(right - cw, y, cw, 10);
                cv.sprite(RESOURCES[i].icon, right - cw + 2, y + 1, false, None);
                cv.text(right - s.len() as i32 * 4 - 1, y + 3, s, white, 1);
            }
            right -= cw;
        }

        // Day / night clock.
        let c = match (self.is_night(), self.swarm()) {
            (false, _) => rgb(255, 220, 90),
            (true, false) => rgb(140, 160, 255),
            (true, true) => SWARM_C,
        };
        cv.text_centered(2, &self.clock_label(), c, 1);
        let danger = tier(self.x, self.y);
        if danger > 1 && self.dead.is_none() {
            cv.text_centered(13, &format!("DANGER {danger}"), rgb(230, 90, 80), 1);
        }
        if let Some((text, c)) = self.swarm_warning() {
            // Blink once dusk starts, so the last minute before it hits is hard to miss.
            let blink = self.phase() >= DUSK && (self.tick / 15) % 2 == 1;
            if self.dead.is_none() && !blink {
                let y = if danger > 1 { 19 } else { 13 };
                let w = text.len() as i32 * 4 - 1;
                cv.darken((W - w) / 2 - 2, y - 2, w + 4, 9);
                cv.text_centered(y, text, c, 1);
            }
        }
        let bw = 30;
        let bx = (W - bw) / 2;
        cv.fill(bx, 9, bw, 2, rgb(30, 30, 50));
        let done = (self.phase() * bw as u64 / DAY_LEN) as i32;
        cv.fill(bx, 9, done, 2, c);
        let night_x = bx + (SPAWN_START * bw as u64 / DAY_LEN) as i32;
        cv.pixel(night_x, 8, rgb(140, 160, 255));

        // Bottom right: what B does at the target. The selected item and its cost; or what a
        // repair there costs; or the selected item crossed out when it can't go there.
        let rec = &RECIPES[self.selected];
        let cost_w = |c: &[(Res, u32)]| -> i32 { c.iter().map(|&(_, n)| 11 + n.to_string().len() as i32 * 4).sum() };
        let box_left = match self.plan() {
            Plan::Build => {
                let bx = W - cost_w(rec.cost) - 12;
                cv.darken(bx - 2, H - 11, cost_w(rec.cost) + 14, 11);
                cv.sprite(rec.icon(), bx, H - 10, false, None);
                self.draw_cost(cv, bx + 10, H - 7, rec.cost);
                bx - 2
            }
            Plan::Repair { id, cost } => {
                let icon = RECIPES.iter().find(|r| r.tile == id).map_or(rec.icon(), |r| r.icon());
                self.draw_labelled_cost(cv, "REPAIR", REPAIR_C, icon, &cost)
            }
            Plan::Upgrade { to, cost } => {
                self.draw_labelled_cost(cv, "UPGRADE", UPGRADE_C, RECIPES[to].icon(), &cost)
            }
            Plan::Nothing => {
                let bx = W - 10;
                cv.darken(bx - 2, H - 11, 12, 11);
                cv.sprite(rec.icon(), bx, H - 10, false, None);
                cv.darken(bx, H - 10, 8, 8);
                let red = rgb(230, 60, 60);
                for i in 0..8 {
                    cv.pixel(bx + i, H - 10 + i, red);
                    cv.pixel(bx + 7 - i, H - 10 + i, red);
                }
                bx - 2
            }
        };

        if self.banner.1 > 0 && self.dead.is_none() && self.pause.is_none() {
            cv.text_centered(24, &self.banner.0, white, 2);
        }
        if self.tick < 300 && self.dead.is_none() && !self.menu && self.pause.is_none() {
            if pad() {
                cv.text(2, H - 14, "BOTTOM PUNCH  RIGHT BUILD", rgb(230, 230, 230), 1);
                cv.text(2, H - 7, "LEFT MENU  L/R ITEM  TOP TIER", rgb(230, 230, 230), 1);
            } else {
                let (punch, build) = (self.settings.hint(Action::Punch), self.settings.hint(Action::Build));
                cv.text(2, H - 14, &format!("{punch} PUNCH  {build} BUILD"), rgb(230, 230, 230), 1);
                cv.text(2, H - 7, "TAB BUILD MENU", rgb(230, 230, 230), 1);
            }
        } else if self.note.1 > 0 && self.pause.is_none() {
            // Up a line if it would run into the box on the right.
            let y = if 2 + self.note.0.len() as i32 * 4 > box_left - 2 { H - 17 } else { H - 7 };
            cv.text(2, y, &self.note.0, rgb(255, 200, 120), 1);
        }
        if self.esc > 0 {
            cv.text_centered(H - 22, if pad() { "HOLD START TO QUIT" } else { "HOLD ESC TO QUIT" }, white, 1);
        }
        if self.menu {
            self.draw_menu(cv);
        }
        if let Some(sel) = self.bench {
            self.draw_bench(cv, sel);
        }
        if let Some(t) = self.dead {
            cv.darken(0, 0, W, H);
            cv.text_centered(18, "YOU DIED", rgb(230, 50, 60), 2);
            let n = self.nights;
            cv.text_centered(36, &format!("SURVIVED {} NIGHT{}", n, if n == 1 { "" } else { "S" }), rgb(220, 220, 220), 1);
            cv.text_centered(44, &format!("ZOMBIES PUNCHED OUT: {}", self.kills), rgb(220, 220, 220), 1);
            if t > 45 {
                cv.text_centered(60, if pad() { "BOTTOM TO RESPAWN" } else { "ENTER TO RESPAWN" }, rgb(255, 230, 120), 1);
            }
        }
    }

    /// Build menu: a full-screen grid of RECIPES, with the selected one described underneath.
    fn draw_menu(&self, cv: &mut Canvas) {
        let dim = rgb(150, 150, 170);
        cv.fill(0, 0, W, H, rgb(20, 18, 30));

        // Category tabs. Q and E on a keyboard, L and R on a handheld.
        let cat = RECIPES[self.selected].cat;
        let widths: Vec<i32> = CATEGORIES.iter().map(|c| c.len() as i32 * 4 + 5).collect();
        let (prev, next) = if pad() { ("L", "R") } else { ("Q", "E") };
        let mut x = (W - widths.iter().sum::<i32>() - 2 * (CATEGORIES.len() as i32 - 1)) / 2;
        cv.text(x - 9, 3, prev, dim, 1);
        for (c, (name, w)) in CATEGORIES.iter().zip(&widths).enumerate() {
            let on = c == cat as usize;
            cv.fill(x, 1, *w, 9, if on { rgb(70, 60, 100) } else { rgb(36, 32, 52) });
            if on {
                cv.fill(x, 9, *w, 1, rgb(255, 220, 90));
            }
            cv.text(x + 3, 3, name, if on { rgb(255, 220, 90) } else { dim }, 1);
            x += w + 2;
        }
        cv.text(x + 4, 3, next, dim, 1);

        // This category's lines as columns, each with its higher tiers stacked under it. The base
        // carries the line's number key.
        let (cols, _, sel_row) = self.menu_items();
        let all = lines();
        let x0 = (W - MENU_COLS as i32 * MENU_CELL) / 2;
        let y0 = 12;
        let scroll = menu_scroll(sel_row);
        for (col, line) in cols.iter().enumerate().take(MENU_COLS) {
            for (row, &i) in line.iter().enumerate().skip(scroll).take(MENU_ROWS) {
                let rec = &RECIPES[i];
                let (cx, cy) = (x0 + col as i32 * MENU_CELL, y0 + (row - scroll) as i32 * MENU_CELL);
                draw_cell(cv, cx, cy, i == self.selected, rec.art(), !self.unlocked(rec) || !rec.affordable(&self.inv));
                if row == 0 {
                    if let Some(k) = all.iter().position(|l| l[0] == i).filter(|&k| k < 9) {
                        cv.text(cx + 2, cy + 2, &(k + 1).to_string(), dim, 1);
                    }
                }
            }
        }

        draw_scroll_marks(cv, scroll, cols.iter().map(|l| l.len()).max().unwrap_or(0));

        let rec = &RECIPES[self.selected];
        if self.unlocked(rec) {
            self.draw_details(cv, rec.name(), Some(rec.cost), rec.desc);
        } else {
            self.draw_details(cv, rec.name(), Some(rec.cost), &Self::unlock_hint(rec));
        }
    }

    /// Bottom strip of the build menu and toolbench: name, cost (None = owned) and a line of text.
    fn draw_details(&self, cv: &mut Canvas, name: &str, cost: Option<&[(Res, u32)]>, desc: &str) {
        let y = 12 + MENU_ROWS as i32 * MENU_CELL + 2;
        cv.fill(0, y - 1, W, 1, rgb(60, 54, 84));
        let ok = cost.is_none_or(|c| affordable(c, &self.inv));
        cv.text(4, y + 2, name, if ok { rgb(255, 255, 255) } else { rgb(255, 120, 110) }, 1);
        match cost {
            Some(cost) => {
                let w: i32 = cost.iter().map(|&(_, n)| 11 + n.to_string().len() as i32 * 4).sum();
                self.draw_cost(cv, W - w - 2, y + 2, cost);
            }
            None => cv.text(W - 22, y + 2, "OWNED", rgb(120, 220, 120), 1),
        }
        cv.text(4, y + 9, desc, rgb(150, 150, 170), 1);
    }

    /// Toolbench: the tools you can make, in the same grid style as the build menu.
    fn draw_bench(&self, cv: &mut Canvas, sel: usize) {
        let dim = rgb(150, 150, 170);
        cv.fill(0, 0, W, H, rgb(20, 18, 30));
        cv.text(4, 3, "TOOLBENCH", rgb(255, 220, 90), 1);
        let make = if pad() {
            "RIGHT MAKE  LEFT CLOSE".to_string()
        } else {
            format!("{} MAKE  TAB CLOSE", self.settings.hint(Action::Build))
        };
        cv.text(W - 1 - make.len() as i32 * 4, 3, &make, dim, 1);
        let x0 = (W - MENU_COLS as i32 * MENU_CELL) / 2;
        let scroll = menu_scroll(TOOLS[sel].tier as usize - 1);
        for (i, t) in TOOLS.iter().enumerate() {
            let (col, row) = (t.kind as i32, t.tier as i32 - 1 - scroll as i32);
            if !(0..MENU_ROWS as i32).contains(&row) {
                continue;
            }
            let (cx, cy) = (x0 + col * MENU_CELL, 12 + row * MENU_CELL);
            let owned = self.owns(t);
            let locked = self.tools[t.kind as usize] + 1 < t.tier;
            draw_cell(cv, cx, cy, i == sel, (t.icon, 1, 1), !owned && (locked || !affordable(t.cost, &self.inv)));
            if owned {
                cv.fill(cx + 2, cy + 2, 3, 3, rgb(120, 220, 120));
            }
        }
        draw_scroll_marks(cv, scroll, TOOLS.iter().map(|t| t.tier as usize).max().unwrap_or(0));
        let t = &TOOLS[sel];
        let desc = if self.note.1 > 0 { self.note.0.as_str() } else { t.desc };
        self.draw_details(cv, t.name, (!self.owns(t)).then_some(t.cost), desc);
    }
}

/// First visible row of a MENU_ROWS-tall grid so that row `sel` is in view (as low as it goes).
fn menu_scroll(sel: usize) -> usize {
    sel.saturating_sub(MENU_ROWS - 1)
}

/// Little arrows right of the menu grid when tiers are scrolled off above or below.
fn draw_scroll_marks(cv: &mut Canvas, scroll: usize, rows: usize) {
    let x = (W + MENU_COLS as i32 * MENU_CELL) / 2;
    let c = rgb(255, 220, 90);
    if scroll > 0 {
        cv.pixel(x + 1, 13, c);
        cv.fill(x, 14, 3, 1, c);
    }
    if rows > scroll + MENU_ROWS {
        let y = 12 + MENU_ROWS as i32 * MENU_CELL - 3;
        cv.fill(x, y, 3, 1, c);
        cv.pixel(x + 1, y + 1, c);
    }
}

/// "A" or "AN" for a word in capitals.
fn a_or_an(word: &str) -> &'static str {
    if word.starts_with(['A', 'E', 'I', 'O', 'U']) { "AN" } else { "A" }
}

/// One build-menu / toolbench cell: art standing on the bottom (up to 2x2 blocks fits), a yellow
/// frame when selected, dimmed when you can't afford it.
fn draw_cell(cv: &mut Canvas, cx: i32, cy: i32, sel: bool, (id, bw, bh): (usize, i32, i32), dimmed: bool) {
    cv.fill(cx + 1, cy + 1, MENU_CELL - 2, MENU_CELL - 2, if sel { rgb(70, 60, 100) } else { rgb(36, 32, 52) });
    if sel {
        let c = rgb(255, 220, 90);
        cv.fill(cx, cy, MENU_CELL, 1, c);
        cv.fill(cx, cy + MENU_CELL - 1, MENU_CELL, 1, c);
        cv.fill(cx, cy, 1, MENU_CELL, c);
        cv.fill(cx + MENU_CELL - 1, cy, 1, MENU_CELL, c);
    }
    cv.sprite_big(id, bw, bh, cx + (MENU_CELL - bw * 8) / 2, cy + MENU_CELL - 2 - bh * 8, false);
    if dimmed {
        cv.darken(cx + 1, cy + 1, MENU_CELL - 2, MENU_CELL - 2);
    }
}

fn draw_cracks(cv: &mut Canvas, sx: i32, sy: i32, level: u32) {
    const CRACKS: [&[(i32, i32)]; 3] = [
        &[(3, 2), (4, 3), (4, 4)],
        &[(3, 2), (4, 3), (4, 4), (5, 5), (2, 5), (3, 4), (6, 2)],
        &[(3, 2), (4, 3), (4, 4), (5, 5), (2, 5), (3, 4), (6, 2), (1, 3), (5, 6), (6, 4), (2, 1)],
    ];
    for &(x, y) in CRACKS[(level - 1) as usize] {
        cv.pixel(sx + x, sy + y, rgb(30, 25, 35));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{CATAPULT, WALL};

    /// Cleared ground with a turret at (0,0), a zombie 5 tiles east, and optionally a wall
    /// between them. Ammo: 10 of everything.
    fn range(turret: Tile, wall: bool) -> Game {
        let mut g = Game::new(7, None);
        for y in -8..=8 {
            for x in -8..=8 {
                g.world.set(x, y, GRASS);
            }
        }
        g.world.set(0, 0, turret);
        if wall {
            g.world.set(2, 0, WALL);
        }
        (g.x, g.y) = tile_center(0, 6);
        g.maintain();
        g.turrets[0].cooldown = 0;
        let (x, y) = tile_center(5, 0);
        g.zombies.push(Zombie::new(x, y, 3, false));
        g.inv = [10; RES_COUNT];
        g
    }

    fn fly(g: &mut Game) {
        for _ in 0..60 {
            g.update_projectiles();
        }
    }

    /// Run a whole night of spawning around the player at the origin; returns zombies risen.
    fn night_spawns(torches: bool) -> usize {
        night_spawns_on(1, torches)
    }

    fn night_spawns_on(day: u64, torches: bool) -> usize {
        night_at(day, torches, 0.0).zombies.len()
    }

    /// A whole night of spawning on `day`, with the player `dist` pixels east of spawn.
    fn night_at(day: u64, torches: bool, dist: f32) -> Game {
        let mut g = Game::new(7, None);
        g.x += dist;
        if torches {
            // Twelve torches on a 14-tile ring cover the whole 12-16 tile spawn band.
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                g.world.set((a.cos() * 14.0) as i32, (a.sin() * 14.0) as i32, crate::content::TORCH);
            }
            g.maintain();
        }
        for t in SPAWN_START..DAWN {
            g.tick = (day - 1) * DAY_LEN + t;
            g.spawn_zombies();
        }
        g
    }

    #[test]
    fn floors_go_under_built_things_but_not_natural_ones() {
        use crate::content::{TOOLBENCH, TORCH, TREE, WOOD_FLOOR};
        let mut g = Game::new(7, None);
        g.inv = [10; RES_COUNT];
        g.selected = RECIPES.iter().position(|r| r.tile == WOOD_FLOOR).unwrap();
        (g.x, g.y) = tile_center(0, 0);
        g.face = DIRS.iter().position(|&d| d == (1, 0)).unwrap();
        let lay = |g: &mut Game, t: Tile| {
            g.world.set(1, 0, t);
            g.world.set_ground(1, 0, GRASS);
            g.do_build();
            (g.world.get(1, 0), g.world.ground(1, 0))
        };
        assert_eq!(lay(&mut g, TORCH), (TORCH, WOOD_FLOOR));
        assert_eq!(lay(&mut g, TOOLBENCH), (TOOLBENCH, WOOD_FLOOR));
        assert!(g.bench.is_none(), "laying the floor doesn't open the bench");
        assert_eq!(lay(&mut g, TREE), (TREE, GRASS));
        // Laying a floor under a cracked torch leaves it cracked, and the floor stays when it breaks.
        g.world.set(1, 0, TORCH);
        g.world.set_ground(1, 0, GRASS);
        g.world.hit(1, 0, 1);
        g.world.set_ground(1, 0, WOOD_FLOOR);
        assert_eq!(g.world.damage(1, 0), 1);
        while g.world.get(1, 0) != GRASS {
            g.damage_tile(1, 0, true);
        }
        assert_eq!(g.world.ground(1, 0), WOOD_FLOOR);
    }

    #[test]
    fn b_repairs_damaged_buildings_for_a_share_of_their_cost() {
        use crate::content::{TREE, WALL, WOOD_FLOOR};
        let mut g = Game::new(7, None);
        (g.x, g.y) = tile_center(0, 0);
        g.face = DIRS.iter().position(|&d| d == (1, 0)).unwrap();
        g.selected = RECIPES.iter().position(|r| r.tile == WALL).unwrap();
        let wall = tile(WALL);
        g.world.set(1, 0, WALL);
        g.world.set_ground(1, 0, GRASS);
        assert!(matches!(g.plan(), Plan::Nothing), "a wall can't go on a wall");
        g.world.hit(1, 0, wall.hp / 2);
        let Plan::Repair { id, cost } = g.plan() else { panic!("a cracked wall should be repairable") };
        assert_eq!(id, WALL);
        assert!(matches!(cost[..], [(Res::Stone, 1)]));
        g.inv = [0; RES_COUNT];
        g.do_build();
        assert!(g.world.damage(1, 0) > 0, "no stone, no repair");
        g.inv[Res::Stone as usize] = 1;
        g.do_build();
        assert_eq!((g.world.damage(1, 0), g.inv[Res::Stone as usize]), (0, 0));
        // A cracked floor with nothing on it is repairable too; natural things never are.
        g.world.set(1, 0, GRASS);
        g.world.set_ground(1, 0, WOOD_FLOOR);
        g.world.hit(1, 0, 1);
        assert!(matches!(g.plan(), Plan::Repair { id: WOOD_FLOOR, .. }));
        g.world.set(1, 0, TREE);
        g.world.hit(1, 0, 1);
        assert!(matches!(g.plan(), Plan::Nothing));
    }

    #[test]
    fn iron_upgrades_unlock_with_an_iron_tool_and_cost_the_difference() {
        use crate::content::{DOOR, IRON_DOOR, IRON_WALL, TORCH, WALL, WOOD_FLOOR};
        let mut g = Game::new(7, None);
        (g.x, g.y) = tile_center(0, 0);
        g.face = DIRS.iter().position(|&d| d == (1, 0)).unwrap();
        g.inv = [10; RES_COUNT];
        let pick = |t: Tile| RECIPES.iter().position(|r| r.tile == t).unwrap();
        g.world.set(1, 0, WALL);
        g.world.set_ground(1, 0, WOOD_FLOOR);
        g.selected = pick(WALL);
        assert!(matches!(g.plan(), Plan::Nothing), "locked before any iron tool");
        g.selected = pick(IRON_WALL);
        g.do_build();
        assert_eq!(g.world.get(1, 0), WALL);
        g.tools[Tool::Sword as usize] = 2; // any iron tool unlocks the iron tier
        for sel in [WALL, IRON_WALL] {
            g.selected = pick(sel);
            let Plan::Upgrade { to, cost } = g.plan() else { panic!("{sel}: should offer an upgrade") };
            assert_eq!(RECIPES[to].tile, IRON_WALL);
            assert!(matches!(cost[..], [(Res::Iron, 2)]), "pays only the difference");
        }
        g.selected = pick(TORCH);
        assert!(matches!(g.plan(), Plan::Nothing), "other selections don't upgrade it");
        // A cracked wall gets repaired first, then upgraded.
        g.selected = pick(WALL);
        g.world.hit(1, 0, 3);
        assert!(matches!(g.plan(), Plan::Repair { .. }));
        g.do_build();
        g.do_build();
        assert_eq!((g.world.get(1, 0), g.world.ground(1, 0)), (IRON_WALL, WOOD_FLOOR), "the floor stays");
        assert_eq!(g.inv[Res::Iron as usize], 8);
        assert!(matches!(g.plan(), Plan::Nothing), "nothing above iron yet");
        // Doors upgrade the same way.
        g.world.set(1, 0, DOOR);
        g.selected = pick(IRON_DOOR);
        g.do_build();
        assert_eq!((g.world.get(1, 0), g.inv[Res::Iron as usize]), (IRON_DOOR, 6));
    }

    #[test]
    fn buildings_never_refund_more_than_they_cost() {
        // Breaking a building (even one reached by upgrading, which costs base + difference >= the
        // upgrade's own price) must never give back more than was paid.
        for r in RECIPES {
            for &(res, n) in tile(r.tile).drops {
                let paid = r.cost.iter().find(|c| c.0 == res).map_or(0, |c| c.1);
                assert!(n <= paid, "{} refunds {n} of a resource it costs {paid} of", r.name());
            }
        }
    }

    #[test]
    fn tiers_sit_under_their_base_and_fit_the_menu() {
        use crate::content::{ADAMANT_WALL, COBALT_WALL, GOLD_WALL, IRON_WALL, SILVER_WALL, WALL};
        let all = lines();
        assert_eq!(all.iter().map(|l| l.len()).sum::<usize>(), RECIPES.len(), "every recipe in one line");
        let wall = all.iter().find(|l| RECIPES[l[0]].tile == WALL).unwrap();
        assert_eq!(
            wall.iter().map(|&i| RECIPES[i].tile).collect::<Vec<_>>(),
            [WALL, IRON_WALL, SILVER_WALL, GOLD_WALL, COBALT_WALL, ADAMANT_WALL]
        );
        // Each tier up a line unlocks one tool tier later (scrolling shows the rest).
        for l in &all {
            assert!(l.windows(2).all(|w| RECIPES[w[1]].tier > RECIPES[w[0]].tier), "{}", RECIPES[l[0]].name());
        }
        for (c, _) in CATEGORIES.iter().enumerate() {
            let cols: Vec<_> = all.iter().filter(|l| RECIPES[l[0]].cat as usize == c).collect();
            assert!(cols.len() <= MENU_COLS, "category {c} has more lines than menu columns");
            assert!(cols.iter().all(|l| l.iter().all(|&i| RECIPES[i].cat as usize == c)), "a line spans categories");
        }
    }

    #[test]
    fn number_keys_cycle_unlocked_tiers_and_the_menu_moves_down_a_line() {
        use crate::content::{DOOR, IRON_DOOR, IRON_WALL, WALL};
        let mut g = Game::new(7, None);
        g.pause = None;
        let press = |g: &mut Game, k: u16| {
            g.update(&Input::tap(k));
        };
        let sel = |g: &Game| RECIPES[g.selected].tile;
        press(&mut g, NUM1);
        assert_eq!(sel(&g), WALL);
        press(&mut g, NUM1);
        assert_eq!(sel(&g), WALL, "iron is locked, so 1 stays on the wall");
        g.tools[Tool::Pick as usize] = 2;
        press(&mut g, NUM1);
        assert_eq!(sel(&g), IRON_WALL);
        press(&mut g, NUM1);
        assert_eq!(sel(&g), WALL, "wraps back to the base");
        press(&mut g, NUM1 + 1);
        assert_eq!(sel(&g), DOOR, "2 is the door; iron wall took no number of its own");
        // In the menu: down from the door to the iron door, then left to the iron wall.
        press(&mut g, 16); // Q
        assert!(g.menu);
        press(&mut g, 31); // S
        assert_eq!(sel(&g), IRON_DOOR);
        press(&mut g, 30); // A
        assert_eq!(sel(&g), IRON_WALL, "sideways keeps the tier row");
        press(&mut g, 17); // W
        assert_eq!(sel(&g), WALL);
        press(&mut g, 17); // W
        assert_eq!(sel(&g), WALL, "top of the line");
    }

    #[test]
    fn shoulders_change_build_line_and_x_cycles_tier() {
        use crate::content::{IRON_WALL, WALL};
        let mut g = Game::new(7, None);
        g.pause = None;
        let line_of = |g: &Game| lines().iter().position(|l| l.contains(&g.selected)).unwrap();
        assert_eq!(line_of(&g), 0);
        g.update(&Input::tap(109)); // R, next line
        assert_eq!(line_of(&g), 1);
        g.update(&Input::tap(104)); // L, previous line
        assert_eq!(line_of(&g), 0);
        g.update(&Input::tap(NUM1));
        assert_eq!(RECIPES[g.selected].tile, WALL);
        g.tools[Tool::Pick as usize] = 2;
        g.update(&Input::tap(33)); // X, cycle tier
        assert_eq!(RECIPES[g.selected].tile, IRON_WALL);
    }

    #[test]
    fn toolbench_grid_is_one_column_per_line() {
        for (i, t) in TOOLS.iter().enumerate() {
            assert!((t.kind as usize) < MENU_COLS && t.tier >= 1, "{} off the grid", t.name);
            assert!(TOOLS.iter().take(i).all(|u| (u.kind, u.tier) != (t.kind, t.tier)), "two tools share a cell");
        }
        let mut g = Game::new(7, None);
        g.pause = None;
        g.bench = Some(0); // stone pickaxe
        let name = |g: &Game| TOOLS[g.bench.unwrap()].name;
        let (d, u, r) = (g.keys.down[0], g.keys.up[0], g.keys.right[0]);
        let steps = [
            (d, "IRON PICKAXE"), (r, "IRON AXE"), (d, "SILVER AXE"), (d, "GOLD AXE"), (d, "COBALT AXE"),
            (d, "ADAMANT AXE"), (d, "ADAMANT AXE"), (u, "COBALT AXE"),
        ];
        for (key, want) in steps {
            g.update(&Input::tap(key));
            assert_eq!(name(&g), want);
        }
        // Six tiers in three rows: the grid scrolls so the selected tier stays in view.
        assert_eq!(menu_scroll(TOOLS[g.bench.unwrap()].tier as usize - 1), 2);
        assert_eq!(menu_scroll(0), 0);
    }

    #[test]
    fn silver_needs_an_iron_pickaxe_and_unlocks_the_next_tier() {
        use crate::content::{IRON_WALL, SILVER_ORE, SILVER_WALL};
        let mut g = Game::new(7, None);
        (g.x, g.y) = tile_center(0, 0);
        g.face = DIRS.iter().position(|&d| d == (1, 0)).unwrap();
        g.world.set(1, 0, SILVER_ORE);
        g.tools[Tool::Pick as usize] = 1;
        g.damage_tile(1, 0, true);
        assert_eq!(g.world.get(1, 0), SILVER_ORE);
        assert_eq!(g.note.0, "SILVER ORE NEEDS AN IRON PICKAXE");
        g.tools[Tool::Pick as usize] = 2;
        let (_, got) = break_it(&mut g, 1, 0);
        assert_eq!(got[Res::Silver as usize], 3, "1 silver +2 from the iron pickaxe");
        // Silver walls upgrade iron ones once you've made a silver tool.
        g.inv = [10; RES_COUNT];
        g.world.set(1, 0, IRON_WALL);
        g.selected = RECIPES.iter().position(|r| r.tile == IRON_WALL).unwrap();
        assert!(matches!(g.plan(), Plan::Nothing), "silver is locked");
        g.tools[Tool::Axe as usize] = 3;
        let Plan::Upgrade { to, cost } = g.plan() else { panic!("should offer silver") };
        assert_eq!(RECIPES[to].tile, SILVER_WALL);
        assert!(matches!(cost[..], [(Res::Silver, 2)]));
        g.selected = RECIPES.iter().position(|r| r.tile == crate::content::WALL).unwrap();
        assert!(matches!(g.plan(), Plan::Upgrade { .. }), "anything in the wall line upgrades it");
        g.do_build();
        assert_eq!(g.world.get(1, 0), SILVER_WALL);
        assert!(matches!(g.plan(), Plan::Nothing), "top of the line");
    }

    #[test]
    fn settings_page_changes_volume_and_rebinds_keys() {
        let mut g = Game::open(None, 3);
        let tap = |g: &mut Game, k: u16| assert!(g.update(&Input::tap(k)));
        let (s, enter, esc) = (31, 28, 1); // S, Enter, Esc
        tap(&mut g, s);
        tap(&mut g, s);
        tap(&mut g, enter); // SETTINGS
        assert!(g.pause.as_ref().unwrap().settings.is_some());
        assert!(g.music().is_some(), "title music keeps playing in settings");
        // Sound is at full; left turns it down (and beeps), music likewise.
        tap(&mut g, 30);
        assert_eq!(g.settings.sound, MAX_VOL - 1);
        assert!(g.sounds.iter().any(|q| audio::same(q.0, sfx::PICKUP)));
        tap(&mut g, s);
        tap(&mut g, 30);
        tap(&mut g, 30);
        assert_eq!(g.settings.music, MAX_VOL - 2);
        // Rebind PUNCH (row 6) to F; Esc while waiting cancels, a reserved key is refused.
        for _ in 0..5 {
            tap(&mut g, s);
        }
        tap(&mut g, enter);
        tap(&mut g, esc);
        assert_eq!(g.settings.binds[Action::Punch as usize], [57, 36]);
        assert!(g.pause.as_ref().unwrap().settings.is_some(), "Esc only cancelled the rebind");
        tap(&mut g, enter);
        tap(&mut g, 4); // the 3 key picks build items
        assert_eq!(g.settings.binds[Action::Punch as usize], [57, 36]);
        tap(&mut g, enter);
        tap(&mut g, 33); // F
        assert_eq!(g.keys.punch, [33, 28]);
        // The 'up' key still moves the cursor; Esc leaves settings, then the title menu.
        tap(&mut g, esc);
        assert!(g.pause.as_ref().unwrap().settings.is_none());
        assert_eq!(g.pause.as_ref().unwrap().sel, 2);
        tap(&mut g, 17);
        tap(&mut g, 17);
        tap(&mut g, 33); // F now starts the game
        assert!(g.pause.is_none());
        // A new world keeps the settings.
        g.new_world();
        assert_eq!(g.keys.punch, [33, 28]);
        assert_eq!(g.settings.music, MAX_VOL - 2);
    }

    #[test]
    fn title_music_only_on_the_title_screen() {
        let mut g = Game::open(None, 3);
        assert!(g.music().is_some(), "the title screen plays music");
        g.pause = None;
        assert!(g.music().is_none(), "no music in the game");
        g.pause = Some(PauseMenu { title: false, sel: 0, confirm: false, settings: None });
        assert!(g.music().is_none(), "no music on the pause menu");
    }

    #[test]
    fn every_tenth_night_is_a_swarm() {
        let (calm, swarm) = (night_spawns_on(9, false), night_spawns_on(10, false));
        assert_eq!(swarm, calm * SWARM_MULT as usize + SWARM_EXTRA as usize);
        assert_eq!(night_spawns_on(11, false), calm);
        assert_eq!(night_spawns_on(20, false), swarm);
        assert_eq!(night_spawns_on(10, true), 0, "torches still hold a swarm off");
    }

    #[test]
    fn the_hud_warns_of_a_swarm_the_day_before_and_the_day_of() {
        let mut g = Game::new(7, None);
        let at = |g: &mut Game, day: u64, phase: u64| {
            g.tick = (day - 1) * DAY_LEN + phase;
            g.swarm_warning().map(|w| w.0)
        };
        assert_eq!(at(&mut g, 8, 100), None);
        assert_eq!(at(&mut g, 8, DAWN + 10), Some("SWARM TOMORROW"), "morning after night 8");
        assert_eq!(at(&mut g, 9, 100), Some("SWARM TOMORROW"));
        assert_eq!(at(&mut g, 9, SPAWN_START), None, "not during night 9");
        assert_eq!(at(&mut g, 9, DAWN + 10), Some("SWARM TONIGHT"), "morning after night 9");
        assert_eq!(at(&mut g, 10, DUSK), Some("SWARM TONIGHT"));
        assert_eq!(at(&mut g, 10, SPAWN_START), None, "the clock says SWARM by then");
        assert_eq!(at(&mut g, 10, DAWN + 10), None, "the swarm is over");
        assert_eq!(at(&mut g, 20, 100), Some("SWARM TONIGHT"));
    }

    #[test]
    fn brutes_only_come_with_swarms_past_the_home_tier() {
        let brutes = |g: &Game| g.zombies.iter().filter(|z| z.brute).count();
        let tier_px = |t: f32| (t - 1.0) * crate::world::TIER_TILES * 8.0 + 40.0;
        assert_eq!(tier(tier_px(1.0), 0.0), 1);
        assert_eq!(tier(tier_px(2.0), 0.0), 2);
        assert_eq!(brutes(&night_at(10, false, tier_px(1.0))), 0, "not at home");
        assert_eq!(brutes(&night_at(9, false, tier_px(2.0))), 0, "not on ordinary nights");
        let g = night_at(10, false, tier_px(2.0));
        assert_eq!(brutes(&g), 1);
        assert!(g.zombies.iter().filter(|z| z.brute).all(|z| z.hp == brute_hp(tier(z.x, z.y))));
        assert_eq!(brutes(&night_at(10, false, tier_px(4.0))), 2, "more further out");
    }

    /// A brute walks straight at ballistae of kind `kind` on `tiles` (relative to a spot out in
    /// danger tier `t`) along y = `y`, from just inside the range of the nearest; returns its
    /// starting health and its health when it touches them (or when it dies).
    fn brute_vs_ballistae(kind: Tile, t: u64, tiles: &[(i32, i32)], y: f32) -> (i32, i32) {
        let ox = (t as i32 - 1) * crate::world::TIER_TILES as i32 + 15; // tiles ox-12..ox+16 stay in tier t
        let mut g = Game::new(7, None);
        g.tick = SPAWN_START + 100; // dark: no daylight burning
        g.inv = [999; RES_COUNT];
        for tx in ox - 12..=ox + 16 {
            for ty in -4..=5 {
                g.world.set(tx, ty, GRASS);
            }
        }
        for &(tx, ty) in tiles {
            g.world.set(ox + tx, ty, kind);
        }
        (g.x, g.y) = (ox as f32 * 8.0 - 80.0, y); // behind them, so the shots lead the right way
        g.maintain();
        for ts in &mut g.turrets {
            ts.cooldown = 0; // long built and idle, not just placed
        }
        let range = tile(kind).turret.as_ref().unwrap().range;
        let start = tiles.iter().map(|&(tx, ty)| {
            let (cx, cy) = tile_center(ox + tx, ty);
            cx + (range * range - (y - cy).powi(2)).sqrt()
        });
        let x = start.fold(f32::MIN, f32::max) - 0.01;
        assert_eq!(tier(x, y), t);
        let hp = brute_hp(t);
        g.zombies.push(Zombie::new(x, y, hp, true));
        let wall = (ox + 1) as f32 * 8.0; // the ballistae's east edge
        while g.zombies[0].hp > 0 && g.zombies[0].x - HALF > wall {
            g.zombies[0].x -= g.zombies[0].speed();
            g.update_turrets();
            g.update_projectiles();
        }
        (hp, g.zombies[0].hp)
    }

    #[test]
    fn brutes_take_two_of_the_tiers_ballistae_to_stop() {
        for t in 2..=BRUTE_SIZED_BY.len() as u64 + 1 {
            let kind = brute_ballista(t);
            let (name, dmg) = (tile(kind).name, tile(kind).turret.as_ref().unwrap().damage);
            // One ballista lands half its health before it arrives...
            let (hp, left) = brute_vs_ballistae(kind, t, &[(0, 0)], 4.0);
            assert_eq!(left, hp / 2, "tier {t}: one {name} does half of {hp}");
            // ...and two side by side only just kill it: one shot fewer each and it gets through.
            let (hp, left) = brute_vs_ballistae(kind, t, &[(0, 0), (0, 1)], 8.0);
            assert!(left <= 0 && left > -2 * dmg, "tier {t}: two {name}s barely stop it ({left} of {hp} left)");
        }
        assert_eq!(brute_ballista(1), BALLISTA);
        assert_eq!(brute_ballista(3), IRON_BALLISTA);
        assert_eq!(brute_ballista(12), ADAMANT_BALLISTA);
    }

    #[test]
    fn brutes_bite_and_claw_harder() {
        // A zombie or brute pressed against a wall east of it, with the player on the far side.
        let run = |brute: bool, ticks: u64| {
            let mut g = Game::new(7, None);
            g.tick = SPAWN_START + 100;
            for tx in -4..=8 {
                for ty in -4..=4 {
                    g.world.set(tx, ty, GRASS);
                }
            }
            for ty in -4..=4 {
                g.world.set(2, ty, WALL);
            }
            (g.x, g.y) = tile_center(4, 0);
            let (zx, zy) = tile_center(1, 0);
            g.zombies.push(Zombie::new(zx, zy, 99, brute));
            for _ in 0..ticks {
                g.update_zombies();
            }
            g.world.damage(2, 0)
        };
        let (z, b) = (run(false, 200), run(true, 200));
        assert!(z > 0 && b >= 2 * z, "brute clawed {b}, zombie {z}");

        let bite = |brute: bool| {
            let mut g = Game::new(7, None);
            g.tick = SPAWN_START + 100;
            g.zombies.push(Zombie::new(g.x + 2.0, g.y, 99, brute));
            g.update_zombies();
            MAX_HP - g.hp
        };
        assert_eq!((bite(false), bite(true)), (1, BRUTE_BITE));
    }

    #[test]
    fn brutes_get_tougher_every_tier_out_to_the_cap() {
        for t in 2..BRUTE_GROWTH_CAP {
            assert!(brute_hp(t + 1) > brute_hp(t), "tier {} ({}) vs {t} ({})", t + 1, brute_hp(t + 1), brute_hp(t));
        }
        assert_eq!(brute_hp(BRUTE_GROWTH_CAP + 5), brute_hp(BRUTE_GROWTH_CAP));
        assert!(brute_hp(2) >= 40, "even the first brutes soak up plenty");
    }

    #[test]
    fn torches_stop_zombies_rising_nearby() {
        assert!(night_spawns(false) > 0);
        assert_eq!(night_spawns(true), 0);
    }

    /// Punches to break (tx, ty) and what it dropped.
    fn break_it(g: &mut Game, tx: i32, ty: i32) -> (u32, [u32; RES_COUNT]) {
        let before = g.inv;
        let mut punches = 0;
        while g.world.get(tx, ty) != GRASS {
            g.damage_tile(tx, ty, true);
            punches += 1;
        }
        (punches, std::array::from_fn(|i| g.inv[i] - before[i]))
    }

    fn with_tools(tools: bool) -> Game {
        let mut g = Game::new(7, None);
        g.inv = [150, 150, 0, 0, 0, 0, 0];
        if tools {
            for (i, t) in TOOLS.iter().enumerate() {
                if t.tier == 1 {
                    assert!(g.craft(i));
                }
            }
            assert_eq!(g.inv, [0; RES_COUNT], "each stone tool costs 50 wood and 50 stone");
        }
        for (x, t) in [(0, crate::content::ROCK), (1, crate::content::TREE), (2, crate::content::WALL)] {
            g.world.set(x, 0, t);
        }
        g
    }

    #[test]
    fn tools_speed_up_and_add_to_natural_drops() {
        let (stone, wood) = (Res::Stone as usize, Res::Wood as usize);
        let mut g = with_tools(false);
        assert_eq!(break_it(&mut g, 0, 0), (3, [2, 0, 0, 0, 0, 0, 0]), "rock by hand");
        assert_eq!(break_it(&mut g, 1, 0), (4, [0, 3, 0, 0, 0, 0, 0]), "tree by hand");
        let mut g = with_tools(true);
        let (p, d) = break_it(&mut g, 0, 0);
        assert_eq!((p, d[stone]), (2, 3), "rock with a pickaxe");
        let (p, d) = break_it(&mut g, 1, 0);
        assert_eq!((p, d[wood]), (2, 4), "tree with an axe");
        // Faster on your own walls, but no bonus refund (no free stone from wall loops).
        let (p, d) = break_it(&mut g, 2, 0);
        assert_eq!((p, d[stone]), (2, 1));
    }

    #[test]
    fn iron_tools_need_the_stone_tool_and_iron() {
        use crate::content::{IRON_ORE, ROCK, TREE};
        let iron_pick = TOOLS.iter().position(|t| t.name == "IRON PICKAXE").unwrap();
        let mut g = Game::new(7, None);
        g.inv = [500, 500, 500, 0, 0, 0, 0];
        assert!(!g.craft(iron_pick), "needs the stone pickaxe first");
        // Bare hands can't mine ore at all.
        g.world.set(0, 0, IRON_ORE);
        for _ in 0..20 {
            g.damage_tile(0, 0, true);
        }
        assert_eq!((g.world.get(0, 0), g.inv[Res::Iron as usize]), (IRON_ORE, 500));
        let mut g = with_tools(true);
        g.inv = [20, 20, 39, 0, 0, 0, 0];
        assert!(!g.craft(iron_pick), "39 iron isn't enough");
        g.inv = [20, 20, 40, 0, 0, 0, 0];
        assert!(g.craft(iron_pick));
        assert_eq!(g.inv, [0; RES_COUNT]);
        assert_eq!(g.tools[crate::content::Tool::Pick as usize], 2);
        for (x, t) in [(0, ROCK), (1, IRON_ORE), (2, TREE)] {
            g.world.set(x, 0, t);
        }
        assert_eq!(break_it(&mut g, 0, 0), (1, [4, 0, 0, 0, 0, 0, 0]), "rock with an iron pickaxe");
        assert_eq!(break_it(&mut g, 1, 0), (2, [0, 0, 3, 0, 0, 0, 0]), "ore with an iron pickaxe");
        assert_eq!(break_it(&mut g, 2, 0), (2, [0, 4, 0, 0, 0, 0, 0]), "tree still uses the stone axe");
    }

    #[test]
    fn swords_hit_zombies_harder() {
        let hits_to_kill = |sword: u8| {
            let mut g = Game::new(7, None);
            for y in -8..=8 {
                for x in -8..=8 {
                    g.world.set(x, y, GRASS);
                }
            }
            g.tools[Tool::Sword as usize] = sword;
            g.zombies.push(Zombie::new(4.0, 4.0, 6, false));
            (g.x, g.y, g.face) = (g.zombies[0].x - 7.0, g.zombies[0].y, 3); // facing it, close by
            let mut n = 0;
            while g.zombies[0].hp > 0 {
                (g.x, g.y) = (g.zombies[0].x - 7.0, g.zombies[0].y); // follow the knockback
                g.do_punch();
                n += 1;
            }
            n
        };
        assert_eq!((hits_to_kill(0), hits_to_kill(1), hits_to_kill(2)), (6, 3, 2));
    }

    #[test]
    fn tools_are_made_once() {
        let mut g = with_tools(true);
        g.inv = [500; RES_COUNT];
        assert!(!g.craft(0), "already owned");
        assert_eq!(g.inv, [500; RES_COUNT]);
    }

    #[test]
    fn ballista_shoots_on_a_clear_line() {
        let mut g = range(BALLISTA, false);
        g.update_turrets();
        assert_eq!(g.projectiles.len(), 1);
        assert_eq!(g.inv[Res::Wood as usize], 9);
        fly(&mut g);
        assert!(g.zombies[0].hp <= 0, "bolt should hit");
    }

    #[test]
    fn metal_towers_shoot_and_outclass_the_wooden_ones() {
        use crate::content::*;
        let catapults = [CATAPULT, IRON_CATAPULT, SILVER_CATAPULT, GOLD_CATAPULT, COBALT_CATAPULT, ADAMANT_CATAPULT];
        let ballistae = [BALLISTA, IRON_BALLISTA, SILVER_BALLISTA, GOLD_BALLISTA, COBALT_BALLISTA, ADAMANT_BALLISTA];
        for line in [catapults, ballistae] {
            for pair in line.windows(2) {
                let (a, b) = (tile(pair[0]), tile(pair[1]));
                let (sa, sb) = (a.turret.as_ref().unwrap(), b.turret.as_ref().unwrap());
                assert!(sb.range > sa.range && sb.reload < sa.reload && sb.damage > sa.damage, "{}", b.name);
                assert!(sb.splash >= sa.splash && sb.arc == sa.arc && b.hp > a.hp, "{}", b.name);
            }
            for &t in &line[1..] {
                // Each fires and hits, same as the wooden tower in its line.
                let mut g = range(t, false);
                g.update_turrets();
                assert_eq!(g.projectiles.len(), 1, "{} fires", tile(t).name);
                fly(&mut g);
                assert!(g.zombies[0].hp < 3, "{} hits", tile(t).name);
                // Upgrades in place keep the turret going.
                assert!(RECIPES.iter().any(|r| r.tile == t && r.upgrades.is_some()));
            }
        }
    }

    #[test]
    fn each_metal_is_mined_with_the_pickaxe_before_it() {
        use crate::content::{ADAMANT_ORE, COBALT_ORE, GOLD_ORE, IRON_ORE, SILVER_ORE};
        let ores = [(IRON_ORE, Res::Iron), (SILVER_ORE, Res::Silver), (GOLD_ORE, Res::Gold), (COBALT_ORE, Res::Cobalt), (ADAMANT_ORE, Res::Adamant)];
        for (k, (ore, res)) in ores.into_iter().enumerate() {
            let need = k as u8 + 1; // stone pickaxe for iron, iron for silver, ...
            let mut g = Game::new(7, None);
            (g.x, g.y) = tile_center(0, 0);
            g.face = DIRS.iter().position(|&d| d == (1, 0)).unwrap();
            g.world.set(1, 0, ore);
            g.tools[Tool::Pick as usize] = need - 1;
            g.damage_tile(1, 0, true);
            assert_eq!(g.world.get(1, 0), ore, "{} needs a better pickaxe", tile(ore).name);
            let pick = TOOLS.iter().find(|t| t.kind == Tool::Pick && t.tier == need).unwrap();
            assert!(g.note.0.ends_with(pick.name), "{}", g.note.0);
            g.tools[Tool::Pick as usize] = need;
            let (_, got) = break_it(&mut g, 1, 0);
            assert_eq!(got[res as usize], 1 + pick.bonus, "{} with a {}", tile(ore).name, pick.name);
        }
    }

    #[test]
    fn ballista_holds_fire_behind_a_wall() {
        let mut g = range(BALLISTA, true);
        g.update_turrets();
        assert!(g.projectiles.is_empty());
        assert_eq!(g.inv[Res::Wood as usize], 10, "no ammo spent");
    }

    #[test]
    fn catapult_lobs_over_a_wall() {
        let mut g = range(CATAPULT, true);
        g.update_turrets();
        assert_eq!(g.projectiles.len(), 1);
        assert_eq!(g.inv[Res::Stone as usize], 9);
        fly(&mut g);
        assert!(g.zombies[0].hp < 3);
    }

    #[test]
    fn bolt_stops_on_a_wall_built_in_its_path() {
        let mut g = range(BALLISTA, false);
        g.update_turrets();
        g.world.set(2, 0, WALL);
        fly(&mut g);
        assert!(g.projectiles.is_empty());
        assert_eq!(g.zombies[0].hp, 3);
    }
}
