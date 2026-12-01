//! Evdev reader (no deps). Tracks held keys and keys pressed this frame.
//!
//! The Cardputer is a keyboard on a fixed device node. The Batocera/Knulli build
//! (`--features sdl`) does not read evdev: it polls the SDL game controller, and the d-pad
//! is the only move control. `NM_SWAP_AB=1` swaps punch and build.
#![cfg_attr(feature = "sdl", allow(dead_code))]
use std::fs::{File, OpenOptions};
#[cfg(not(feature = "sdl"))]
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const O_NONBLOCK: i32 = 0o4000;
const EV_SIZE: usize = 24; // struct input_event on 64-bit Linux
// EVIOCGBIT(EV_KEY, 96) and EVIOCGABS(0), from linux/input.h. Axis n is the base plus n.
const EVIOCGBIT_KEY: u64 = 0x8060_4521;
const EVIOCGABS0: u64 = 0x8018_4540;

const CARDPUTER: &[&str] = &[
    "/dev/input/by-path/platform-3f804000.i2c-event",
    "/dev/input/cardputer-zero-internal",
    "/dev/input/event3",
];

/// `NM_HANDHELD=1`, or a Batocera/Knulli system when the variable isn't set. `NM_HANDHELD=0`
/// forces the Cardputer keyboard path even on those systems.
pub(crate) fn handheld() -> bool {
    use std::sync::OnceLock;
    static HANDHELD: OnceLock<bool> = OnceLock::new();
    *HANDHELD.get_or_init(|| match std::env::var("NM_HANDHELD").as_deref() {
        Ok("1") => true,
        Ok(_) => false,
        Err(_) => Path::new("/usr/share/batocera").exists()
            || Path::new("/userdata/system/batocera.conf").exists(),
    })
}

struct Axis {
    min: i32,
    max: i32,
    flat: i32,
    val: i32,
    ok: bool,
}

impl Axis {
    fn dead() -> Axis {
        Axis { min: 0, max: 0, flat: 0, val: 0, ok: false }
    }

    /// -1, 0 or 1. The kernel's `flat` is the deadzone; otherwise a third of the throw.
    fn dir(&self) -> i8 {
        if !self.ok {
            return 0;
        }
        let span = self.max as i64 - self.min as i64;
        if span <= 0 {
            return 0;
        }
        let mid = self.min as i64 + span / 2;
        let dz = if self.flat > 0 { self.flat as i64 } else { span / 6 };
        let v = self.val as i64;
        if v < mid - dz { -1 } else if v > mid + dz { 1 } else { 0 }
    }
}

struct Dev {
    f: File,
    carry: Vec<u8>,
    x: Axis,
    y: Axis,
    hatx: Axis,
    haty: Axis,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl Dev {
    fn open(path: &str) -> Option<Dev> {
        let f = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
        let pad = key_bits(f.as_raw_fd()).is_some_and(|b| is_pad(&b));
        let axis = |code: u16| if pad { read_axis(f.as_raw_fd(), code) } else { Axis::dead() };
        Some(Dev {
            x: axis(0),
            y: axis(1),
            hatx: axis(16), // ABS_HAT0X
            haty: axis(17), // ABS_HAT0Y
            f,
            carry: Vec::new(),
            left: false,
            right: false,
            up: false,
            down: false,
        })
    }

    /// Left, right, up, down. Positive Y is down, the same as a hat.
    fn arrows(&self) -> [bool; 4] {
        let x = if self.x.dir() != 0 { self.x.dir() } else { self.hatx.dir() };
        let y = if self.y.dir() != 0 { self.y.dir() } else { self.haty.dir() };
        [x < 0, x > 0, y < 0, y > 0]
    }
}

pub struct Input {
    devs: Vec<Dev>,
    down: [bool; 256],
    hit: [bool; 256],
    /// Gamepad buttons and sticks, reference-counted so a stick and the d-pad can share an arrow.
    pad: [u8; 256],
    swap_ab: bool,
    #[cfg(feature = "sdl")]
    pads: crate::sdl::Pads,
}

impl Input {
    pub fn open() -> Input {
        let swap_ab = std::env::var("NM_SWAP_AB").as_deref() == Ok("1");
        #[cfg(feature = "sdl")]
        {
            return Input {
                devs: Vec::new(),
                down: [false; 256],
                hit: [false; 256],
                pad: [0; 256],
                swap_ab,
                pads: crate::sdl::Pads::open(),
            };
        }
        #[cfg(not(feature = "sdl"))]
        {
        let scan = std::env::var("NM_INPUT").is_err() && handheld();
        let devs = if let Ok(path) = std::env::var("NM_INPUT") {
            Dev::open(&path).into_iter().collect()
        } else if scan {
            let devs = scan_devices();
            if devs.is_empty() {
                eprintln!("nightmason: no gamepad or keyboard under /dev/input");
            } else {
                eprintln!("nightmason: {} input device(s)", devs.len());
            }
            devs
        } else {
            CARDPUTER.iter().find_map(|p| Dev::open(p)).into_iter().collect()
        };
        Input { devs, down: [false; 256], hit: [false; 256], pad: [0; 256], swap_ab }
        }
    }

