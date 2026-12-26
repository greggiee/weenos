#[cfg(feature = "desktop")]
mod desktop;
mod game;
mod icons;
mod input;
mod kms;
mod paint;
mod system;
mod ui;
use crate::{paint::Canvas, system::Prefs, ui::App};
use std::{
    env,
    fs::File,
    time::{Duration, Instant},
};
fn key(code: u16, shift: bool) -> &'static str {
    match code {
        1 => "Esc",
        14 => "Back",
        28 | 96 => "Enter",
        57 => " ",
        103 => "Up",
        108 => "Down",
        105 => "Left",
        106 => "Right",
        59..=66 => ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8"][code as usize - 59],
        _ => KEYS
            .iter()
            .find(|k| k.0 == code)
            .map(|k| if shift { k.2 } else { k.1 })
            .unwrap_or(""),
    }
}
const KEYS: &[(u16, &str, &str)] = &[
    (2, "1", "!"),
    (3, "2", "@"),
    (4, "3", "#"),
    (5, "4", "$"),
    (6, "5", "%"),
    (7, "6", "^"),
    (8, "7", "&"),
    (9, "8", "*"),
    (10, "9", "("),
    (11, "0", ")"),
    (12, "-", "_"),
    (13, "=", "+"),
    (16, "q", "Q"),
    (17, "w", "W"),
    (18, "e", "E"),
    (19, "r", "R"),
    (20, "t", "T"),
    (21, "y", "Y"),
    (22, "u", "U"),
    (23, "i", "I"),
    (24, "o", "O"),
    (25, "p", "P"),
    (26, "[", "{"),
    (27, "]", "}"),
    (30, "a", "A"),
    (31, "s", "S"),
    (32, "d", "D"),
    (33, "f", "F"),
    (34, "g", "G"),
    (35, "h", "H"),
    (36, "j", "J"),
    (37, "k", "K"),
    (38, "l", "L"),
    (39, ";", ":"),
    (40, "'", "\""),
    (41, "`", "~"),
    (43, "\\", "|"),
    (44, "z", "Z"),
    (45, "x", "X"),
    (46, "c", "C"),
    (47, "v", "V"),
    (48, "b", "B"),
    (49, "n", "N"),
    (50, "m", "M"),
    (51, ",", "<"),
    (52, ".", ">"),
    (53, "/", "?"),
];
fn live() {
    let mut d = kms::Display::open();
    let mut devices = input::Devices::default();
    let mut c = Canvas::new(d.width, d.height);
    let mut app = App::new(true, "/usr/share/ween", Prefs::load());
    let mut first = true;
    while !app.done {
        let begin = Instant::now();
        devices.pump(&mut app, c.w, c.h);
        app.tick();
        if app.dirty {
            app.draw(&c);
            d.present(c.bytes());
            app.dirty = false;
            if first {
                println!("WEEN_READY {}", app.hw.kernel);
                first = false
            }
        }
        std::thread::sleep(Duration::from_millis(16).saturating_sub(begin.elapsed()));
    }
    std::process::exit(42)
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--live") => live(),
        Some("--poweroff")
            if std::process::id() != 1
                && std::path::Path::new("/init").exists()
                && std::fs::read_to_string("/proc/1/cmdline")
                    .unwrap_or_default()
                    .contains("/init") =>
        {
            extern "C" {
                fn reboot(cmd: i32) -> i32;
            }
            unsafe {
                reboot(0x4321fedc);
            }
        }
        Some("--render") => {
            let mut a = App::new(true, "assets", Prefs::default());
            let c = Canvas::new(1280, 768);
            a.since -= Duration::from_secs(2);
            for n in 0..=12 {
                a.screen = n;
                a.draw(&c);
                c.save_png(&format!("out/page{n}.png"))
            }
        }
        Some("--check-updates") => system::check_updates(),
        Some("--apply") => Prefs::load().apply(),
        Some("--cursor") => cursor(),
        #[cfg(feature = "desktop")]
        _ => desktop::run(&args),
        #[cfg(not(feature = "desktop"))]
        _ => eprintln!("Use cargo run --features desktop, or run the Live ISO."),
    }
}
fn cursor() {
    use std::io::Write;
    // Xcursor file header, table of contents, premultiplied ARGB image chunks.
    let sizes = [24u32, 32, 40, 48, 64];
    let mut out = File::create("Ween-cursor").unwrap();
    let mut emit = |n: u32| out.write_all(&n.to_le_bytes()).unwrap();
    let kind = 0xfffd0002;
    for v in [0x72756358, 16, 0x10000, sizes.len() as u32] {
        emit(v)
    }
    let mut offset = 16 + 12 * sizes.len() as u32;
    for z in sizes {
        emit(kind);
        emit(z);
        emit(offset);
        offset += 36 + z * z * 4
    }
    for z in sizes {
        let mut c = Canvas::new(z as usize, z as usize);
        c.scale(z as f64 / 28.);
        c.pointer(2., 2., 0x51a1f9, 1.);
        for v in [36, kind, z, 1, z, z, z / 14, z / 14, 0] {
            emit(v)
        }
        for px in c.bytes().chunks_exact(4) {
            emit(u32::from_le_bytes(px.try_into().unwrap()))
        }
    }
}
