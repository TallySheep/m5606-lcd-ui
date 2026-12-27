// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::{c_char, CString};
use std::fs::{self, File};
use std::io::{self, Write};
use std::ptr;

pub const LCD_W: usize = 128;
pub const LCD_H: usize = 160;
pub const FB_PIXELS: usize = LCD_W * LCD_H;
pub const FB_BYTES: usize = FB_PIXELS * 2; // 0xa000

const IOCTL_LCD_WAKE: usize = 0x5d02;
const IOCTL_LCD_REFRESH_AREA: usize = 0x5d09;

const O_RDWR: i32 = 2;
const PROT_READ: i32 = 1;
const PROT_WRITE: i32 = 2;
const MAP_SHARED: i32 = 1;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct LcdArea {
    x1: u16,
    y1: u16,
    x2: u16,
    y2: u16,
}

#[cfg(unix)]
extern "C" {
    fn open(pathname: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn ioctl(fd: i32, request: usize, ...) -> i32;
    fn mmap(
        addr: *mut u8,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: isize,
    ) -> *mut u8;
    fn munmap(addr: *mut u8, length: usize) -> i32;
}

/// RGB565 software framebuffer stored in host u16 (converted to big-endian on SPI flush).
pub struct Framebuffer {
    pub buf: [u16; FB_PIXELS],
    prev: [u16; FB_PIXELS],
    has_prev: bool,
}

impl Framebuffer {
    pub fn new() -> Self {
        Self {
            buf: [0; FB_PIXELS],
            prev: [0; FB_PIXELS],
            has_prev: false,
        }
    }

    pub fn invalidate(&mut self) {
        self.has_prev = false;
    }

    #[inline]
    pub fn clear(&mut self, color: u16) {
        self.buf.fill(color);
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: u16) {
        if x >= 0 && y >= 0 && (x as usize) < LCD_W && (y as usize) < LCD_H {
            self.buf[(y as usize) * LCD_W + (x as usize)] = color;
        }
    }

    /// Computes dirty bounding box (inclusive) between `buf` and `prev`.
    pub fn dirty_rect(&self) -> Option<(usize, usize, usize, usize)> {
        if !self.has_prev {
            return Some((0, 0, LCD_W - 1, LCD_H - 1));
        }
        let mut min_x = LCD_W;
        let mut min_y = LCD_H;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        let mut dirty = false;

        for y in 0..LCD_H {
            let row = y * LCD_W;
            for x in 0..LCD_W {
                let idx = row + x;
                if self.buf[idx] != self.prev[idx] {
                    dirty = true;
                    if x < min_x {
                        min_x = x;
                    }
                    if x > max_x {
                        max_x = x;
                    }
                    if y < min_y {
                        min_y = y;
                    }
                    if y > max_y {
                        max_y = y;
                    }
                }
            }
        }
        if dirty {
            Some((min_x, min_y, max_x, max_y))
        } else {
            None
        }
    }

    pub fn commit(&mut self) {
        self.prev.copy_from_slice(&self.buf);
        self.has_prev = true;
    }

    /// Export current framebuffer as a 24-bit binary PPM (P6) for visual inspection.
    pub fn write_ppm(&self, path: &str) -> io::Result<()> {
        let mut f = File::create(path)?;
        write!(f, "P6\n{} {}\n255\n", LCD_W, LCD_H)?;
        let mut out = Vec::with_capacity(FB_PIXELS * 3);
        for &c in &self.buf {
            let r = (((c >> 11) & 0x1f) as u32 * 255 / 31) as u8;
            let g = (((c >> 5) & 0x3f) as u32 * 255 / 63) as u8;
            let b = ((c & 0x1f) as u32 * 255 / 31) as u8;
            out.push(r);
            out.push(g);
            out.push(b);
        }
        f.write_all(&out)
    }
}

pub struct BspLcd {
    fd: i32,
    map_ptr: *mut u8,
    backlight_gpio: String,
    is_on: bool,
}

impl BspLcd {
    #[cfg(unix)]
    pub fn open(backlight_gpio: &str) -> io::Result<Self> {
        let path = CString::new("/dev/bsp_lcd").unwrap();
        let fd = unsafe { open(path.as_ptr(), O_RDWR) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let map_ptr = unsafe {
            mmap(
                ptr::null_mut(),
                FB_BYTES,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                0,
            )
        };
        if map_ptr.is_null() || (map_ptr as isize) == -1 {
            let err = io::Error::last_os_error();
            unsafe { close(fd) };
            return Err(err);
        }
        Ok(Self {
            fd,
            map_ptr,
            backlight_gpio: backlight_gpio.to_string(),
            is_on: true,
        })
    }

    #[cfg(not(unix))]
    pub fn open(_backlight_gpio: &str) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "/dev/bsp_lcd is only supported on Linux",
        ))
    }

    pub fn set_backlight(&mut self, on: bool) {
        self.is_on = on;
        let val = if on { "1" } else { "0" };
        let _ = fs::write(&self.backlight_gpio, val);
        #[cfg(unix)]
        if on {
            unsafe {
                ioctl(self.fd, IOCTL_LCD_WAKE);
            }
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// Flush only the changed bounding rectangle to `/dev/bsp_lcd`.
    /// Pixels are packed contiguously starting at `map_ptr[0]` in RGB565 big-endian,
    /// matching the original `mmi_lcd` flush callback ABI.
    #[cfg(unix)]
    pub fn flush(&mut self, fb: &mut Framebuffer) -> io::Result<bool> {
        let Some((x1, y1, x2, y2)) = fb.dirty_rect() else {
            return Ok(false);
        };
        let mut dst = 0usize;
        unsafe {
            for y in y1..=y2 {
                let row = y * LCD_W;
                for x in x1..=x2 {
                    let c = fb.buf[row + x];
                    *self.map_ptr.add(dst) = (c >> 8) as u8;
                    *self.map_ptr.add(dst + 1) = (c & 0xff) as u8;
                    dst += 2;
                }
            }
            let area = LcdArea {
                x1: x1 as u16,
                y1: y1 as u16,
                x2: x2 as u16,
                y2: y2 as u16,
            };
            let ret = ioctl(self.fd, IOCTL_LCD_REFRESH_AREA, &area as *const LcdArea);
            if ret < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        fb.commit();
        Ok(true)
    }

    #[cfg(not(unix))]
    pub fn flush(&mut self, _fb: &mut Framebuffer) -> io::Result<bool> {
        Ok(false)
    }
}

impl Drop for BspLcd {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            if !self.map_ptr.is_null() && (self.map_ptr as isize) != -1 {
                munmap(self.map_ptr, FB_BYTES);
            }
            if self.fd >= 0 {
                close(self.fd);
            }
        }
    }
}
