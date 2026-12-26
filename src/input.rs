//! Linux evdev input for the Live guest. Devices can arrive after the KMS session starts.
use crate::ui::{Act, App};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const BTN_LEFT: u16 = 272;
const SYN_REPORT: u16 = 0;

#[derive(Clone, Copy)]
struct Limits {
    min: i32,
    max: i32,
}
impl Limits {
    fn query(f: &File, axis: u16) -> Self {
        // EVIOCGABS(axis) on x86_64, struct input_absinfo has six signed 32-bit fields.
        extern "C" {
            fn ioctl(fd: i32, request: u64, ...) -> i32;
        }
        let mut info = [0i32; 6];
        let req = 0x80184540u64 + u64::from(axis);
        // SAFETY: the ioctl writes at most 24 bytes into the stack array.
        let result = unsafe { ioctl(f.as_raw_fd(), req, info.as_mut_ptr()) };
        if result >= 0 && info[2] > info[1] {
            Self {
                min: info[1],
                max: info[2],
            }
        } else {
            Self { min: 0, max: 32767 }
        }
    }
    fn map(self, value: i32, pixels: f64, logical: f64, scale: f64) -> f64 {
        let v = f64::from(value.clamp(self.min, self.max)) - f64::from(self.min);
        let unit = v / (f64::from(self.max) - f64::from(self.min));
        (unit - 0.5) * pixels / scale + logical * 0.5
    }
}

struct Device {
    file: File,
    x: Limits,
    y: Limits,
    shift: bool,
    click: bool,
}
impl Device {
    fn open(path: &PathBuf) -> std::io::Result<Self> {
        let file = OpenOptions::new().read(true).custom_flags(0x800).open(path)?;
        Ok(Self {
            x: Limits::query(&file, 0),
            y: Limits::query(&file, 1),
            file,
            shift: false,
            click: false,
        })
    }

    fn drain(&mut self, app: &mut App, w: f64, h: f64) -> bool {
        let scale = (w / 1280.).min(h / 768.);
        let mut events = [0u8; 24 * 64];
        // Cap work per device so a high-rate mouse cannot monopolize a frame.
        for _ in 0..8 {
            let n = match self.file.read(&mut events) {
                Ok(0) => return false,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return false,
            };
            for ev in events[..n].chunks_exact(24) {
                let kind = u16::from_le_bytes(ev[16..18].try_into().unwrap());
                let code = u16::from_le_bytes(ev[18..20].try_into().unwrap());
                let v = i32::from_le_bytes(ev[20..24].try_into().unwrap());
                match (kind, code) {
                    (EV_KEY, 42 | 54) => self.shift = v != 0,
                    (EV_KEY, BTN_LEFT) if v == 1 => self.click = true,
                    // Some virtual tablets report the button before its position.
                    (EV_SYN, SYN_REPORT) if self.click => {
                        self.click = false;
                        app.click()
                    }
                    (EV_KEY, _) => app.key(super::key(code, self.shift), v > 0),
                    (EV_REL, 0) => app.point(app.x + v as f64 / scale, app.y),
                    (EV_REL, 1) => app.point(app.x, app.y + v as f64 / scale),
                    (EV_REL, 8) if matches!(app.screen, 1 | 2) => app.act(Act::Scroll(v.saturating_neg())),
                    (EV_ABS, 0) => app.point(self.x.map(v, w, 1280., scale), app.y),
                    (EV_ABS, 1) => app.point(app.x, self.y.map(v, h, 768., scale)),
                    _ => (),
                }
            }
        }
        true
    }
}

#[derive(Default)]
pub struct Devices {
    open: BTreeMap<PathBuf, Device>,
    next: Option<Instant>,
}
impl Devices {
    fn scan(&mut self) {
        self.next = Some(Instant::now() + Duration::from_millis(250));
        let Ok(entries) = fs::read_dir("/dev/input") else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name
                .to_str()
                .and_then(|s| s.strip_prefix("event"))
                .and_then(|n| n.parse::<u32>().ok())
                .is_none()
            {
                continue;
            }
            let path = entry.path();
            if self.open.contains_key(&path) {
                continue;
            }
            // The init script may still be granting this session access. Retry next scan.
            if let Ok(device) = Device::open(&path) {
                println!("Ween input connected: {}", path.display());
                self.open.insert(path, device);
            }
        }
    }
    pub fn pump(&mut self, app: &mut App, w: f64, h: f64) {
        if self.next.is_none_or(|t| t <= Instant::now()) {
            self.scan();
        }
        let count = self.open.len();
        self.open.retain(|_, device| device.drain(app, w, h));
        if self.open.len() != count {
            self.next = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tablet_axis_range_and_letterboxing() {
        let a = Limits { min: 0, max: 65535 };
        assert_eq!(a.map(0, 1280., 1280., 1.), 0.);
        assert_eq!(a.map(65535, 1280., 1280., 1.), 1280.);
        let b = Limits { min: -50, max: 50 };
        assert_eq!(b.map(0, 1024., 1280., 0.8), 640.);
        assert!(b.map(-40, 768., 768., 0.8).abs() < 1e-9);
    }
}
