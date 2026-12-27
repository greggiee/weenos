//! The machine itself: graphics cards, what games ask for, updates.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub use crate::parts::{apart, draw_with, start};

use crate::install;

const TOOLS: &str = "/usr/libexec/ween";
/// Written by ween-updates.service, one `name version repository` per line.
const UPDATES: &str = "/var/lib/ween/updates";
const EPIC: &str = "https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/installer/download/EpicGamesLauncher-x86_64.AppImage";

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn folder(path: &str) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Amd,
    Intel,
    Nvidia,
    Other,
}

#[derive(Clone, Debug)]
pub struct Card {
    pub maker: Maker,
    pub driver: String,
}

pub fn cards() -> Vec<Card> {
    folder("/sys/bus/pci/devices")
        .filter(|device| read(device.join("class")).starts_with("0x03"))
        .map(|device| Card {
            maker: match read(device.join("vendor")).trim() {
                "0x1002" => Maker::Amd,
                "0x8086" => Maker::Intel,
                "0x10de" => Maker::Nvidia,
                _ => Maker::Other,
            },
            driver: fs::read_link(device.join("driver"))
                .ok()
                .and_then(|link| Some(link.file_name()?.to_string_lossy().into_owned()))
                .unwrap_or_default(),
        })
        .collect()
}

pub fn processor() -> String {
    read("/proc/cpuinfo")
        .lines()
        .find_map(|line| line.strip_prefix("model name")?.split_once(':'))
        .map(|(_, name)| name.trim().to_string())
        .unwrap_or_default()
}

/// Used and total memory, GiB.
pub fn memory() -> (f32, f32) {
    let text = read("/proc/meminfo");
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.split_whitespace().next()?.parse::<f32>().ok())
            .unwrap_or_default()
            / 1024.0
            / 1024.0
    };
    let total = value("MemTotal:");
    (total - value("MemAvailable:"), total)
}

/// How busy the computer is, for the widget.
#[derive(Clone, Debug, Default)]
pub struct Load {
    /// Busy and total ticks since the start.
    ticks: (u64, u64),
    /// Shares from 0 to 1.
    pub processor: f32,
    pub graphics: Option<f32>,
}

impl Load {
    pub fn next(&self) -> Self {
        let ticks = ticks(&read("/proc/stat"));
        let (busy, total) = (ticks.0.saturating_sub(self.ticks.0), ticks.1.saturating_sub(self.ticks.1));
        let graphics = folder("/sys/class/drm")
            .into_iter()
            .filter_map(|card| read(card.join("device/gpu_busy_percent")).trim().parse::<f32>().ok())
            .reduce(f32::max);
        Self {
            ticks,
            processor: busy as f32 / total.max(1) as f32,
            graphics: graphics.map(|percent| percent / 100.0),
        }
    }
}

fn ticks(stat: &str) -> (u64, u64) {
    let first = stat.lines().next().unwrap_or_default();
    let numbers: Vec<u64> = first.split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect();
    let total = numbers.iter().sum();
    let idle: u64 = numbers.iter().skip(3).take(2).sum();
    (total - idle, total)
}

// Only the socket stays active between games. Do not poll this from the render loop.
pub fn eac_active() -> bool {
    Command::new("systemctl").args(["is-active", "--quiet", "easyanticheat_eos.socket"])
        .status().is_ok_and(|status| status.success())
}

/// What Easy Anti-Cheat wants to see before it lets Fortnite start.
pub fn anticheat() -> Vec<(&'static str, bool)> {
    let secure_boot = folder("/sys/firmware/efi/efivars")
        .find(|path| path.to_string_lossy().contains("/SecureBoot-"))
        .and_then(|path| fs::read(path).ok())
        .is_some_and(|value| value.last() == Some(&1));
    let virtual_machine = Command::new("systemd-detect-virt")
        .args(["--vm", "--quiet"])
        .status()
        .is_ok_and(|status| status.success());
    let boot = read("/proc/cmdline");
    vec![
        ("Secure Boot is on", secure_boot),
        ("There is a TPM 2.0 chip", read("/sys/class/tpm/tpm0/tpm_version_major").trim() == "2"),
        (
            "Memory protection (IOMMU) is on",
            folder("/sys/class/iommu").next().is_some()
                && !boot.contains("iommu=pt")
                && !boot.contains("iommu.passthrough=1"),
        ),
        ("The kernel is locked down", {
            let lock = read("/sys/kernel/security/lockdown");
            lock.contains("[integrity]") || lock.contains("[confidentiality]")
        }),
        (
            "The kernel cannot be swapped while running",
            read("/proc/sys/kernel/kexec_load_disabled").trim() == "1",
        ),
        ("Kernel guards (BPF LSM) are on", read("/sys/kernel/security/lsm").contains("bpf")),
        ("This is a real computer, not a virtual machine", !virtual_machine),
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub name: String,
    pub version: String,
    pub ween: bool,
}

pub fn updates() -> Vec<Update> {
    parse_updates(&read(UPDATES))
}

fn parse_updates(text: &str) -> Vec<Update> {
    let mut list: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some(Update {
                name: words.next()?.to_string(),
                version: words.next()?.to_string(),
                ween: words.next()? == "ween",
            })
        })
        .collect();
    list.sort_by_key(|update| (!update.ween, update.name.clone()));
    list.dedup_by(|a, b| a.name == b.name);
    list
}

