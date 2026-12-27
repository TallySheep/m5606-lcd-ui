// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::{c_char, c_void, CString};
use std::io;
use std::time::{Duration, Instant};

const O_RDONLY: i32 = 0;
const O_NONBLOCK: i32 = 0o4000;
const POLLIN: i16 = 0x0001;

const EV_KEY: u16 = 1;
const KEY_POWER: u16 = 116;
const KEY_MENU: u16 = 139; // gpio-keys "Wps Key" (the only physical button on this unit)

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[cfg(unix)]
extern "C" {
    fn open(pathname: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    None,
    ShortPress,
    LongPress,
}

pub struct PowerButton {
    fd: i32,
    down_since: Option<Instant>,
    long_fired: bool,
    long_press_dur: Duration,
}

impl PowerButton {
    #[cfg(unix)]
    pub fn open(long_press_ms: u64) -> io::Result<Self> {
        let path = CString::new("/dev/input/event0").unwrap();
        let fd = unsafe { open(path.as_ptr(), O_RDONLY | O_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            fd,
            down_since: None,
            long_fired: false,
            long_press_dur: Duration::from_millis(long_press_ms),
        })
    }

    #[cfg(not(unix))]
    pub fn open(long_press_ms: u64) -> io::Result<Self> {
        Ok(Self {
            fd: -1,
            down_since: None,
            long_fired: false,
            long_press_dur: Duration::from_millis(long_press_ms),
        })
    }

    /// Wait up to `timeout_ms` for a key event or long-press threshold.
    #[cfg(unix)]
    pub fn poll_action(&mut self, timeout_ms: i32) -> ButtonAction {
        let wait_ms = if let Some(since) = self.down_since {
            if !self.long_fired {
                let elapsed = since.elapsed();
                if elapsed >= self.long_press_dur {
                    self.long_fired = true;
                    return ButtonAction::LongPress;
                }
                let rem = (self.long_press_dur - elapsed).as_millis() as i32;
                timeout_ms.min(rem.max(10))
            } else {
                timeout_ms
            }
        } else {
            timeout_ms
        };

        let mut pfd = PollFd {
            fd: self.fd,
            events: POLLIN,
            revents: 0,
        };
        let ret = unsafe { poll(&mut pfd as *mut PollFd, 1, wait_ms) };
        if ret > 0 && (pfd.revents & POLLIN) != 0 {
            let mut ev = InputEvent::default();
            let ev_size = std::mem::size_of::<InputEvent>();
            loop {
                let n = unsafe { read(self.fd, (&mut ev as *mut InputEvent) as *mut c_void, ev_size) };
                if n != ev_size as isize {
                    break;
                }
                if ev.type_ == EV_KEY && (ev.code == KEY_POWER || ev.code == KEY_MENU) {
                    match ev.value {
                        1 => {
                            // Key pressed down
                            self.down_since = Some(Instant::now());
                            self.long_fired = false;
                        }
                        0 => {
                            // Key released
                            let was_down = self.down_since.take().is_some();
                            let fired_long = self.long_fired;
                            self.long_fired = false;
                            if was_down && !fired_long {
                                return ButtonAction::ShortPress;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(since) = self.down_since {
            if !self.long_fired && since.elapsed() >= self.long_press_dur {
                self.long_fired = true;
                return ButtonAction::LongPress;
            }
        }

        ButtonAction::None
    }

    #[cfg(not(unix))]
    pub fn poll_action(&mut self, timeout_ms: i32) -> ButtonAction {
        std::thread::sleep(Duration::from_millis(timeout_ms.max(10) as u64));
        ButtonAction::None
    }
}

impl Drop for PowerButton {
    fn drop(&mut self) {
        #[cfg(unix)]
        if self.fd >= 0 {
            unsafe { close(self.fd) };
        }
    }
}
