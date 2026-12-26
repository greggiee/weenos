//! Host the same native Store as a regular Wayland/X11 window in a full GNOME session.
use super::{App, Canvas, Prefs};
use std::ffi::{c_char, c_void, CStr};
use std::ptr::null;
type P = *mut c_void;
#[repr(C)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
#[link(name = "libSDL2-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn SDL_Init(flags: u32) -> i32;
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindow(title: *const c_char, x: i32, y: i32, w: i32, h: i32, flags: u32) -> P;
    fn SDL_CreateRenderer(window: P, idx: i32, flags: u32) -> P;
    fn SDL_CreateTexture(r: P, fmt: u32, access: i32, w: i32, h: i32) -> P;
    fn SDL_PollEvent(event: *mut u64) -> i32;
    fn SDL_RenderCopy(r: P, t: P, src: *const Rect, dst: *const Rect) -> i32;
    fn SDL_UpdateTexture(t: P, rect: *const Rect, buf: *const u8, pitch: i32) -> i32;
    fn SDL_RenderPresent(r: P);
    fn SDL_SetWindowSize(w: P, width: i32, height: i32);
    fn SDL_StartTextInput();
    fn SDL_DestroyRenderer(r: P);
    fn SDL_DestroyWindow(w: P);
    fn SDL_Quit();
}
pub fn run(args: &[String]) {
    let path = if std::path::Path::new("/usr/share/ween/Orbit.png").exists() {
        "/usr/share/ween"
    } else {
        "assets"
    };
    let mut a = App::new(false, path, Prefs::load());
    if let Some(opt) = args.first() {
        match opt.as_str() {
            "--game" => a.page(9),
            "--settings" => a.page(4),
            "--system" => a.page(5),
            "--fortnite" => a.page(10),
            _ => (),
        }
    }
    let mut c = Canvas::new(1280, 768);
    unsafe {
        let err = || CStr::from_ptr(SDL_GetError()).to_string_lossy().into_owned();
        assert_eq!(SDL_Init(32), 0, "{}", err());
        let center = 0x2fff0000;
        let w = SDL_CreateWindow(c"Ween Store".as_ptr(), center, center, 926, 555, 4);
        assert!(!w.is_null(), "{}", err());
        let r = SDL_CreateRenderer(w, -1, 0);
        assert!(!r.is_null(), "{}", err());
        let t = SDL_CreateTexture(r, 0x16362004, 1, 1280, 768);
        assert!(!t.is_null(), "{}", err());
        SDL_StartTextInput();
        let mut ev = [0u64; 10];
        let mut wide = false;
        while !a.done {
            let origin = if wide { (0., 0.) } else { (177., 76.) };
            let as_int = |bytes: &[u8], i: usize| i32::from_ne_bytes(bytes[i..i + 4].try_into().unwrap());
            while SDL_PollEvent(ev.as_mut_ptr()) != 0 {
                let b = std::slice::from_raw_parts(ev.as_ptr().cast::<u8>(), 56);
                match as_int(b, 0) {
                    0x100 => a.done = true,
                    0x200 => a.dirty = true,
                    0x300 | 0x301 => {
                        let sc = as_int(b, 16);
                        let k = match sc {
                            40 => "Enter",
                            41 => "Esc",
                            42 => "Back",
                            58..=65 => ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8"][sc as usize - 58],
                            79 => "Right",
                            80 => "Left",
                            81 => "Down",
                            82 => "Up",
                            4 if a.screen == 9 => "a",
                            7 if a.screen == 9 => "d",
                            44 if a.screen == 9 => " ",
                            _ => "",
                        };
                        if !k.is_empty() {
                            a.key(k, as_int(b, 0) == 0x300)
                        }
                    }
                    0x303 if a.screen != 9 => {
                        let s = &b[12..44];
                        let n = s.iter().position(|v| *v == 0).unwrap_or(s.len());
                        for ch in String::from_utf8_lossy(&s[..n]).chars() {
                            a.key(&ch.to_string(), true)
                        }
                    }
                    0x400 | 0x401 => {
                        a.point(origin.0 + as_int(b, 20) as f64, origin.1 + as_int(b, 24) as f64);
                        if as_int(b, 0) == 0x401 && b[16] == 1 {
                            a.click()
                        }
                    }
                    0x403 if matches!(a.screen, 1 | 2) => a.act(super::ui::Act::Scroll(-as_int(b, 20))),
                    _ => (),
                }
            }
            if a.screen == 8 {
                a.done = true;
            }
            a.tick();
            if a.dirty {
                a.draw(&c);
                a.dirty = false;
                let full = a.screen == 9;
                if wide != full {
                    wide = full;
                    if full {
                        SDL_SetWindowSize(w, 1280, 768)
                    } else {
                        SDL_SetWindowSize(w, 926, 555)
                    }
                }
                let clip = Rect {
                    x: 177,
                    y: 76,
                    w: 926,
                    h: 555,
                };
                assert_eq!(SDL_UpdateTexture(t, null(), c.bytes().as_ptr(), 5120), 0, "{}", err());
                SDL_RenderCopy(r, t, if full { null() } else { &clip }, null());
                SDL_RenderPresent(r);
            }
            if args.iter().any(|a| a == "--smoke") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        SDL_DestroyRenderer(r);
        SDL_DestroyWindow(w);
        SDL_Quit();
    }
}