    pub fn poll(&mut self) {
        #[cfg(feature = "sdl")]
        {
            self.poll_sdl();
            return;
        }
        #[cfg(not(feature = "sdl"))]
        self.poll_evdev();
    }

    #[cfg(feature = "sdl")]
    fn poll_sdl(&mut self) {
        use std::sync::atomic::Ordering;
        if self.pads.poll() {
            crate::STOP.store(true, Ordering::Relaxed);
        }
        let (buttons, left2, right2) = self.pads.state();
        let now = sdl_pad_down(&buttons, left2, right2, self.swap_ab);
        for k in 0..256 {
            if now[k] && self.pad[k] == 0 {
                self.hit[k] = true;
            }
            self.pad[k] = u8::from(now[k]);
        }
    }

    #[cfg(not(feature = "sdl"))]
    fn poll_evdev(&mut self) {
        let mut evs = Vec::new();
        for (di, dev) in self.devs.iter_mut().enumerate() {
            let mut buf = [0u8; EV_SIZE * 16];
            loop {
                match dev.f.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => dev.carry.extend_from_slice(&buf[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let whole = dev.carry.len() / EV_SIZE * EV_SIZE;
            for chunk in dev.carry[..whole].chunks_exact(EV_SIZE) {
                let ty = u16::from_le_bytes([chunk[16], chunk[17]]);
                let code = u16::from_le_bytes([chunk[18], chunk[19]]);
                let val = i32::from_le_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]);
                evs.push((di, ty, code, val));
            }
            dev.carry.drain(..whole);
        }
        for (di, ty, code, val) in evs {
            self.apply(di, ty, code, val);
        }
    }

    fn apply(&mut self, di: usize, ty: u16, code: u16, val: i32) {
        if ty == 1 {
            self.apply_key(code, val);
            return;
        }
        if ty != 3 || di >= self.devs.len() {
            return; // not EV_ABS
        }
        {
            let dev = &mut self.devs[di];
            let axis = match code {
                0 => &mut dev.x,
                1 => &mut dev.y,
                16 => &mut dev.hatx,
                17 => &mut dev.haty,
                _ => return,
            };
            if !axis.ok {
                return;
            }
            axis.val = val;
        }
        self.latch(di);
    }

    fn apply_key(&mut self, code: u16, val: i32) {
        let Some(k) = translate(code, self.swap_ab) else { return };
        let i = k as usize;
        if code < 256 {
            self.down[i] = val != 0;
            if val == 1 {
                self.hit[i] = true;
            }
            return;
        }
        // Repeats (val == 2) leave the button held. Press and release are edges.
        if val == 1 {
            if self.pad[i] == 0 {
                self.hit[i] = true;
            }
            self.pad[i] = self.pad[i].saturating_add(1);
        } else if val == 0 {
            self.pad[i] = self.pad[i].saturating_sub(1);
        }
    }

    /// Fold the stick and hat into the arrow keys. Each device remembers what it contributed.
    fn latch(&mut self, di: usize) {
        let now = self.devs[di].arrows();
        let was = {
            let d = &self.devs[di];
            [d.left, d.right, d.up, d.down]
        };
        const KEYS: [usize; 4] = [105, 106, 103, 108]; // left, right, up, down
        for i in 0..4 {
            if was[i] == now[i] {
                continue;
            }
            let k = KEYS[i];
            if now[i] {
                if self.pad[k] == 0 {
                    self.hit[k] = true;
                }
                self.pad[k] = self.pad[k].saturating_add(1);
            } else {
                self.pad[k] = self.pad[k].saturating_sub(1);
            }
        }
        let d = &mut self.devs[di];
        (d.left, d.right, d.up, d.down) = (now[0], now[1], now[2], now[3]);
    }

    pub fn end_frame(&mut self) {
        self.hit = [false; 256];
    }

    /// A fake input with `key` just pressed (tests).
    #[cfg(test)]
    pub fn tap(key: u16) -> Input {
        let mut i = Input::blank();
        if (key as usize) < 256 {
            (i.down[key as usize], i.hit[key as usize]) = (true, true);
        }
        i
    }

    #[cfg(test)]
    fn blank() -> Input {
        Input {
            devs: Vec::new(),
            down: [false; 256],
            hit: [false; 256],
            pad: [0; 256],
            swap_ab: false,
            #[cfg(feature = "sdl")]
            pads: crate::sdl::Pads::empty(),
        }
    }

    /// One evdev key event, including gamepad buttons (tests).
    #[cfg(test)]
    fn button(&mut self, code: u16, val: i32) {
        self.apply_key(code, val);
    }

    /// The lowest-numbered key pressed this frame (rebinding a control).
    pub fn first_pressed(&self) -> Option<u16> {
        (1..256).find(|&k| self.hit[k]).map(|k| k as u16)
    }

    pub fn held(&self, keys: &[u16]) -> bool {
        keys.iter().any(|&k| {
            let i = k as usize;
            self.down[i] || self.pad[i] > 0
        })
    }

    pub fn pressed(&self, keys: &[u16]) -> bool {
        keys.iter().any(|&k| self.hit[k as usize])
    }
}

/// Keyboard codes pass through. Gamepad codes become the keys the game already reads.
fn translate(code: u16, swap_ab: bool) -> Option<u16> {
    if code < 256 {
        return Some(code);
    }
    map_pad(code, swap_ab)
}

/// Linux gamepad codes to key codes. A (east) punches, B (south) builds, Y opens the build
/// menu, X cycles tier, L/R change item, Start pauses. `swap` exchanges A and B.
fn map_pad(code: u16, swap: bool) -> Option<u16> {
    let code = match (swap, code) {
        (true, 304) => 305, // BTN_SOUTH <-> BTN_EAST
        (true, 305) => 304,
        (_, c) => c,
    };
    Some(match code {
        304 => 48,          // BTN_SOUTH, B -> KEY_B, build
        305 => 28,          // BTN_EAST, A -> KEY_ENTER, punch / confirm
        307 => 33,          // BTN_NORTH, X -> KEY_F, cycle tier
        308 => 15,          // BTN_WEST, Y -> KEY_TAB, build menu
        310 | 312 => 104,   // BTN_TL / BTN_TL2 -> KEY_PAGEUP
        311 | 313 => 109,   // BTN_TR / BTN_TR2 -> KEY_PAGEDOWN
        314 => 15,          // BTN_SELECT -> KEY_TAB
        315 => 1,           // BTN_START -> KEY_ESC, pause; hold quits
        544 => 103,         // BTN_DPAD_UP
        545 => 108,         // BTN_DPAD_DOWN
        546 => 105,         // BTN_DPAD_LEFT
        547 => 106,         // BTN_DPAD_RIGHT
        _ => return None,
    })
}

fn is_pad(bits: &[u8]) -> bool {
    // A, B, d-pad up or Start: enough to tell a gamepad from a keyboard or a mouse.
    bit(bits, 304) || bit(bits, 305) || bit(bits, 315) || bit(bits, 544)
}

fn bit(bits: &[u8], code: u16) -> bool {
    let i = code as usize;
    bits.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
}

fn key_bits(fd: i32) -> Option<[u8; 96]> {
    let mut bits = [0u8; 96];
    if ioctl(fd, EVIOCGBIT_KEY, bits.as_mut_ptr()) == 0 { Some(bits) } else { None }
}

fn read_axis(fd: i32, axis: u16) -> Axis {
    let mut buf = [0u8; 24];
    if ioctl(fd, EVIOCGABS0 + axis as u64, buf.as_mut_ptr()) != 0 {
        return Axis::dead();
    }
    let min = i32::from_le_bytes(buf[4..8].try_into().unwrap());
    let max = i32::from_le_bytes(buf[8..12].try_into().unwrap());
    let flat = i32::from_le_bytes(buf[16..20].try_into().unwrap());
    // Start at the center so a driver that reports 0 until the first sample doesn't walk us.
    let val = ((min as i64 + max as i64) / 2) as i32;
    Axis { min, max, flat, val, ok: true }
}

fn scan_devices() -> Vec<Dev> {
    let mut names = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/dev/input") {
        for ent in rd.flatten() {
            let Some(name) = ent.file_name().to_str().map(str::to_string) else { continue };
            if is_event(&name) {
                names.push(ent.path());
            }
        }
    }
    names.sort();
    names.iter().filter_map(|p| Dev::open(&p.to_string_lossy())).take(32).collect()
}

fn is_event(name: &str) -> bool {
    name.strip_prefix("event").is_some_and(|r| !r.is_empty() && r.bytes().all(|c| c.is_ascii_digit()))
}

fn ioctl(fd: i32, req: u64, arg: *mut u8) -> i32 {
    extern "C" {
        fn ioctl(fd: i32, req: u64, arg: *mut u8) -> i32;
    }
    unsafe { ioctl(fd, req, arg) }
}

/// SDL game-controller buttons, by position (`SDL_GAMECONTROLLER_USE_BUTTON_LABELS` is 0).
/// 0 bottom, 1 right, 2 left, 3 top, 4 select, 6 start, 9/10 shoulders, 11-14 d-pad.
/// Select is never a game key. While it is held, start is ignored so Select+Start stays
/// the firmware's quit hotkey. Sticks are not consulted.
pub(crate) fn sdl_pad_down(buttons: &[bool], left2: bool, right2: bool, swap_ab: bool) -> [bool; 256] {
    let mut face = [false; 16];
    for (i, on) in buttons.iter().take(16).enumerate() {
        face[i] = *on;
    }
    if swap_ab {
        face.swap(0, 1);
    }
    let select = face[4];
    let mut down = [false; 256];
    let map = [
        (0usize, 28u16), // bottom, punch
        (1, 48),         // right, build
        (2, 15),         // left, build menu
        (3, 33),         // top, cycle tier
        (6, 1),          // start, pause
        (9, 104),        // L1
        (10, 109),       // R1
        (11, 103),       // d-pad up
        (12, 108),
        (13, 105),
        (14, 106),
    ];
    for (i, key) in map {
        if face[i] && !(select && i == 6) {
            down[key as usize] = true;
        }
    }
    if left2 {
        down[104] = true;
    }
    if right2 {
        down[109] = true;
    }
    down
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knulli_buttons_match_the_labels_and_swap() {
        assert_eq!(map_pad(305, false), Some(28)); // A east -> Enter
        assert_eq!(map_pad(304, false), Some(48)); // B south -> B
        assert_eq!(map_pad(305, true), Some(48));
        assert_eq!(map_pad(304, true), Some(28));
        assert_eq!(map_pad(308, false), Some(15)); // Y -> Tab
        assert_eq!(map_pad(307, false), Some(33)); // X -> F
        assert_eq!(map_pad(310, false), Some(104));
        assert_eq!(map_pad(311, false), Some(109));
        assert_eq!(map_pad(315, false), Some(1)); // Start -> Esc
        assert_eq!(map_pad(544, false), Some(103));
        assert_eq!(map_pad(316, false), None); // Function stays a system hotkey
    }

    #[test]
    fn a_press_holds_enter_until_it_is_released() {
        let mut i = Input::blank();
        i.button(305, 1);
        assert!(i.pressed(&[28]));
        assert!(i.held(&[28]));
        i.end_frame();
        assert!(!i.pressed(&[28]));
        assert!(i.held(&[28]), "held across frames");
        i.button(305, 2); // kernel repeat
        assert!(!i.pressed(&[28]));
        assert!(i.held(&[28]));
        i.button(305, 0);
        assert!(!i.held(&[28]));
    }

    #[test]
    fn stick_and_hat_deadzone() {
        let mut stick = Axis { min: -32768, max: 32767, flat: 0, val: 0, ok: true };
        assert_eq!(stick.dir(), 0);
        stick.val = 10_000; // inside a third of the throw
        assert_eq!(stick.dir(), 0);
        stick.val = 30_000;
        assert_eq!(stick.dir(), 1);
        stick.val = -30_000;
        assert_eq!(stick.dir(), -1);
        assert_eq!(Axis { min: -1, max: 1, flat: 0, val: -1, ok: true }.dir(), -1);
        assert_eq!(Axis { min: -1, max: 1, flat: 0, val: 0, ok: true }.dir(), 0);
        assert_eq!(Axis { min: -1, max: 1, flat: 0, val: 1, ok: true }.dir(), 1);
        assert_eq!(Axis::dead().dir(), 0);
    }

    #[test]
    fn sdl_bottom_punches_right_builds_and_select_start_is_left_alone() {
        let mut b = [false; 16];
        b[0] = true;
        let d = sdl_pad_down(&b, false, false, false);
        assert!(d[28] && !d[48]);
        b[0] = false;
        b[1] = true;
        let d = sdl_pad_down(&b, false, false, false);
        assert!(d[48] && !d[28]);
        let d = sdl_pad_down(&b, false, false, true);
        assert!(d[28] && !d[48], "NM_SWAP_AB swaps punch and build");
        b = [false; 16];
        b[6] = true;
        assert!(sdl_pad_down(&b, false, false, false)[1]);
        b[4] = true;
        let d = sdl_pad_down(&b, false, false, false);
        assert!(!d[1] && !d[15], "select+start is not pause and not the menu");
        b = [false; 16];
        b[11] = true;
        b[13] = true;
        let d = sdl_pad_down(&b, false, false, false);
        assert!(d[103] && d[105]);
        b = [false; 16];
        b[2] = true;
        assert!(sdl_pad_down(&b, false, false, false)[15]);
        b[2] = false;
        b[3] = true;
        assert!(sdl_pad_down(&b, false, false, false)[33]);
        assert!(sdl_pad_down(&[false; 16], true, false, false)[104]);
        assert!(sdl_pad_down(&[false; 16], false, true, false)[109]);
    }
}
