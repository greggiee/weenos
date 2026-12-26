use crate::{game::Game, paint::*, system::*};
use std::{sync::mpsc::Receiver, time::Instant};
pub const W: f64 = 1280.;
pub const H: f64 = 768.;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Page(usize),
    Launch(usize),
    Set(usize, usize),
    Start,
    Quit,
    Link(usize),
    External(usize),
    Install,
    Edit,
    Save,
    Login,
    Scroll(i32),
    Clear,
}
use Act::*;
pub struct App {
    pub p: Prefs,
    pub screen: usize,
    pub x: f64,
    pub y: f64,
    pub dirty: bool,
    pub done: bool,
    pub live: bool,
    pub game: Game,
    pub hw: Hardware,
    pub installed: [bool; 9],
    pub time: String,
    pub art: Art,
    pub query: String,
    pub typing: bool,
    pub name: String,
    pub offset: usize,
    pub selected: usize,
    pub cmd: String,
    pub lines: Vec<String>,
    pub msg: String,
    pub prev: usize,
    pub since: Instant,
    pub hover: Instant,
    pub hovered: Option<Act>,
    pub boxes: Vec<(f64, f64, f64, f64, Act)>,
    shell: Option<Receiver<String>>,
    install: Option<(usize, Receiver<bool>)>,
    history: Vec<String>,
    cursor: usize,
}
impl App {
    pub fn new(live: bool, dir: &str, p: Prefs) -> Self {
        let hw = Hardware::detect();
        let name = p.name.clone();
        let lines = vec![
            "Ween Terminal   /   GNU Bash".into(),
            format!("Linux {}    •    {}", hw.kernel, hw.mem),
            "".into(),
            "  uname -a       free -h       ls /bin       clear".into(),
            "".into(),
        ];
        Self {
            p,
            screen: 0,
            x: 1106.,
            y: 524.,
            dirty: true,
            done: false,
            live,
            game: Game::new(),
            hw,
            installed: installed(live),
            time: clock(),
            art: Art::load(dir),
            query: String::new(),
            typing: false,
            name,
            offset: 0,
            selected: 1,
            cmd: String::new(),
            lines,
            msg: String::new(),
            prev: 0,
            since: Instant::now(),
            hover: Instant::now(),
            hovered: None,
            boxes: vec![],
            shell: None,
            install: None,
            history: vec![],
            cursor: 0,
        }
    }
    pub fn page(&mut self, n: usize) {
        if self.screen <= 6 {
            self.prev = self.screen
        }
        self.screen = n;
        self.dirty = true;
        self.since = Instant::now();
        self.offset = 0;
        self.query.clear();
        self.typing = false;
        self.msg.clear();
        self.boxes.clear();
        self.hovered = None;
        if n == 9 {
            self.game = Game::new()
        }
        if n == 3 && !self.live {
            run("ptyxis", &[]);
        }
        println!("Ween page {n}");
    }
    pub fn tick(&mut self) {
        if self.p.motion && (self.since.elapsed().as_millis() < 240 || self.hover.elapsed().as_millis() < 160) {
            self.dirty = true
        }
        if self.screen == 9 && self.game.playing {
            self.game.tick();
            self.dirty = true;
            if self.game.score > self.p.record {
                self.p.record = self.game.score;
                self.p.save()
            }
        }
        if let Some(rx) = &self.shell {
            if let Ok(s) = rx.try_recv() {
                self.lines.extend(
                    s.lines()
                        .take(200)
                        .map(|s| s.chars().filter(|c| !c.is_control()).take(200).collect::<String>()),
                );
                self.shell = None;
                self.dirty = true;
            }
        }
        if let Some((i, rx)) = &self.install {
            if let Ok(ok) = rx.try_recv() {
                self.installed[*i] = ok;
                self.msg = if ok {
                    "✓  OK"
                } else {
                    "Flatpak • Check network / Flathub"
                }
                .into();
                self.install = None;
                self.dirty = true;
            }
        }
        let t = clock();
        if t != self.time {
            self.time = t;
            self.dirty = true
        }
    }
    pub fn point(&mut self, x: f64, y: f64) {
        self.x = x.clamp(0., W - 1.);
        self.y = y.clamp(0., H - 1.);
        let next = self.hit();
        if self.hovered != next {
            self.hovered = next;
            self.hover = Instant::now()
        }
        self.dirty = true;
    }
    fn hit(&self) -> Option<Act> {
        self.boxes
            .iter()
            .rev()
            .find(|(x, y, w, h, _)| self.x >= *x && self.x < *x + *w && self.y >= *y && self.y < *y + *h)
            .map(|v| v.4)
    }
    pub fn click(&mut self) {
        if let Some(a) = self.hit() {
            self.act(a)
        }
    }
    pub fn act(&mut self, a: Act) {
        self.dirty = true;
        match a {
            Page(n) => self.page(n),
            Quit => self.done = true,
            Start => self.game.start(),
            Link(i) => {
                if !self.live {
                    run("xdg-open", &[URLS[i]]);
                }
            }
            External(i) => {
                if !self.live {
                    match i {
                        0 => {
                            run("gnome-control-center", &["system", "users"]);
                        }
                        1 => {
                            run("gnome-software", &["--mode=updates"]);
                        }
                        2 => {
                            run("gnome-control-center", &["system", "region"]);
                        }
                        3 => {
                            run("gnome-control-center", &["background"]);
                        }
                        4 => {
                            run("loginctl", &["lock-session"]);
                        }
                        5 => {
                            run("gnome-session-quit", &["--logout"]);
                        }
                        6 => {
                            run("gnome-software", &[]);
                        }
                        7 => {
                            run("gnome-control-center", &["system"]);
                        }
                        8 => {
                            run("gnome-software", &["--search=NVIDIA"]);
                        }
                        _ => (),
                    }
                }
            }
            Launch(i) => {
                self.selected = i;
                if i == 0 {
                    self.page(9)
                } else if i == 2 {
                    self.page(10)
                } else if self.installed[i] {
                    if !launch(i, self.p.game) {
                        self.msg = "Launch failed".into()
                    }
                } else {
                    self.page(11)
                }
            }
            Install => {
                if !self.live && self.install.is_none() && !CATALOG[self.selected].3.is_empty() {
                    self.install = Some((self.selected, install(self.selected)));
                    self.msg = "Flatpak   •   …".into()
                }
            }
            Set(id, n) => {
                match id {
                    0 => self.p.theme = n,
                    1 => self.p.layout = n,
                    2 => self.p.motion = !self.p.motion,
                    3 => self.p.glass = !self.p.glass,
                    4 => self.p.lang = n,
                    5 => self.p.cursor = (self.p.cursor + 1) % 3,
                    6 => self.p.font = (self.p.font + 1) % 3,
                    7 => self.p.game = !self.p.game,
                    8 => self.p.avatar = n,
                    _ => (),
                }
                self.p.save();
                if !self.live && !matches!(id, 4 | 7 | 8) {
                    let p = self.p.clone();
                    std::thread::spawn(move || p.apply());
                }
            }
            Edit => {
                self.typing = true;
                self.name.clear()
            }
            Save => {
                if !self.name.trim().is_empty() {
                    self.p.name = self.name.trim().to_string();
                    self.p.save()
                }
                self.typing = false;
                self.name = self.p.name.clone()
            }
            Login => self.page(0),
            Scroll(d) => {
                self.offset = self
                    .offset
                    .saturating_add_signed(d as isize)
                    .min(self.items().len().saturating_sub(5))
            }
            Clear => {
                self.query.clear();
                self.offset = 0;
            }
        }
    }
    pub fn items(&self) -> Vec<usize> {
        (0..CATALOG.len())
            .filter(|&i| {
                (self.screen != 2 || self.installed[i])
                    && format!("{} {}", CATALOG[i].0, CATALOG[i].1)
                        .to_lowercase()
                        .contains(&self.query.to_lowercase())
            })
            .collect()
    }
    pub fn key(&mut self, k: &str, down: bool) {
        if self.screen == 9 {
            match k {
                "Left" | "a" | "A" => self.game.left = down,
                "Right" | "d" | "D" => self.game.right = down,
                " " | "Enter" if down && !self.game.playing => self.act(Start),
                _ => (),
            }
        }
        if !down {
            return;
        }
        self.dirty = true;
        if self.screen == 12 {
            if k == "Enter" {
                self.act(Login)
            }
            return;
        }
        if k == "Esc" {
            if self.screen == 8 && !self.live {
                self.done = true
            } else if self.screen == 9 || self.screen >= 10 {
                self.page(self.prev)
            } else {
                self.page(8)
            }
            return;
        }
        match k {
            "F1" => self.page(0),
            "F2" => self.page(1),
            "F3" => self.page(2),
            "F4" => self.page(3),
            "F5" => self.page(4),
            "F6" => self.page(5),
            "F7" => self.page(6),
            "F8" => self.page(7),
            "Enter" if self.screen == 7 => self.act(Quit),
            "Enter" if self.screen == 0 => self.act(Launch(0)),
            "Enter" if self.screen == 8 => self.page(0),
            "Enter" if self.screen == 6 => self.act(Save),
            "Enter" if self.screen == 3 && self.shell.is_none() => self.execute(),
            "Enter" if self.screen == 1 || self.screen == 2 => {
                if let Some(&i) = self.items().get(self.offset) {
                    self.act(Launch(i))
                }
            }
            "Up" | "Down" if self.screen == 3 => {
                self.cursor = if k == "Up" {
                    self.cursor.saturating_sub(1)
                } else {
                    (self.cursor + 1).min(self.history.len())
                };
                self.cmd = self.history.get(self.cursor).cloned().unwrap_or_default()
            }
            "Up" | "Down" if self.screen == 1 || self.screen == 2 => {
                self.act(Scroll(if k == "Up" { -1 } else { 1 }))
            }
            _ => {
                let field = match self.screen {
                    3 => &mut self.cmd,
                    1 | 2 => {
                        self.offset = 0;
                        &mut self.query
                    }
                    6 if self.typing => &mut self.name,
                    _ => return,
                };
                if k == "Back" {
                    field.pop();
                } else if k.chars().count() == 1
                    && field.chars().count() < (if self.screen == 3 { 256 } else { 18 })
                {
                    field.push_str(k)
                }
            }
        }
    }
    fn execute(&mut self) {
        let line = std::mem::take(&mut self.cmd);
        if line.trim().is_empty() {
            return;
        }
        self.history.push(line.clone());
        self.cursor = self.history.len();
        self.lines.push(format!(">  {line}"));
        match line.trim() {
            "clear" => self.lines.clear(),
            "exit" => self.page(8),
            s if s == "cd" || s.starts_with("cd ") => {
                let path = s[2..].trim();
                if let Err(e) = std::env::set_current_dir(if path.is_empty() || path == "~" {
                    home()
                } else {
                    path.into()
                }) {
                    self.lines.push(e.to_string())
                }
            }
            _ => self.shell = Some(terminal(line)),
        }
        if self.lines.len() > 500 {
            self.lines.drain(..300);
        }
    }
    fn tr(&self, id: usize) -> &'static str {
        self.p.tr(id)
    }
    fn hu(&self) -> bool {
        self.p.lang == 0
    }
    fn label(&self, a: &'static str, b: &'static str) -> &'static str {
        if self.hu() {
            a
        } else {
            b
        }
    }
    fn ac(&self) -> u32 {
        THEMES[self.p.theme].1
    }
    fn box_at(&mut self, x: f64, y: f64, w: f64, h: f64, a: Act) -> bool {
        self.boxes.push((x, y, w, h, a));
        self.x >= x && self.x < x + w && self.y >= y && self.y < y + h
    }
    fn button(&mut self, c: &Canvas, x: f64, y: f64, w: f64, t: &str, a: Act, on: bool) {
        let over = self.box_at(x, y, w, 34., a);
        let fill = if on { self.ac() } else { WHITE };
        c.rect(
            x,
            y,
            w,
            34.,
            17.,
            fill,
            if on {
                1.
            } else if over {
                0.25
            } else {
                0.11
            },
        );
        c.edge(x, y, w, 34., 17., WHITE, if over { 0.57 } else { 0.18 }, 1.);
        let z = 13_f64.min(13. * (w - 14.) / c.width(t, 13., 1).max(1.));
        c.center(
            x + w / 2.,
            y + 17. + z * 0.36,
            t,
            z,
            1,
            if on { 0x0b1633 } else { WHITE },
        )
    }
    fn glass(&self, c: &Canvas, x: f64, y: f64, w: f64, h: f64, r: f64, a: f64) {
        for i in [3., 7., 13., 19.] {
            c.rect(x - i, y + 8. - i, w + 2. * i, h + i * 2., r + i, 0x000514, 0.055)
        }
        c.save();
        c.clip(x, y, w, h, r);
        if self.p.glass {
            c.paint(&self.art.blur, 0., 0.)
        }
        let col = THEMES[self.p.theme].2;
        c.rect(x, y, w, h, r, col, if self.p.glass { a } else { 1. });
        c.grad(x, y, w, h, r, 0x9fcaff, 0.105, 0x06102a, 0.19, false);
        c.restore();
        c.edge(x, y, w, h, r, WHITE, 0.35, 1.3);
        c.edge(x + 2., y + 2., w - 4., h - 4., r - 2., WHITE, 0.07, 1.);
    }
    pub fn draw(&mut self, c: &Canvas) {
        self.boxes.clear();
        c.save();
        let scale = (c.w / W).min(c.h / H);
        c.rect(0., 0., c.w, c.h, 0., 0x020820, 1.);
        c.translate((c.w - W * scale) / 2., (c.h - H * scale) / 2.);
        c.scale(scale);
        c.paint(&self.art.wall, 0., 0.);
        if self.p.theme > 0 {
            c.rect(0., 0., W, H, 0., self.ac(), 0.11)
        }
        if self.screen == 12 {
            self.lock(c)
        } else if self.screen == 9 {
            self.game.draw(c, self.p.record, self.hu());
            self.button(c, 36., 18., 100., self.tr(21), Page(self.prev), false);
            if !self.game.playing {
                self.button(
                    c,
                    539.,
                    427.,
                    202.,
                    if self.game.dead { self.tr(25) } else { self.tr(22) },
                    Start,
                    true,
                )
            }
        } else {
            self.bar(c);
            if self.screen != 8 {
                c.save();
                if self.p.motion {
                    let t = (1. - self.since.elapsed().as_secs_f64() / 0.23).clamp(0., 1.).powi(3);
                    c.translate(640., 360. + 28. * t);
                    c.scale(1. - 0.045 * t);
                    c.translate(-640., -360.)
                }
                self.window(c);
                c.restore();
            }
            self.dock(c);
        }
        if self.live {
            c.pointer(self.x, self.y, self.ac(), 1. + self.p.cursor as f64 * 0.26);
        }
        c.restore();
    }
    fn bar(&mut self, c: &Canvas) {
        c.grad(0., 0., W, 54., 0., 0x020920, 0.52, 0x020920, 0., false);
        c.symbol(8, 23., 9., 24., WHITE);
        c.txt(59., 27., "Ween OS", 15., 1, WHITE);
        self.box_at(8., 0., 136., 40., Page(5));
        let mut x = 157.;
        for (n, i) in [(0, 0), (2, 3), (4, 5)] {
            let t = if i == 0 { "Ween Store" } else { self.tr(i) };
            let w = c.width(t, 14., 0);
            if self.box_at(x - 7., 5., w + 17., 31., Page(n)) {
                c.rect(x - 7., 5., w + 17., 31., 9., WHITE, 0.12)
            }
            c.txt(x, 26., t, 14., 0, WHITE);
            x += w + 28.;
        }
        c.symbol(9, 1018., 12., 17., WHITE);
        self.box_at(1006., 4., 39., 34., Page(1));
        c.symbol(4, 1064., 12., 17., WHITE);
        self.box_at(1050., 4., 41., 34., Page(4));
        c.txt(1104., 26., if self.live { "LIVE" } else { "WEEN" }, 12., 1, PALE);
        self.box_at(1094., 0., 58., 40., Page(5));
        c.txt(1169., 27., &self.time, 15., 1, WHITE);
        c.symbol(7, 1236., 10., 20., WHITE);
        self.box_at(1227., 0., 46., 40., Page(7));
    }
    fn dock(&mut self, c: &Canvas) {
        let l = self.p.layout;
        let (x, y, step) = match l {
            1 => (16., 700., 59.),
            2 => (24., 164., 61.),
            _ => (409., 683., 66.),
        };
        match l {
            1 => self.glass(c, 0., 691., 1280., 77., 0., 0.78),
            2 => self.glass(c, 12., 150., 74., 446., 27., 0.5),
            _ => self.glass(c, 393., 669., 494., 80., 28., 0.50),
        }
        if l == 1 {
            c.txt(1160., 735., &self.time, 17., 1, WHITE)
        }
        for (i, id) in [0, 1, 2, 3, 4, 6, 5].iter().copied().enumerate() {
            let a = if id == 1 { Launch(0) } else { Page(id) };
            let off = i as f64 * step + if i >= 5 { 12. } else { 0. };
            let (u, v) = if l == 2 { (x, y + off) } else { (x + off, y) };
            if i == 5 {
                if l == 2 {
                    c.line(u + 6., v - 13., u + 43., v - 13., WHITE, 0.35, 1.)
                } else {
                    c.line(u - 15., v + 4., u - 15., v + 44., WHITE, 0.35, 1.)
                }
            }
            let over = self.box_at(u - 6., v - 8., 61., 68., a);
            let t = if over && self.p.motion {
                1. - (1. - self.hover.elapsed().as_secs_f64() / 0.15).clamp(0., 1.).powi(3)
            } else {
                0.
            };
            c.icon(if id == 1 { 15 } else { id }, u - 4. * t, v - 12. * t, 50. + 8. * t);
            if over {
                let title = match id {
                    0 => "Ween Store",
                    1 => "Orbit Rush",
                    _ => self.tr(id + 1),
                };
                let w = c.width(title, 13., 1) + 24.;
                let xx = if l == 2 { 100. } else { (u + 25. - w / 2.).max(5.) };
                let yy = if l == 2 { v + 7. } else { v - 60. };
                c.rect(xx, yy, w, 32., 13., 0x0a1634, 0.94);
                c.center(xx + w / 2., yy + 21., title, 13., 1, WHITE);
            }
            if self.screen == id || (id == 0 && self.screen == 1) {
                c.dot(u + 25., v + 57., 2.4, WHITE, 1.)
            }
        }
    }
    fn window(&mut self, c: &Canvas) {
        let (x, y, w, h) = (187., 86., 906., 535.);
        self.glass(c, x, y, w, h, 31., 0.67);
        c.save();
        c.clip(x, y, w, h, 31.);
        c.rect(x, y, 218., h, 0., 0x101833, 0.27);
        c.restore();
        c.line(405., 88., 405., 620., WHITE, 0.14, 1.);
        for (i, (color, a)) in [
            (0xff777b, if self.live { Page(8) } else { Quit }),
            (0xffcc66, Page(8)),
            (0x55dfaa, Page(0)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 217. + i as f64 * 21.;
            let over = self.box_at(x - 9., 104., 18., 22., a);
            c.dot(x, 115., if over { 7. } else { 6. }, color, 1.);
        }
        c.icon(0, 211., 152., 37.);
        c.txt(259., 177., "Ween Store", 19., 1, WHITE);
        for (i, id) in [0, 1, 2, 3, 4, 5].into_iter().enumerate() {
            let v = 211. + i as f64 * 45. + if i >= 3 { 27. } else { 0. };
            if i == 3 {
                c.line(216., v - 17., 381., v - 17., WHITE, 0.15, 1.)
            }
            let over = self.box_at(201., v, 190., 39., Page(id));
            let sel = self.screen == id;
            if sel || over {
                c.rect(
                    201.,
                    v,
                    190.,
                    39.,
                    13.,
                    if sel { self.ac() } else { WHITE },
                    if sel { 0.20 } else { 0.09 },
                );
            }
            c.symbol(id, 215., v + 10., 19., if sel { self.ac() } else { PALE });
            c.fit(248., v + 25., self.tr(id + 1), 15., sel as u8, WHITE, 136.);
        }
        if self.box_at(201., 545., 190., 57., Page(6)) {
            c.rect(201., 545., 190., 57., 18., WHITE, 0.09)
        }
        self.avatar(c, 234., 573., 19.);
        c.fit(266., 572., &self.p.name, 15., 1, WHITE, 116.);
        c.txt(266., 590., self.tr(7), 12., 0, MUTED);
        let title = match self.screen {
            7 => self.tr(8),
            10 => "Fortnite",
            11 => CATALOG[self.selected].0,
            n => self.tr(n + 1),
        };
        c.txt(439., 148., title, 28., 1, WHITE);
        if self.screen <= 2 {
            let over = self.box_at(837., 117., 222., 40., if self.screen == 0 { Page(1) } else { Clear });
            c.rect(837., 117., 222., 40., 20., 0x030919, if over { 0.46 } else { 0.3 });
            c.edge(837., 117., 222., 40., 20., WHITE, 0.19, 1.);
            c.symbol(9, 853., 128., 18., PALE);
            c.fit(
                882.,
                143.,
                if self.query.is_empty() {
                    self.tr(13)
                } else {
                    &self.query
                },
                14.,
                0,
                PALE,
                159.,
            );
        }
        match self.screen {
            0 => self.discover(c),
            1 | 2 => self.catalogue(c),
            3 => self.term(c),
            4 => self.settings(c),
            5 => self.system(c),
            6 => self.profile(c),
            7 => self.power(c),
            10 => self.epic(c),
            11 => self.detail(c),
            _ => (),
        }
    }
}
fn clock() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    // localtime_r uses the installed system time zone (Budapest on Live).
    extern "C" {
        fn localtime_r(t: *const i64, out: *mut i64) -> *mut i64;
    }
    let mut tm = [0i64; 16];
    unsafe {
        localtime_r(&t, tm.as_mut_ptr());
    }
    format!("{:02}:{:02}", tm[1] as i32, (tm[0] >> 32) as i32)
}
include!("pages.rs");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogue_and_vm() {
        let mut app = App::new(true, "assets", Prefs::default());
        app.page(1);
        app.query = "fortnite".into();
        assert_eq!(app.items(), vec![2]);
        app.key("Enter", true);
        assert_eq!(app.screen, 10);
        app.page(2);
        assert_eq!(app.items(), vec![0]);
        app.act(Launch(1));
        assert_eq!(app.screen, 11);
        app.act(Install);
        assert!(app.install.is_none());
    }
    #[test]
    fn navigation() {
        let mut app = App::new(true, "assets", Prefs::default());
        let c = Canvas::new(1280, 768);
        app.draw(&c);
        app.point(524., 343.);
        app.click();
        assert_eq!(app.screen, 9);
        app.key(" ", true);
        assert!(app.game.playing);
        app.key("Esc", true);
        assert_eq!(app.screen, 0);
        app.page(12);
        app.key("F4", true);
        assert_eq!(app.screen, 12);
        app.key("Enter", true);
        assert_eq!(app.screen, 0)
    }
}
