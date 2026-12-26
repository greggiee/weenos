impl App {
    fn discover(&mut self, c: &Canvas) {
        c.cover(&self.art.hero, 439., 178., 620., 206., 21.);
        c.grad(439., 178., 485., 206., 21., 0x130c32, 0.65, 0x170e35, 0., true);
        c.edge(439., 178., 620., 206., 21., WHITE, 0.23, 1.);
        c.dot(471., 211., 4., 0xffb77d, 1.);
        c.txt(484., 216., &self.tr(27).to_uppercase(), 12., 1, 0xffdac7);
        c.txt(465., 271., "Orbit Rush", 41., 1, WHITE);
        c.txt(468., 299., "Ween Arcade    /    Offline", 15., 0, 0xeee7ff);
        let hover = self.box_at(466., 322., 127., 40., Launch(0));
        c.rect(466., 322., 127., 40., 20., if hover { self.ac() } else { WHITE }, 1.);
        c.symbol(11, 483., 334., 16., 0x211539);
        c.fit(509., 348., self.tr(9), 15., 1, 0x211539, 68.);
        c.txt(439., 428., self.tr(12), 20., 1, WHITE);
        self.button(c, 948., 402., 111., self.tr(2), Page(1), false);
        for i in 1..=3 {
            let x = 439. + (i - 1) as f64 * 212.;
            let (title, desc, icon, _) = CATALOG[i];
            let over = self.box_at(x, 455., 196., 132., Launch(i));
            c.rect(x, 455., 196., 132., 19., WHITE, if over { 0.20 } else { 0.085 });
            c.edge(x, 455., 196., 132., 19., WHITE, if over { 0.53 } else { 0.18 }, 1.);
            c.icon(icon, x + 15., 470., 43.);
            c.symbol(
                if self.live || i == 2 {
                    5
                } else if self.installed[i] {
                    11
                } else {
                    20
                },
                x + 155.,
                480.,
                21.,
                PALE,
            );
            c.txt(x + 16., 542., title, 17., 1, WHITE);
            c.txt(x + 16., 565., desc, 13., 0, PALE);
        }
    }
    fn catalogue(&mut self, c: &Canvas) {
        let items = self.items();
        if items.is_empty() {
            c.center(750., 360., self.tr(26), 21., 0, PALE);
        }
        for (j, &i) in items.iter().skip(self.offset).take(5).enumerate() {
            let y = 176. + j as f64 * 73.;
            let (title, sub, id, _) = CATALOG[i];
            let hover = self.box_at(439., y, 620., 65., Launch(i));
            c.rect(439., y, 620., 65., 15., WHITE, if hover { 0.15 } else { 0.058 });
            c.icon(id, 450., y + 11., 43.);
            c.txt(508., y + 28., title, 16., 1, WHITE);
            c.txt(508., y + 48., sub, 12., 0, MUTED);
            let label = if i == 0 {
                9
            } else if self.live || i == 2 {
                24
            } else if self.installed[i] {
                10
            } else {
                11
            };
            self.button(c, 920., y + 15., 124., self.tr(label), Launch(i), false);
        }
        if items.len() > 5 {
            self.button(c, 439., 557., 52., "↑", Scroll(-1), false);
            self.button(c, 498., 557., 52., "↓", Scroll(1), false);
            c.txt(
                569.,
                580.,
                &format!("{} – {}   /   {}", self.offset + 1, self.offset + 5, items.len()),
                14.,
                0,
                PALE,
            );
        }
        if !self.live {
            self.button(c, 885., 557., 173., "GNOME Software", External(6), false);
        }
    }
    fn settings(&mut self, c: &Canvas) {
        for (i, (name, k, _, _)) in THEMES.iter().enumerate() {
            let x = 469. + i as f64 * 79.;
            let over = self.box_at(x - 33., 171., 71., 65., Set(0, i));
            c.dot(x, 193., 15., *k, 1.);
            if self.p.theme == i || over {
                c.edge(x - 19., 174., 38., 38., 20., *k, 1., 2.)
            }
            if self.p.theme == i {
                c.symbol(10, x - 10., 183., 20., 0x131936)
            }
            c.center(x, 231., name, 12., 0, PALE);
        }
        c.txt(440., 275., self.tr(15), 15., 1, WHITE);
        for (i, t) in LAYOUTS.iter().enumerate() {
            self.button(c, 620. + i as f64 * 149., 252., 139., t, Set(1, i), self.p.layout == i);
        }
        for (i, (key, id, on)) in [
            (16, 2, self.p.motion),
            (19, 3, self.p.glass),
            (18, 5, false),
            (36, 6, false),
            (34, 7, self.p.game),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 440. + (i % 2) as f64 * 321.;
            let y = 304. + (i / 2) as f64 * 51.;
            c.fit(x, y + 22., self.tr(key), 15., 0, PALE, 192.);
            let t = match id {
                5 => ["24", "32", "40"][self.p.cursor],
                6 => ["10 pt", "12 pt", "15 pt"][self.p.font],
                _ => self.tr(32 + on as usize),
            };
            self.button(c, x + 204., y, 92., t, Set(id, 0), on);
        }
        if !self.live {
            self.button(c, 761., 406., 296., self.tr(14), External(3), false)
        }
        c.line(441., 458., 1059., 458., WHITE, 0.15, 1.);
        c.txt(440., 486., self.tr(17), 15., 1, WHITE);
        if !self.live {
            self.button(c, 874., 465., 183., "GNOME • Region", External(2), false)
        }
        for i in 0..8 {
            self.button(
                c,
                439. + (i % 4) as f64 * 157.,
                503. + (i / 4) as f64 * 44.,
                148.,
                tr(0, i),
                Set(4, i),
                self.p.lang == i,
            );
        }
    }
    fn term(&mut self, c: &Canvas) {
        self.button(
            c,
            898.,
            116.,
            161.,
            &format!("{} pt   •   Aa", [10, 12, 15][self.p.font]),
            Set(6, 0),
            false,
        );
        c.rect(
            435.,
            170.,
            627.,
            425.,
            19.,
            0x060b1e,
            if self.p.glass { 0.76 } else { 1. },
        );
        c.edge(435., 170., 627., 425., 19., WHITE, 0.14, 1.);
        c.save();
        c.clip(449., 180., 599., 401., 3.);
        let z = [13., 16., 19.][self.p.font];
        let l = z * 1.45;
        let n = (349_f64 / l) as usize;
        let start = self.lines.len().saturating_sub(n);
        let lines = &self.lines[start..];
        for (i, s) in lines.iter().enumerate() {
            c.fit(
                456.,
                205. + i as f64 * l,
                s,
                z,
                2,
                if s.starts_with('>') || s.starts_with("Ween") {
                    self.ac()
                } else {
                    PALE
                },
                588.,
            );
        }
        let y = 205. + lines.len() as f64 * l;
        let suffix = self
            .cmd
            .chars()
            .rev()
            .take((490. / (0.6 * z)) as usize)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>();
        let t = if self.shell.is_some() {
            "…".to_string()
        } else {
            format!("$ {suffix}")
        };
        c.txt(456., y, &t, z, 2, WHITE);
        c.rect(459. + c.width(&t, z, 2), y - z + 2., 2., z, 1., self.ac(), 1.);
        c.restore();
    }
    fn system(&mut self, c: &Canvas) {
        c.icon(5, 439., 182., 62.);
        c.txt(520., 207., "Ween OS   0.1.0", 23., 1, WHITE);
        c.txt(
            520.,
            234.,
            if self.live {
                "Borealis Live    /    Fedora 45    /    x86_64"
            } else {
                "Borealis    /    Fedora    /    x86_64"
            },
            15.,
            0,
            PALE,
        );
        for (i, (k, v)) in [
            ("Kernel", self.hw.kernel.as_str()),
            ("RAM", &self.hw.mem),
            ("GPU", &self.hw.gpu),
            ("Secure Boot", if self.hw.secure { self.tr(33) } else { "—" }),
            ("UI", "Rust • Cairo"),
            (
                "GameMode",
                if self.live {
                    "—"
                } else {
                    self.tr(32 + self.p.game as usize)
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 289. + i as f64 * 39.;
            c.txt(441., y, k, 15., 0, MUTED);
            c.fit(630., y, v, 15., 1, WHITE, 423.);
            c.line(440., y + 13., 1055., y + 13., WHITE, 0.1, 1.);
        }
        if self.hw.gpu.contains("NVIDIA") && !self.live {
            self.button(c, 869., 199., 181., "NVIDIA • Driver", External(8), false);
        }
        if self.live {
            c.txt(
                441.,
                538.,
                self.label(
                    "Offline Live rendszer • A játék és a terminál helyben fut.",
                    "Offline Live system • Game and shell run locally.",
                ),
                15.,
                0,
                PALE,
            );
            c.txt(441., 571., "github.com/greggiee/weenos", 15., 1, self.ac());
        } else {
            self.button(c, 438., 535., 203., self.tr(20), External(1), true);
            self.button(c, 653., 535., 203., "Ween OS • GitHub", Link(3), false);
            self.button(c, 868., 535., 188., "GNOME", External(7), false)
        }
    }
    fn avatar(&self, c: &Canvas, x: f64, y: f64, r: f64) {
        let (k, b) = match self.p.avatar {
            0 => (0x97e9ff, 0x3e48d7),
            n => (THEMES[n].1, THEMES[n].2),
        };
        c.grad(x - r, y - r, r * 2., r * 2., r, k, 1., b, 1., false);
        c.edge(x - r, y - r, r * 2., r * 2., r, WHITE, 0.45, 1.);
        c.center(
            x,
            y + r * 0.36,
            &self.p.name.chars().take(1).collect::<String>().to_uppercase(),
            r,
            1,
            WHITE,
        )
    }
    fn profile(&mut self, c: &Canvas) {
        self.avatar(c, 498., 239., 56.);
        c.txt(588., 212., self.tr(23), 14., 0, PALE);
        c.rect(587., 226., 311., 45., 14., WHITE, 0.1);
        self.box_at(587., 226., 311., 45., Edit);
        c.fit(
            605.,
            255.,
            if self.typing && self.name.is_empty() {
                "|"
            } else {
                &self.name
            },
            18.,
            1,
            WHITE,
            271.,
        );
        self.button(c, 922., 231., 134., self.tr(35), Save, true);
        for i in 0..6 {
            let x = 608. + i as f64 * 53.;
            c.dot(x, 312., 15., THEMES[i].1, 1.);
            if i == self.p.avatar {
                c.symbol(10, x - 10., 302., 20., 0x131a26)
            }
            self.box_at(x - 20., 289., 41., 44., Set(8, i));
        }
        c.line(440., 363., 1058., 363., WHITE, 0.18, 1.);
        c.txt(
            440.,
            405.,
            if self.live {
                self.label("Live vendégprofil", "Live guest profile")
            } else {
                "GNOME • GDM"
            },
            20.,
            1,
            WHITE,
        );
        if self.live {
            c.txt(
                440.,
                445.,
                self.label(
                    "A próba nem kér jelszót. A név és a szín a vendégprofilhoz tartozik.",
                    "No password in Live mode. Name and colour are for this guest.",
                ),
                15.,
                0,
                PALE,
            );
            self.button(c, 440., 502., 224., self.tr(30), Page(12), true);
        } else {
            self.button(c, 440., 475., 180., self.tr(7), External(0), true);
            self.button(c, 631., 475., 198., self.tr(40), External(4), false);
            self.button(c, 840., 475., 212., self.tr(30), External(5), false);
        }
    }
    fn lock(&mut self, c: &Canvas) {
        c.rect(0., 0., W, H, 0., 0x091734, 0.35);
        c.center(640., 192., &self.time, 76., 1, WHITE);
        self.glass(c, 440., 246., 400., 320., 37., 0.46);
        self.avatar(c, 640., 333., 50.);
        c.center(640., 430., &self.p.name, 25., 1, WHITE);
        self.button(c, 538., 467., 204., self.tr(29), Login, true);
        c.center(640., 537., "Ween OS   /   Live", 13., 0, PALE);
    }
    fn power(&mut self, c: &Canvas) {
        c.symbol(7, 702., 213., 88., self.ac());
        c.center(
            750.,
            364.,
            if self.live { self.tr(39) } else { "Ween Store" },
            30.,
            1,
            WHITE,
        );
        if self.live {
            c.center(
                750.,
                409.,
                self.label(
                    "Az ISO csak külön adatlemezzel őrzi meg a beállításokat.",
                    "Live settings only persist with a separate data disk.",
                ),
                15.,
                0,
                PALE,
            )
        }
        self.button(c, 536., 484., 200., self.tr(21), Page(self.prev), false);
        self.button(
            c,
            754.,
            484.,
            200.,
            if self.live { self.tr(39) } else { self.tr(8) },
            Quit,
            true,
        );
    }
    fn epic(&mut self, c: &Canvas) {
        self.button(c, 918., 116., 136., self.tr(21), Page(self.prev), false);
        c.icon(17, 440., 190., 61.);
        c.txt(519., 215., "Epic Games Launcher", 22., 1, WHITE);
        c.txt(
            519.,
            241.,
            "Linux Beta   /   Proton   /   Easy Anti-Cheat v2",
            15.,
            0,
            PALE,
        );
        let vm = self.live || self.hw.vm;
        for (i, t) in [
            if vm {
                self.label(
                    "A helyi játék virtuális gépen nem támogatott.",
                    "Local play is unsupported in virtual machines.",
                )
            } else {
                self.label(
                    "Fizikai gép • Ellenőrizd az Epic követelményeit.",
                    "Physical PC • Check Epic’s requirements.",
                )
            },
            if self.hw.secure {
                "UEFI Secure Boot   ✓"
            } else {
                "UEFI Secure Boot   —"
            },
            self.label(
                "Az Epic által elfogadott kulcs és EAC-beállítás is szükséges.",
                "An Epic-recognized key and EAC configuration are also required.",
            ),
            self.label(
                "A sikeres indítást csak a játék tudja igazolni.",
                "Only the game can confirm compatibility.",
            ),
        ]
        .iter()
        .enumerate()
        {
            c.fit(440., 305. + i as f64 * 41., t, 16., 0, PALE, 610.)
        }
        if !vm {
            for (i, s) in ["TPM 2.0", "Lockdown", "BPF LSM", "Kexec off", "IOMMU"]
                .iter()
                .enumerate()
            {
                let x = 441. + i as f64 * 124.;
                c.dot(x + 5., 456., 4., if self.hw.eac[i] { 0x6abdef } else { 0xffae85 }, 1.);
                c.txt(x + 17., 461., s, 13., 1, PALE);
            }
        }
        if self.live {
            c.txt(440., 503., self.tr(38), 16., 1, self.ac());
            c.txt(
                440.,
                540.,
                "launcher.epicgames.com    /    xbox.com/play",
                15.,
                0,
                WHITE,
            );
        } else {
            self.button(c, 440., 479., 192., "Epic Launcher", Link(0), !vm);
            self.button(c, 644., 479., 193., "Epic • Linux", Link(1), false);
            self.button(c, 849., 479., 208., "EAC • Setup", Link(4), false);
            self.button(c, 440., 535., 617., "Xbox Cloud Gaming", Link(2), vm);
        }
    }
    fn detail(&mut self, c: &Canvas) {
        let (_, sub, id, pkg) = CATALOG[self.selected];
        self.button(c, 918., 116., 136., self.tr(21), Page(self.prev), false);
        c.icon(id, 440., 195., 77.);
        c.txt(542., 225., sub, 20., 1, WHITE);
        c.txt(542., 257., pkg, 16., 0, PALE);
        if self.live {
            c.txt(440., 332., self.tr(38), 23., 1, self.ac());
            c.fit(
                440.,
                378.,
                self.label(
                    "A Live ISO offline működik. A teljes kiadásban a Ween Store",
                    "This ISO is offline. Ween Store on the desktop edition installs",
                ),
                16.,
                0,
                PALE,
                611.,
            );
            c.fit(
                440.,
                405.,
                self.label(
                    "a Flathubról telepít. Az Orbit Rush most is játszható.",
                    "apps from Flathub. You can play Orbit Rush here.",
                ),
                16.,
                0,
                PALE,
                610.,
            );
            self.button(c, 440., 474., 210., "Orbit Rush", Launch(0), true);
        } else {
            c.txt(440., 338., "Flathub   •   Flatpak   /   --user", 17., 0, PALE);
            c.fit(
                440.,
                378.,
                self.label(
                    "Jóváhagyás után a program és a függőségei is letöltődnek.",
                    "Confirm to download this app and its dependencies.",
                ),
                16.,
                0,
                PALE,
                612.,
            );
            if self.installed[self.selected] {
                self.button(c, 440., 433., 190., self.tr(10), Launch(self.selected), true)
            } else if self.install.is_none() {
                self.button(c, 440., 433., 190., self.tr(11), Install, true)
            }
            c.txt(440., 509., &self.msg, 15., 0, PALE);
        }
    }
}
