//! SDL2 for the Batocera/Knulli port. One fullscreen window, the game controller
//! Batocera already configured, and the audio device. No framebuffer and no extra process.
use std::ffi::{c_char, CStr};
use std::io::{self, Write};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

use crate::gfx::{self, Canvas};

const INIT: u32 = 0x10 | 0x20 | 0x200 | 0x2000; // audio, video, joystick, gamecontroller
const FULLSCREEN: u32 = 0x1;
const FULLSCREEN_DESKTOP: u32 = 0x1001;
const SHOWN_BORDERLESS: u32 = 0x4 | 0x10;
const CENTERED: i32 = 0x2FFF_0000;
const ACCEL_VSYNC: u32 = 0x2 | 0x4;
const ACCEL: u32 = 0x2;
const SOFTWARE: u32 = 0x1;
const RGB565: u32 = 0x1515_1002;
const ARGB8888: u32 = 0x1636_2004;
const STREAMING: i32 = 1;
const AUDIO_S16: u16 = 0x8010;
const ALLOW_ANY: i32 = 0x0F;
const QUIT: u32 = 0x100;
const PAD_ADDED: u32 = 0x653;
const PAD_REMOVED: u32 = 0x654;
const TRIGGER: i16 = 16384;

static READY: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();

extern "C" {
    fn SDL_Init(flags: u32) -> i32;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> i32;
    fn SDL_GetCurrentVideoDriver() -> *const c_char;
    fn SDL_CreateWindow(title: *const c_char, x: i32, y: i32, w: i32, h: i32, flags: u32) -> *mut u8;
    fn SDL_DestroyWindow(window: *mut u8);
    fn SDL_CreateRenderer(window: *mut u8, index: i32, flags: u32) -> *mut u8;
    fn SDL_DestroyRenderer(renderer: *mut u8);
    fn SDL_CreateTexture(renderer: *mut u8, format: u32, access: i32, w: i32, h: i32) -> *mut u8;
    fn SDL_DestroyTexture(texture: *mut u8);
    fn SDL_UpdateTexture(texture: *mut u8, rect: *const u8, pixels: *const u8, pitch: i32) -> i32;
    fn SDL_SetRenderDrawColor(renderer: *mut u8, r: u8, g: u8, b: u8, a: u8) -> i32;
    fn SDL_RenderClear(renderer: *mut u8) -> i32;
    fn SDL_RenderCopy(renderer: *mut u8, texture: *mut u8, src: *const u8, dst: *const Rect) -> i32;
    fn SDL_RenderPresent(renderer: *mut u8);
    fn SDL_RenderSetLogicalSize(renderer: *mut u8, w: i32, h: i32) -> i32;
    fn SDL_RenderSetIntegerScale(renderer: *mut u8, enable: i32) -> i32;
    fn SDL_PollEvent(event: *mut u8) -> i32;
    fn SDL_NumJoysticks() -> i32;
    fn SDL_IsGameController(index: i32) -> i32;
    fn SDL_GameControllerOpen(index: i32) -> *mut u8;
    fn SDL_GameControllerClose(pad: *mut u8);
    fn SDL_GameControllerGetButton(pad: *mut u8, button: i32) -> u8;
    fn SDL_GameControllerGetAxis(pad: *mut u8, axis: i32) -> i16;
    fn SDL_GameControllerGetJoystick(pad: *mut u8) -> *mut u8;
    fn SDL_JoystickInstanceID(joy: *mut u8) -> i32;
    fn SDL_JoystickGetDeviceInstanceID(index: i32) -> i32;
    fn SDL_OpenAudioDevice(device: *const c_char, iscapture: i32, want: *const AudioSpec, got: *mut AudioSpec, changes: i32) -> u32;
    fn SDL_CloseAudioDevice(dev: u32);
    fn SDL_PauseAudioDevice(dev: u32, pause_on: i32);
    fn SDL_QueueAudio(dev: u32, data: *const u8, len: u32) -> i32;
    fn SDL_NewAudioStream(src_fmt: u16, src_ch: u8, src_rate: i32, dst_fmt: u16, dst_ch: u8, dst_rate: i32) -> *mut u8;
    fn SDL_AudioStreamPut(stream: *mut u8, buf: *const u8, len: i32) -> i32;
    fn SDL_AudioStreamGet(stream: *mut u8, buf: *mut u8, len: i32) -> i32;
    fn SDL_AudioStreamAvailable(stream: *mut u8) -> i32;
    fn SDL_FreeAudioStream(stream: *mut u8);
}

