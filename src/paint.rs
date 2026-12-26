//! Small Cairo binding. Coordinates in the UI are logical pixels.
use std::ffi::{c_char, c_void, CString};
type P = *mut c_void;
#[link(name = "libcairo.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn cairo_image_surface_create(fmt: i32, w: i32, h: i32) -> P;
    fn cairo_image_surface_create_from_png(path: *const c_char) -> P;
    fn cairo_surface_write_to_png(s: P, path: *const c_char) -> i32;
    fn cairo_surface_status(s: P) -> i32;
    fn cairo_image_surface_get_width(s: P) -> i32;
    fn cairo_image_surface_get_height(s: P) -> i32;
    fn cairo_image_surface_get_data(s: P) -> *const u8;
    fn cairo_surface_flush(s: P);
    fn cairo_surface_destroy(s: P);
    fn cairo_create(s: P) -> P;
    fn cairo_destroy(c: P);
    fn cairo_translate(c: P, x: f64, y: f64);
    fn cairo_scale(c: P, x: f64, y: f64);
    fn cairo_save(c: P);
    fn cairo_restore(c: P);
    fn cairo_set_source_rgba(c: P, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_source_surface(c: P, s: P, x: f64, y: f64);
    fn cairo_pattern_create_linear(x: f64, y: f64, x2: f64, y2: f64) -> P;
    fn cairo_pattern_add_color_stop_rgba(p: P, offset: f64, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_source(c: P, p: P);
    fn cairo_pattern_destroy(p: P);
    fn cairo_paint(c: P);
    fn cairo_new_path(c: P);
    fn cairo_move_to(c: P, x: f64, y: f64);
    fn cairo_line_to(c: P, x: f64, y: f64);
    fn cairo_arc(c: P, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_close_path(c: P);
    fn cairo_set_line_width(c: P, w: f64);
    fn cairo_set_line_cap(c: P, k: i32);
    fn cairo_set_line_join(c: P, k: i32);
    fn cairo_stroke(c: P);
    fn cairo_clip(c: P);
    fn cairo_fill(c: P);
    fn cairo_select_font_face(c: P, s: *const c_char, i: i32, w: i32);
    fn cairo_set_font_size(c: P, z: f64);
    fn cairo_show_text(c: P, t: *const c_char);
    fn cairo_text_extents(c: P, t: *const c_char, e: *mut f64);
}
pub const WHITE: u32 = 0xffffff;
pub const PALE: u32 = 0xdce9ff;
pub const MUTED: u32 = 0xb3c6e4;
pub struct Canvas {
    s: P,
    c: P,
    pub w: f64,
    pub h: f64,
}
fn rgb(k: u32) -> (f64, f64, f64) {
    (
        ((k >> 16) & 255) as f64 / 255.,
        ((k >> 8) & 255) as f64 / 255.,
        (k & 255) as f64 / 255.,
    )
}
impl Canvas {
    unsafe fn from(s: P) -> Self {
        assert_eq!(cairo_surface_status(s), 0, "Failed to load surface");
        let c = cairo_create(s);
        cairo_set_line_cap(c, 1);
        cairo_set_line_join(c, 1);
        Self {
            s,
            c,
            w: cairo_image_surface_get_width(s) as f64,
            h: cairo_image_surface_get_height(s) as f64,
        }
    }
    pub fn new(w: usize, h: usize) -> Self {
        unsafe { Self::from(cairo_image_surface_create(0, w as i32, h as i32)) }
    }
    pub fn png(path: &str) -> Self {
        unsafe {
            Self::from(cairo_image_surface_create_from_png(
                CString::new(path).unwrap().as_ptr(),
            ))
        }
    }
    pub fn save_png(&self, path: &str) {
        unsafe {
            assert_eq!(
                cairo_surface_write_to_png(self.s, CString::new(path).unwrap().as_ptr()),
                0
            )
        }
    }
    // ARGB32 memory on the x86-64 target is contiguous BGRA.
    pub fn bytes(&mut self) -> &[u8] {
        unsafe {
            cairo_surface_flush(self.s);
            std::slice::from_raw_parts(
                cairo_image_surface_get_data(self.s),
                self.w as usize * self.h as usize * 4,
            )
        }
    }
    pub fn save(&self) {
        unsafe { cairo_save(self.c) }
    }
    pub fn restore(&self) {
        unsafe { cairo_restore(self.c) }
    }
    pub fn translate(&self, x: f64, y: f64) {
        unsafe { cairo_translate(self.c, x, y) }
    }
    pub fn scale(&self, z: f64) {
        unsafe { cairo_scale(self.c, z, z) }
    }
    pub fn color(&self, k: u32, a: f64) {
        let (r, g, b) = rgb(k);
        unsafe { cairo_set_source_rgba(self.c, r, g, b, a) }
    }
    pub fn paint(&self, other: &Self, x: f64, y: f64) {
        unsafe {
            cairo_set_source_surface(self.c, other.s, x, y);
            cairo_paint(self.c)
        }
    }
    pub fn cover(&self, other: &Self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        self.save();
        self.clip(x, y, w, h, r);
        let z = (w / other.w).max(h / other.h);
        self.translate(x + (w - other.w * z) / 2., y + (h - other.h * z) / 2.);
        self.scale(z);
        self.paint(other, 0., 0.);
        self.restore()
    }
    fn round(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        use std::f64::consts::FRAC_PI_2 as q;
        let r = r.min(w / 2.).min(h / 2.).max(0.001);
        unsafe {
            cairo_new_path(self.c);
            cairo_arc(self.c, x + w - r, y + r, r, -q, 0.);
            cairo_arc(self.c, x + w - r, y + h - r, r, 0., q);
            cairo_arc(self.c, x + r, y + h - r, r, q, 2. * q);
            cairo_arc(self.c, x + r, y + r, r, 2. * q, 3. * q);
            cairo_close_path(self.c);
        }
    }
    pub fn clip(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        self.round(x, y, w, h, r);
        unsafe { cairo_clip(self.c) }
    }
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, k: u32, a: f64) {
        self.round(x, y, w, h, r);
        self.color(k, a);
        unsafe { cairo_fill(self.c) }
    }
    pub fn edge(&self, x: f64, y: f64, w: f64, h: f64, r: f64, k: u32, a: f64, l: f64) {
        self.round(x, y, w, h, r);
        self.stroke(k, a, l)
    }
    pub fn dot(&self, x: f64, y: f64, r: f64, k: u32, a: f64) {
        self.rect(x - r, y - r, 2. * r, 2. * r, r, k, a)
    }
    pub fn grad(&self, x: f64, y: f64, w: f64, h: f64, r: f64, k: u32, a: f64, k2: u32, a2: f64, hor: bool) {
        self.round(x, y, w, h, r);
        unsafe {
            let p = if hor {
                cairo_pattern_create_linear(x, y, x + w, y)
            } else {
                cairo_pattern_create_linear(x, y, x, y + h)
            };
            for (off, c, alpha) in [(0., k, a), (1., k2, a2)] {
                let (r, g, b) = rgb(c);
                cairo_pattern_add_color_stop_rgba(p, off, r, g, b, alpha);
            }
            cairo_set_source(self.c, p);
            cairo_fill(self.c);
            cairo_pattern_destroy(p)
        }
    }
    fn stroke(&self, k: u32, a: f64, l: f64) {
        self.color(k, a);
        unsafe {
            cairo_set_line_width(self.c, l);
            cairo_stroke(self.c)
        }
    }
    pub fn path(&self, points: &[(f64, f64)], k: u32, a: f64, l: f64) {
        unsafe {
            cairo_move_to(self.c, points[0].0, points[0].1);
            for &(x, y) in &points[1..] {
                cairo_line_to(self.c, x, y)
            }
            if l == 0. {
                self.color(k, a);
                cairo_close_path(self.c);
                cairo_fill(self.c)
            } else {
                self.stroke(k, a, l)
            }
        }
    }
    pub fn line(&self, x: f64, y: f64, u: f64, v: f64, k: u32, a: f64, l: f64) {
        self.path(&[(x, y), (u, v)], k, a, l)
    }
    pub fn arc(&self, x: f64, y: f64, r: f64, start: f64, end: f64, k: u32, l: f64) {
        unsafe {
            cairo_new_path(self.c);
            cairo_arc(self.c, x, y, r, start, end)
        }
        self.stroke(k, 1., l)
    }
    fn font(&self, size: f64, style: u8) {
        unsafe {
            cairo_select_font_face(
                self.c,
                if style == 2 {
                    c"Liberation Mono".as_ptr()
                } else {
                    c"Inter".as_ptr()
                },
                0,
                (style == 1) as i32,
            );
            cairo_set_font_size(self.c, size)
        }
    }
    pub fn width(&self, t: &str, z: f64, style: u8) -> f64 {
        self.font(z, style);
        let mut e = [0.; 6];
        unsafe {
            cairo_text_extents(
                self.c,
                CString::new(t.replace('\0', "")).unwrap().as_ptr(),
                e.as_mut_ptr(),
            )
        };
        e[4]
    }
    pub fn txt(&self, x: f64, y: f64, t: &str, z: f64, style: u8, k: u32) {
        self.font(z, style);
        self.color(k, 1.);
        unsafe {
            cairo_move_to(self.c, x, y);
            cairo_show_text(self.c, CString::new(t.replace('\0', "")).unwrap().as_ptr());
            cairo_new_path(self.c)
        }
    }
    pub fn center(&self, x: f64, y: f64, t: &str, z: f64, style: u8, k: u32) {
        self.txt(x - self.width(t, z, style) / 2., y, t, z, style, k)
    }
    pub fn fit(&self, x: f64, y: f64, t: &str, z: f64, style: u8, k: u32, max: f64) {
        let w = self.width(t, z, style);
        self.txt(x, y, t, z.min(z * max / w.max(1.)), style, k)
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            cairo_destroy(self.c);
            cairo_surface_destroy(self.s)
        }
    }
}
pub struct Art {
    pub wall: Canvas,
    pub blur: Canvas,
    pub hero: Canvas,
}
impl Art {
    pub fn load(path: &str) -> Self {
        let wall = Canvas::new(1280, 768);
        wall.cover(&Canvas::png(&format!("{path}/Borealis.png")), 0., 0., 1280., 768., 0.);
        let small = Canvas::new(42, 25);
        small.cover(&wall, 0., 0., 42., 25., 0.);
        let blur = Canvas::new(1280, 768);
        blur.cover(&small, -20., -20., 1320., 808., 0.);
        let hero = Canvas::new(620, 206);
        hero.cover(&Canvas::png(&format!("{path}/Orbit.png")), 0., 0., 620., 206., 0.);
        Self { wall, blur, hero }
    }
}