/// The state of the system that an update left behind.
pub enum Saved {
    From(String),
    /// It was chosen in the start menu and is running now.
    Running,
}

pub fn saved() -> Option<Saved> {
    if read("/proc/cmdline").contains("ween.saved") {
        return Some(Saved::Running);
    }
    let date = read("/var/lib/ween/before");
    (!date.trim().is_empty()).then(|| Saved::From(date.trim().into()))
}

/// Runs one of the root tools that ship with the system; asks for the password.
pub async fn as_root(tool: &str) -> Result<(), String> {
    let output = tokio::process::Command::new("pkexec")
        .arg(format!("{TOOLS}/{tool}"))
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(text.lines().last().unwrap_or("pkexec").to_string())
}

pub fn epic_entry() -> Option<PathBuf> {
    install::installed()
        .into_iter()
        .find(|app| app.id == "epic-games-launcher")
        .map(|app| app.entry)
}

/// Fetches Epic's own launcher from Epic; it may not be shipped along.
pub fn install_epic() -> Result<(), String> {
    let cache = crate::home().join(".cache/ween");
    fs::create_dir_all(&cache).map_err(|err| err.to_string())?;
    let file = cache.join("Epic Games Launcher.AppImage");
    let status = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--retry", "2", "-o"])
        .arg(&file)
        .arg(EPIC)
        .status()
        .map_err(|err| err.to_string())?;
    if !status.success() {
        return Err(format!("curl: {status}"));
    }
    let mut found = install::recognise(&file)?;
    if found.kind != install::Kind::AppImage {
        return Err("epicgames.com: not an AppImage".into());
    }
    found.name = "Epic Games Launcher".into();
    let entry = install::install(&found)?.opens.ok_or("no entry")?;
    let text = read(&entry).replace("Categories=Utility;", "Categories=Game;")
        + "StartupWMClass=EpicGamesLauncher\nMimeType=x-scheme-handler/com.epicgames.launcher;\n";
    fs::write(&entry, text).map_err(|err| err.to_string())?;
    let _ = Command::new("xdg-mime")
        .args(["default", "ween-epic-games-launcher.desktop", "x-scheme-handler/com.epicgames.launcher"])
        .status();
    let _ = fs::remove_file(file);
    Ok(())
}

/// The name by which the rest of the system recognises an app, in questions about permissions for one.
fn unit_of(entry: &str) -> String {
    let name = Path::new(entry).file_stem().unwrap_or_default().to_string_lossy();
    let keep = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '.');
    let mut unit = String::from("app-ween-");
    for c in name.bytes() {
        if keep(c.into()) { unit.push(c.into()) } else { unit += &format!("\\x{c:02x}") }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{unit}-{}.scope", now.as_nanos())
}

/// Starts an app on its own, so that it outlives the shell that started it.
/// With the token, the window of an app that runs already may come to the front.
pub fn open_apart(path: &Path, token: Option<String>) {
    let path = path.to_string_lossy();
    let token = format!("XDG_ACTIVATION_TOKEN={}", token.unwrap_or_default());
    let unit = format!("--unit={}", unit_of(&path));
    let apart = ["--user", "--scope", "--slice=app.slice", "--quiet", "--collect", &unit];
    start("systemd-run", &[&apart[..], &["env", &token, "gio", "launch", &path]].concat());
}

/// Starts a desktop entry, or shows a folder.
pub fn open(path: &Path) {
    if path.is_dir() {
        start("xdg-open", &[&path.to_string_lossy()]);
    } else {
        start("gio", &["launch", &path.to_string_lossy()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ween_updates_come_first_and_once() {
        let list = parse_updates("bash 5.3 updates\nween 1.1 ween\nbash 5.3 updates\nbroken\n");
        assert_eq!(list.len(), 2);
        assert!(list[0].ween && list[1].name == "bash");
    }

    #[test]
    fn units_carry_the_name_of_the_app() {
        assert!(unit_of("/usr/share/applications/org.weenos.Studio.desktop").starts_with("app-ween-org.weenos.Studio-"));
        assert!(unit_of("/a/steam-é.desktop").starts_with("app-ween-steam\\x2d\\xc3\\xa9-"));
    }

    #[test]
    fn busy_ticks_leave_out_the_idle_ones() {
        assert_eq!(ticks("cpu  10 0 5 80 5 0 0 0 0 0\ncpu0 1 2 3"), (15, 100));
        assert_eq!(ticks(""), (0, 0));
    }
}