#[repr(C)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[repr(C)]
struct AudioSpec {
    freq: i32,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: *mut u8,
    userdata: *mut u8,
}

fn err() -> String {
    unsafe {
        let p = SDL_GetError();
        if p.is_null() {
            return "SDL error".into();
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

fn hint(name: &std::ffi::CStr, value: &std::ffi::CStr) {
    unsafe {
        SDL_SetHint(name.as_ptr(), value.as_ptr());
    }
}

/// Video, audio and the game controller. Face buttons stay positional: bottom is A, right is B.
fn ensure() -> bool {
    START.call_once(|| {
        hint(c"SDL_GAMECONTROLLER_USE_BUTTON_LABELS", c"0");
        hint(c"SDL_RENDER_SCALE_QUALITY", c"0");
        hint(c"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", c"1");
        hint(c"SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS", c"0");
        let ok = unsafe { SDL_Init(INIT) } == 0;
        READY.store(ok, Ordering::Relaxed);
    });
    READY.load(Ordering::Relaxed)
}

pub struct Display {
    window: *mut u8,
    renderer: *mut u8,
    texture: *mut u8,
    argb: bool,
    dst: Rect,
    scratch: Vec<u32>,
}

impl Display {
    pub fn open() -> Result<Display, String> {
        if !ensure() {
            return Err(format!("SDL init failed: {}", err()));
        }
        let (window, mode) = unsafe { open_window() };
        if window.is_null() {
            unsafe { SDL_Quit() };
            return Err(format!("no 640x480 window: {}", err()));
        }
        let renderer = unsafe { open_renderer(window) };
        if renderer.is_null() {
            unsafe {
                SDL_DestroyWindow(window);
                SDL_Quit();
            }
            return Err(format!("no renderer: {}", err()));
        }
        unsafe {
            SDL_RenderSetLogicalSize(renderer, 640, 480);
            SDL_RenderSetIntegerScale(renderer, 1);
        }
        let (texture, argb) = unsafe { open_texture(renderer) };
        if texture.is_null() {
            unsafe {
                SDL_DestroyRenderer(renderer);
                SDL_DestroyWindow(window);
                SDL_Quit();
            }
            return Err(format!("no texture: {}", err()));
        }
        let (_, x, y, w, h) = gfx::layout(640, 480, 0, None);
        let display = Display {
            window,
            renderer,
            texture,
            argb,
            dst: Rect { x: x as i32, y: y as i32, w: w as i32, h: h as i32 },
            scratch: Vec::new(),
        };
        let driver = unsafe {
            let p = SDL_GetCurrentVideoDriver();
            if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
        };
        eprintln!("nightmason: display 640x480 sdl {mode} ({driver})");
        display.paint_black();
        Ok(display)
    }

    pub fn present(&mut self, canvas: &Canvas) {
        unsafe {
            if self.argb {
                self.scratch.clear();
                self.scratch.extend(canvas.px.iter().copied().map(expand));
                SDL_UpdateTexture(self.texture, null(), self.scratch.as_ptr() as *const u8, gfx::W * 4);
            } else {
                SDL_UpdateTexture(self.texture, null(), canvas.px.as_ptr() as *const u8, gfx::W * 2);
            }
            SDL_SetRenderDrawColor(self.renderer, 0, 0, 0, 255);
            SDL_RenderClear(self.renderer);
            SDL_RenderCopy(self.renderer, self.texture, null(), &self.dst);
            SDL_RenderPresent(self.renderer);
        }
    }

    fn paint_black(&self) {
        unsafe {
            SDL_SetRenderDrawColor(self.renderer, 0, 0, 0, 255);
            SDL_RenderClear(self.renderer);
            SDL_RenderPresent(self.renderer);
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            SDL_DestroyTexture(self.texture);
            SDL_DestroyRenderer(self.renderer);
            SDL_DestroyWindow(self.window);
            SDL_Quit();
        }
    }
}

unsafe fn open_window() -> (*mut u8, &'static str) {
    let title = c"Nightmason".as_ptr();
    let win = SDL_CreateWindow(title, CENTERED, CENTERED, 640, 480, FULLSCREEN);
    if !win.is_null() {
        return (win, "fullscreen");
    }
    let win = SDL_CreateWindow(title, CENTERED, CENTERED, 640, 480, FULLSCREEN_DESKTOP);
    if !win.is_null() {
        return (win, "fullscreen");
    }
    (SDL_CreateWindow(title, CENTERED, CENTERED, 640, 480, SHOWN_BORDERLESS), "window")
}

unsafe fn open_renderer(window: *mut u8) -> *mut u8 {
    for flags in [ACCEL_VSYNC, ACCEL, SOFTWARE] {
        let r = SDL_CreateRenderer(window, -1, flags);
        if !r.is_null() {
            return r;
        }
    }
    null_mut()
}

unsafe fn open_texture(renderer: *mut u8) -> (*mut u8, bool) {
    let tex = SDL_CreateTexture(renderer, RGB565, STREAMING, gfx::W, gfx::H);
    if !tex.is_null() {
        return (tex, false);
    }
    (SDL_CreateTexture(renderer, ARGB8888, STREAMING, gfx::W, gfx::H), true)
}

/// RGB565 to the packed ARGB8888 word SDL stores little-endian as B,G,R,A.
fn expand(c: u16) -> u32 {
    let r5 = (c >> 11) & 31;
    let g6 = (c >> 5) & 63;
    let b5 = c & 31;
    let r = ((r5 << 3) | (r5 >> 2)) as u32;
    let g = ((g6 << 2) | (g6 >> 4)) as u32;
    let b = ((b5 << 3) | (b5 >> 2)) as u32;
    (0xff << 24) | (r << 16) | (g << 8) | b
}

struct Pad {
    ptr: usize,
    id: i32,
}

pub struct Pads {
    pads: Vec<Pad>,
}

impl Pads {
    pub fn empty() -> Pads {
        Pads { pads: Vec::new() }
    }

    pub fn open() -> Pads {
        if !ensure() {
            eprintln!("nightmason: sdl: {}", err());
            return Pads::empty();
        }
        let mut pads = Pads::empty();
        let n = unsafe { SDL_NumJoysticks() };
        for i in 0..n {
            pads.consider(i);
        }
        if pads.pads.is_empty() {
            eprintln!("nightmason: no game controller");
        } else {
            eprintln!("nightmason: {} game controller(s)", pads.pads.len());
        }
        pads
    }

    /// Pump the window. True when SDL wants the process to exit.
    pub fn poll(&mut self) -> bool {
        let mut ev = [0u8; 56];
        let mut quit = false;
        while unsafe { SDL_PollEvent(ev.as_mut_ptr()) } != 0 {
            let ty = u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]);
            let which = i32::from_le_bytes([ev[8], ev[9], ev[10], ev[11]]);
            match ty {
                QUIT => quit = true,
                PAD_ADDED => self.consider(which),
                PAD_REMOVED => self.remove(which),
                _ => {}
            }
        }
        quit
    }

    /// Buttons 0..15, left trigger, right trigger. A stick is not a move control.
    pub fn state(&self) -> ([bool; 16], bool, bool) {
        let mut buttons = [false; 16];
        let (mut left, mut right) = (false, false);
        for p in &self.pads {
            let pad = p.ptr as *mut u8;
            for i in 0..16 {
                if unsafe { SDL_GameControllerGetButton(pad, i as i32) } != 0 {
                    buttons[i] = true;
                }
            }
            if unsafe { SDL_GameControllerGetAxis(pad, 4) } > TRIGGER {
                left = true;
            }
            if unsafe { SDL_GameControllerGetAxis(pad, 5) } > TRIGGER {
                right = true;
            }
        }
        (buttons, left, right)
    }

    fn consider(&mut self, index: i32) {
        unsafe {
            if SDL_IsGameController(index) == 0 {
                return;
            }
            let id = SDL_JoystickGetDeviceInstanceID(index);
            if id < 0 || self.pads.iter().any(|p| p.id == id) {
                return;
            }
            let ptr = SDL_GameControllerOpen(index);
            if ptr.is_null() {
                return;
            }
            let id = SDL_JoystickInstanceID(SDL_GameControllerGetJoystick(ptr));
            self.pads.push(Pad { ptr: ptr as usize, id });
        }
    }

    fn remove(&mut self, id: i32) {
        if let Some(i) = self.pads.iter().position(|p| p.id == id) {
            let p = self.pads.remove(i);
            unsafe { SDL_GameControllerClose(p.ptr as *mut u8) };
        }
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        for p in &self.pads {
            unsafe { SDL_GameControllerClose(p.ptr as *mut u8) };
        }
        self.pads.clear();
    }
}

/// 24 kHz s16 mono in, whatever the device accepted out. SDL resamples when it has to.
struct Pcm {
    dev: u32,
    stream: *mut u8,
    buf: Vec<u8>,
}

unsafe impl Send for Pcm {}

pub fn audio_writer() -> Option<Box<dyn Write + Send>> {
    if !ensure() {
        return None;
    }
    let want = AudioSpec {
        freq: crate::audio::RATE as i32,
        format: AUDIO_S16,
        channels: 1,
        silence: 0,
        samples: 512,
        padding: 0,
        size: 0,
        callback: null_mut(),
        userdata: null_mut(),
    };
    let mut got = AudioSpec {
        freq: 0, format: 0, channels: 0, silence: 0, samples: 0, padding: 0, size: 0,
        callback: null_mut(), userdata: null_mut(),
    };
    let dev = unsafe { SDL_OpenAudioDevice(null(), 0, &want, &mut got, ALLOW_ANY) };
    if dev == 0 {
        eprintln!("nightmason: sdl audio: {}", err());
        return None;
    }
    let same = got.freq == want.freq && got.format == AUDIO_S16 && got.channels == 1;
    let stream = if same {
        null_mut()
    } else {
        unsafe { SDL_NewAudioStream(AUDIO_S16, 1, want.freq, got.format, got.channels, got.freq) }
    };
    if !same && stream.is_null() {
        unsafe { SDL_CloseAudioDevice(dev) };
        eprintln!("nightmason: sdl audio: {}", err());
        return None;
    }
    unsafe { SDL_PauseAudioDevice(dev, 0) };
    eprintln!("nightmason: audio via sdl");
    Some(Box::new(Pcm { dev, stream, buf: Vec::new() }))
}

impl Write for Pcm {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let (ptr, len) = if self.stream.is_null() {
            (data.as_ptr(), data.len() as u32)
        } else {
            let put = unsafe { SDL_AudioStreamPut(self.stream, data.as_ptr(), data.len() as i32) };
            if put != 0 {
                return Err(io::Error::other("sdl audio"));
            }
            let n = unsafe { SDL_AudioStreamAvailable(self.stream) };
            if n <= 0 {
                return Ok(data.len());
            }
            self.buf.resize(n as usize, 0);
            let got = unsafe { SDL_AudioStreamGet(self.stream, self.buf.as_mut_ptr(), n) };
            if got < 0 {
                return Err(io::Error::other("sdl audio"));
            }
            self.buf.truncate(got as usize);
            (self.buf.as_ptr(), self.buf.len() as u32)
        };
        if unsafe { SDL_QueueAudio(self.dev, ptr, len) } != 0 {
            return Err(io::Error::other("sdl audio"));
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Pcm {
    fn drop(&mut self) {
        unsafe {
            if !self.stream.is_null() {
                SDL_FreeAudioStream(self.stream);
            }
            SDL_CloseAudioDevice(self.dev);
        }
    }
}
