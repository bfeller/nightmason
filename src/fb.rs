//! Framebuffer output.
//!
//! Host tests and `NM_FB=<file>` keep the Cardputer's 320x170 RGB565 dump: ioctl on a regular
//! file fails, so nothing about the layout is guessed. A real `/dev/fbN` is queried (`linux/fb.h`
//! on 64-bit: `line_length` at byte 48 of `fb_fix_screeninfo`) and the 160x85 canvas is
//! integer-scaled into the middle, in the panel's 16- or 32-bit format. A portrait panel is
//! rotated 90° clockwise so the game stays landscape; `NM_ROTATE` (0, 90, 180, 270) overrides
//! that, and `NM_SCALE` forces the pixel size.
use std::fs::{File, OpenOptions};
use std::io::{self, Error, ErrorKind};
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;

use crate::gfx::{self, Canvas, View};

pub struct Display {
    file: File,
    buf: Vec<u8>,
    /// None: the fixed Cardputer image, for files and for a panel ioctl couldn't describe.
    view: Option<View>,
    /// Byte offset of `buf[0]` in the device (the visible page when the driver has panned).
    origin: u64,
    /// The first frame also writes the letterbox, which starts out black.
    paint_all: bool,
}

impl Display {
    pub fn open(path: &str) -> io::Result<Display> {
        let file = if path.starts_with("/dev/") {
            // Read-write when the device allows it (ioctl is happier); write-only matches the
            // Cardputer, whose fb is opened that way today.
            OpenOptions::new().read(true).write(true).open(path)
                .or_else(|_| OpenOptions::new().write(true).open(path))?
        } else {
            OpenOptions::new().write(true).create(true).open(path)?
        };
        match inspect(&file) {
            Ok((view, origin, len)) => {
                eprintln!(
                    "nightmason: display {}x{} {}bpp scale {} rotate {}",
                    view.w, view.h, view.bpp * 8, view.scale, view.rot
                );
                Ok(Display { file, buf: vec![0u8; len], view: Some(view), origin, paint_all: true })
            }
            Err(e) if path.starts_with("/dev/") && crate::input::handheld() => Err(Error::new(
                ErrorKind::Other,
                format!("{e}. This port draws to a framebuffer; set NM_FB if the panel is not {path}."),
            )),
            Err(e) => {
                if path.starts_with("/dev/") {
                    eprintln!("nightmason: {path}: {e}; drawing 320x170");
                }
                Ok(legacy(file))
            }
        }
    }

    pub fn present(&mut self, canvas: &Canvas) {
        let Some(view) = self.view else {
            canvas.present(&mut self.buf);
            let _ = self.file.write_all_at(&self.buf, 0);
            return;
        };
        canvas.blit(&view, &mut self.buf);
        let (start, len) = if self.paint_all {
            self.paint_all = false;
            (0, self.buf.len())
        } else {
            let y = view.y0.min(view.h);
            let rows = view.dh.min(view.h.saturating_sub(y));
            (y.saturating_mul(view.stride), rows.saturating_mul(view.stride))
        };
        let end = (start + len).min(self.buf.len());
        if start < end {
            let _ = self.file.write_all_at(&self.buf[start..end], self.origin + start as u64);
        }
    }

    /// Black the screen on the way out, so EmulationStation isn't left with a frozen frame.
    pub fn clear(&mut self) {
        self.buf.fill(0);
        let _ = self.file.write_all_at(&self.buf, self.origin);
    }
}

fn legacy(file: File) -> Display {
    Display {
        file,
        buf: vec![0u8; gfx::FB_W * gfx::FB_H * 2],
        view: None,
        origin: 0,
        paint_all: false,
    }
}

fn inspect(file: &File) -> io::Result<(View, u64, usize)> {
    // `fb_fix_screeninfo.smem_start` is an unsigned long, so this layout is 64-bit only.
    if cfg!(target_pointer_width = "32") {
        return Err(Error::other("framebuffer probe is 64-bit only"));
    }
    let fd = file.as_raw_fd();
    let mut var = [0u8; 160];
    let mut fix = [0u8; 80];
    ioctl(fd, 0x4600, var.as_mut_ptr())?; // FBIOGET_VSCREENINFO
    ioctl(fd, 0x4602, fix.as_mut_ptr())?; // FBIOGET_FSCREENINFO
    let bits = u32_at(&var, 24);
    let bpp = (bits / 8) as usize;
    if bpp != 2 && bpp != 4 {
        return Err(Error::other(format!("framebuffer is {bits} bpp, not 16 or 32")));
    }
    let w = u32_at(&var, 0) as usize;
    let h = u32_at(&var, 4) as usize;
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
        return Err(Error::other(format!("framebuffer is {w}x{h}")));
    }
    let mut stride = u32_at(&fix, 48) as usize;
    if stride == 0 {
        stride = (u32_at(&var, 8) as usize).max(w) * bpp; // xres_virtual
    }
    let xoff = (u32_at(&var, 16) as usize).saturating_mul(bpp);
    let yoff = u32_at(&var, 20) as usize;
    if stride < xoff + w * bpp {
        return Err(Error::other("framebuffer stride is shorter than one visible row"));
    }
    let len = stride.checked_mul(h).filter(|n| *n <= 32 * 1024 * 1024)
        .ok_or_else(|| Error::other("framebuffer is too large"))?;
    let mut red = (u32_at(&var, 32), u32_at(&var, 36));
    let mut green = (u32_at(&var, 44), u32_at(&var, 48));
    let mut blue = (u32_at(&var, 56), u32_at(&var, 60));
    // A driver that leaves the bitfields blank still has a usual layout for the depth.
    if red.1 == 0 && green.1 == 0 && blue.1 == 0 {
        if bpp == 2 {
            (red, green, blue) = ((11, 5), (5, 6), (0, 5));
        } else {
            (red, green, blue) = ((16, 8), (8, 8), (0, 8));
        }
    }
    let view = View::new(w, h, stride, xoff, bpp, rotation(w, h), red, green, blue, forced_scale());
    Ok((view, yoff as u64 * stride as u64, len))
}

/// Portrait panels get the game turned landscape. `NM_ROTATE` wins when it is set.
fn rotation(w: usize, h: usize) -> u16 {
    match std::env::var("NM_ROTATE").as_deref() {
        Ok("0") => 0,
        Ok("90") => 90,
        Ok("180") => 180,
        Ok("270") => 270,
        Ok(other) => {
            eprintln!("nightmason: NM_ROTATE={other} ignored (use 0, 90, 180 or 270)");
            if h > w { 90 } else { 0 }
        }
        Err(_) => {
            if h > w { 90 } else { 0 }
        }
    }
}

fn forced_scale() -> Option<usize> {
    std::env::var("NM_SCALE").ok().and_then(|s| s.parse().ok()).filter(|&n| n >= 1)
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn ioctl(fd: i32, req: u64, arg: *mut u8) -> io::Result<()> {
    extern "C" {
        fn ioctl(fd: i32, req: u64, arg: *mut u8) -> i32;
    }
    if unsafe { ioctl(fd, req, arg) } == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}
