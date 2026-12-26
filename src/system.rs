use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{channel, Receiver},
    thread,
};
pub const THEMES: [(&str, u32, u32, &str); 8] = [
    ("Fjord", 0x91dcff, 0x0b1936, "blue"),
    ("Iris", 0xd9aeff, 0x231138, "purple"),
    ("Mint", 0x7affcf, 0x082b2d, "green"),
    ("Ember", 0xffad83, 0x391627, "orange"),
    ("Rose", 0xffabc8, 0x381532, "pink"),
    ("Dune", 0xffdb8b, 0x332913, "yellow"),
    ("Ice", 0x8afaf8, 0x043148, "teal"),
    ("Slate", 0xe2e8fa, 0x10121f, "slate"),
];
pub const LAYOUTS: [&str; 3] = ["Dock", "Taskbar", "Studio"];
pub const URLS: [&str; 5] = [
    "https://launcher.epicgames.com/",
    "https://www.epicgames.com/help/c-34254770/c-33726977/can-i-play-fortnite-on-linux-a22610900",
    "https://www.xbox.com/play/games/fortnite/BT5P2X999VH2",
    "https://github.com/greggiee/weenos/releases",
    "https://www.easy.ac/support/articles",
];
pub const REPO: &str = "https://api.github.com/repos/greggiee/weenos/releases/latest";
pub const CATALOG: [(&str, &str, usize, &str); 9] = [
    ("Orbit Rush", "Ween Arcade", 15, ""),
    ("Steam", "Valve", 16, "com.valvesoftware.Steam"),
    ("Epic Games", "Fortnite • Proton", 17, ""),
    ("Heroic", "Epic, GOG, Amazon", 18, "com.heroicgameslauncher.hgl"),
    ("Lutris", "Wine • PC", 1, "net.lutris.Lutris"),
    ("Prism Launcher", "Minecraft", 18, "org.prismlauncher.PrismLauncher"),
    ("OBS Studio", "Video", 19, "com.obsproject.Studio"),
    ("Discord", "Voice • Chat", 19, "com.discordapp.Discord"),
    ("Bottles", "Windows • Wine", 2, "com.usebottles.bottles"),
];
pub fn run(bin: &str, args: &[&str]) -> bool {
    Command::new(bin).args(args).stdin(Stdio::null()).spawn().is_ok()
}
fn call(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
fn output(bin: &str, args: &[&str]) -> String {
    Command::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}
pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or("/tmp".into()))
}
pub fn state() -> PathBuf {
    home().join(".config/ween")
}
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub theme: usize,
    pub layout: usize,
    pub motion: bool,
    pub glass: bool,
    pub lang: usize,
    pub cursor: usize,
    pub font: usize,
    pub game: bool,
    pub name: String,
    pub record: usize,
    pub avatar: usize,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: 0,
            layout: 0,
            motion: true,
            glass: true,
            lang: 0,
            cursor: 0,
            font: 1,
            game: true,
            name: "Player".to_owned(),
            record: 0,
            avatar: 0,
        }
    }
}
impl Prefs {
    fn parse(s: &str) -> Self {
        let mut p = Self::default();
        for l in s.lines() {
            if let Some((key, value)) = l.split_once('=') {
                let n = value.parse::<usize>().unwrap_or_default();
                match key {
                    "theme" => p.theme = n % 8,
                    "layout" => p.layout = n % 3,
                    "motion" => p.motion = n > 0,
                    "glass" => p.glass = n > 0,
                    "lang" => p.lang = n % 8,
                    "cursor" => p.cursor = n % 3,
                    "font" => p.font = n % 3,
                    "game" => p.game = n > 0,
                    "name" if !value.is_empty() => {
                        p.name = value.chars().filter(|c| !c.is_control()).take(18).collect()
                    }
                    "record" => p.record = n,
                    "avatar" => p.avatar = n % 6,
                    _ => (),
                }
            }
        }
        p
    }
    pub fn load() -> Self {
        Self::parse(&fs::read_to_string(state().join("settings")).unwrap_or_default())
    }
    fn encode(&self) -> String {
        format!("theme={}\nlayout={}\nmotion={}\nglass={}\nlang={}\ncursor={}\nfont={}\ngame={}\nname={}\nrecord={}\navatar={}\n",self.theme,self.layout,self.motion as u8,self.glass as u8,self.lang,self.cursor,self.font,self.game as u8,self.name,self.record,self.avatar)
    }
    pub fn save(&self) {
        let dir = state();
        let f = dir.join(format!("tmp-{}", std::process::id()));
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&dir)?;
            fs::File::create_new(&f)?.write_all(self.encode().as_bytes())?;
            fs::rename(&f, dir.join("settings"))
        };
        if let Err(e) = write() {
            eprintln!("Preferences: {e}")
        }
    }
    pub fn tr(&self, id: usize) -> &'static str {
        tr(id, self.lang)
    }
    pub fn apply(&self) {
        let dock = "org.gnome.shell.extensions.dash-to-dock";
        let interface = "org.gnome.desktop.interface";
        let set = |schema: &str, key: &str, v: &str| {
            call("gsettings", &["set", schema, key, v]);
        };
        set(interface, "accent-color", THEMES[self.theme].3);
        set(interface, "cursor-theme", "Ween");
        set(interface, "cursor-size", ["24", "32", "40"][self.cursor]);
        set(
            interface,
            "enable-animations",
            if self.motion { "true" } else { "false" },
        );
        set(dock, "extend-height", if self.layout == 1 { "true" } else { "false" });
        set(dock, "dock-position", if self.layout == 2 { "LEFT" } else { "BOTTOM" });
        set(dock, "dock-fixed", if self.layout == 1 { "true" } else { "false" });
        set(
            dock,
            "always-center-icons",
            if self.layout == 1 { "false" } else { "true" },
        );
        set(dock, "background-opacity", if self.glass { "0.46" } else { "1.0" });
        set("org.gnome.Ptyxis", "use-system-font", "false");
        set(
            "org.gnome.Ptyxis",
            "font-name",
            ["Adwaita Mono 10", "Adwaita Mono 12", "Adwaita Mono 15"][self.font],
        );
        let uuid = output("gsettings", &["get", "org.gnome.Ptyxis", "default-profile-uuid"])
            .trim_matches('\'')
            .to_string();
        if !uuid.is_empty() && uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            set(
                &format!("org.gnome.Ptyxis.Profile:/org/gnome/Ptyxis/Profiles/{uuid}/"),
                "opacity",
                if self.glass { "0.88" } else { "1.0" },
            );
        }
    }
}
pub fn tr(id: usize, lang: usize) -> &'static str {
    include_str!("locale.tsv")
        .lines()
        .nth(id)
        .unwrap()
        .split('|')
        .nth(lang)
        .unwrap()
}
pub struct Hardware {
    pub gpu: String,
    pub kernel: String,
    pub mem: String,
    pub secure: bool,
    pub vm: bool,
    pub eac: [bool; 5],
}
impl Hardware {
    pub fn detect() -> Self {
        let read = |s: &str| fs::read_to_string(s).unwrap_or_default().trim().to_string();
        let kernel = read("/proc/sys/kernel/osrelease");
        let mem = read("/proc/meminfo")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0)
            / 1024;
        let mut gpu = vec![];
        if let Ok(devices) = fs::read_dir("/sys/bus/pci/devices") {
            for d in devices.flatten() {
                let p = d.path();
                if !fs::read_to_string(p.join("class"))
                    .unwrap_or_default()
                    .starts_with("0x03")
                {
                    continue;
                }
                let id = fs::read_to_string(p.join("vendor")).unwrap_or_default();
                let name = match id.trim() {
                    "0x10de" => "NVIDIA",
                    "0x1002" => "AMD",
                    "0x8086" => "Intel",
                    "0x1234" => "QEMU",
                    "0x1af4" => "VirtIO",
                    "0x80ee" => "VirtualBox",
                    "0x15ad" => "VMware",
                    _ => "GPU",
                };
                let driver = fs::read_link(p.join("driver"))
                    .ok()
                    .and_then(|x| x.file_name().map(|n| n.to_string_lossy().to_string()))
                    .unwrap_or("—".into());
                gpu.push(format!("{name} / {driver}"));
            }
        }
        let secure = fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")
            .is_ok_and(|v| v.get(4) == Some(&1));
        let vm = read("/proc/cpuinfo").split_whitespace().any(|s| s == "hypervisor")
            || Path::new("/usr/bin/systemd-detect-virt").exists()
                && call("systemd-detect-virt", &["--quiet", "--vm"]);
        let eac = [
            read("/sys/class/tpm/tpm0/tpm_version_major") == "2",
            read("/sys/kernel/security/lockdown").contains("[integrity]"),
            read("/sys/kernel/security/lsm").split(',').any(|x| x == "bpf"),
            read("/proc/sys/kernel/kexec_load_disabled") == "1",
            fs::read_dir("/sys/kernel/iommu_groups").is_ok_and(|mut d| d.next().is_some()),
        ];
        Self {
            gpu: gpu.join(" + "),
            kernel,
            mem: format!("{mem} MiB"),
            secure,
            vm,
            eac,
        }
    }
}
pub fn installed(live: bool) -> [bool; 9] {
    let mut status = [false; 9];
    status[0] = true;
    if !live {
        let f = output("flatpak", &["list", "--app", "--columns=application"]);
        for (i, c) in CATALOG.iter().enumerate().skip(1) {
            status[i] = !c.3.is_empty() && f.lines().any(|s| s == c.3)
        }
        status[1] |= Path::new("/usr/bin/steam").exists();
    }
    status
}
pub fn install(i: usize) -> Receiver<bool> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let id = CATALOG[i].3;
        let ok = !id.is_empty()
            && call(
                "flatpak",
                &[
                    "remote-add",
                    "--user",
                    "--if-not-exists",
                    "flathub",
                    "https://flathub.org/repo/flathub.flatpakrepo",
                ],
            )
            && call(
                "flatpak",
                &["install", "--user", "--noninteractive", "-y", "flathub", id],
            );
        let _ = tx.send(ok);
    });
    rx
}
pub fn launch(i: usize, game: bool) -> bool {
    let mut args = vec!["flatpak", "run", CATALOG[i].3];
    if i == 1 && Path::new("/usr/bin/steam").exists() {
        args = vec!["steam"];
    }
    if game && i <= 5 && Path::new("/usr/bin/gamemoderun").exists() {
        args.insert(0, "gamemoderun");
    }
    run(args[0], &args[1..])
}
pub fn terminal(line: String) -> Receiver<String> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let result = (|| -> std::io::Result<String> {
            let mut child = Command::new("timeout")
                .args([
                    "-k",
                    "1",
                    "8",
                    "bash",
                    "--noprofile",
                    "--norc",
                    "-c",
                    "exec 2>&1; eval \"$1\"",
                    "ween",
                    &line,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()?;
            let mut buf = vec![];
            child.stdout.take().unwrap().take(16384).read_to_end(&mut buf)?;
            let status = child.wait()?;
            let mut out = String::from_utf8_lossy(&buf).to_string();
            if !status.success() {
                out.push_str(&format!("\n[{status}]"))
            }
            Ok(out)
        })();
        let _ = tx.send(result.unwrap_or_else(|e| e.to_string()));
    });
    rx
}
// Notification only. Never run binaries, commands or scripts received from a release.
pub fn check_updates() {
    let tag = output(
        "curl",
        &["--fail", "--silent", "--max-time", "15", "--proto", "=https", REPO],
    );
    let Some(tag) = tag
        .split_once("\"tag_name\"")
        .and_then(|(_, v)| v.trim_start().strip_prefix(':'))
        .and_then(|v| v.trim_start().strip_prefix('"'))
        .and_then(|v| v.split('"').next())
    else {
        return;
    };
    if let (Some(next), Some(now)) = (version(tag), version(env!("CARGO_PKG_VERSION"))) {
        let seen = state().join("notified");
        if next > now
            && fs::read_to_string(&seen).unwrap_or_default() != tag
            && call(
                "notify-send",
                &[
                    "--app-name=Ween OS",
                    "Ween OS",
                    &format!("{} • {}  →  Ween Store", Prefs::load().tr(20), tag),
                ],
            )
        {
            let _ = fs::create_dir_all(state());
            let _ = fs::write(seen, tag);
        }
    }
}
fn version(s: &str) -> Option<[u32; 3]> {
    if s.len() > 32 || !s.bytes().all(|c| c.is_ascii_digit() || c == b'.' || c == b'v') {
        return None;
    }
    let v = s
        .strip_prefix('v')
        .unwrap_or(s)
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u32>, _>>()
        .ok()?;
    v.try_into().ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefs() {
        let p = Prefs::parse("theme=12\nname=Áron\ngame=0\nlang=88");
        assert_eq!(p.theme, 4);
        assert_eq!(p.lang, 0);
        assert!(!p.game);
        assert_eq!(Prefs::parse(&p.encode()), p);
    }
    #[test]
    fn locales() {
        for line in include_str!("locale.tsv").lines() {
            assert_eq!(line.split('|').filter(|x| !x.is_empty()).count(), 8);
        }
    }
    #[test]
    fn versions() {
        assert!(version("v1.10.0") > version("1.2.9"));
        assert!(version("v1.1.0-rc.2").is_none());
    }
    #[test]
    fn apps() {
        for c in CATALOG.iter().skip(1) {
            if c.0 != "Epic Games" {
                assert!(c.3.contains('.'));
            }
        }
    }
}
