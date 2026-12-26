//! What the desktop looks like: themes, layouts, glass and motion, written as COSMIC settings.

use std::{fs, io, path::PathBuf};

use cosmic::{
    cosmic_config::CosmicConfigEntry,
    cosmic_theme::{
        BlurStrength, CornerRadii, FontConfig, DARK_THEME_BUILDER_ID, DARK_THEME_ID, LIGHT_THEME_BUILDER_ID,
        LIGHT_THEME_ID, Theme, ThemeBuilder,
        palette::{Srgb, WithAlpha},
    },
};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const COMP: &str = "com.system76.CosmicComp";
pub const WALLPAPERS: &str = "/usr/share/backgrounds/ween";

fn setting(component: &str, key: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::home().join(".config"));
    base.join("cosmic").join(component).join("v1").join(key)
}

/// The user's own value, or the one the system ships.
fn get(component: &str, key: &str) -> Option<String> {
    fs::read_to_string(setting(component, key))
        .or_else(|_| fs::read_to_string(format!("/usr/share/cosmic/{component}/v1/{key}")))
        .ok()
}

/// COSMIC watches these files, so a value must appear in one piece.
fn put(component: &str, key: &str, value: &str) -> io::Result<()> {
    let path = setting(component, key);
    let folder = path.parent().unwrap();
    fs::create_dir_all(folder)?;
    let draft = folder.join(format!(".{key}.ween"));
    fs::write(&draft, value)?;
    fs::rename(draft, path)
}

// ---------------------------------------------------------------- themes

pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: u32,
    /// Second colour, for previews and gradients.
    pub second: u32,
    pub tint: u32,
    pub dark: bool,
    pub radii: [f32; 6],
    pub thumb: &'static [u8],
}

const ROUND: [f32; 6] = [0.0, 6.0, 12.0, 20.0, 28.0, 160.0];
const SOFT: [f32; 6] = [0.0, 4.0, 8.0, 16.0, 24.0, 160.0];
const SHARP: [f32; 6] = [0.0, 2.0, 3.0, 4.0, 6.0, 8.0];

macro_rules! looks {
    ($(($id:literal, $name:literal, $accent:literal, $second:literal, $tint:literal, $dark:literal, $radii:ident),)*) => {
        pub static LOOKS: &[Look] = &[$(Look {
            id: $id, name: $name, accent: $accent, second: $second, tint: $tint, dark: $dark,
            radii: $radii, thumb: include_bytes!(concat!("../thumbs/", $id, ".jpg")),
        },)*];
    };
}

looks![
    ("aurora", "Aurora", 0x5fe3d2, 0x8a6bff, 0x14203a, true, ROUND),
    ("fjord", "Fjord", 0x6fb7ff, 0x3f6fd8, 0x12233a, true, ROUND),
    ("iris", "Iris", 0xb79bff, 0xff7ad9, 0x211a3d, true, ROUND),
    ("mint", "Mint", 0x1fae86, 0x7be0b5, 0xdff3ea, false, ROUND),
    ("ember", "Ember", 0xff8a5c, 0xffc857, 0x2c1715, true, ROUND),
    ("rose", "Rose", 0xd94f86, 0xffa6c1, 0xf9e3ea, false, ROUND),
    ("sakura", "Sakura", 0xff9ec4, 0xb9a4ff, 0x2b1a2e, true, ROUND),
    ("dune", "Dune", 0xb26a1e, 0xe9b872, 0xf4e8d6, false, SOFT),
    ("ice", "Ice", 0x2f86d6, 0x9fd8ff, 0xe4eff9, false, ROUND),
    ("lagoon", "Lagoon", 0x35d6e8, 0x1f7a8c, 0x0c2630, true, ROUND),
    ("neon", "Neon", 0xff3fd0, 0x22e6ff, 0x140a26, true, SOFT),
    ("dusk", "Dusk", 0xffa27a, 0x7a5cff, 0x271a38, true, ROUND),
    ("slate", "Slate", 0xa9b4c4, 0x5d6878, 0x1a1e25, true, SHARP),
    ("obsidian", "Obsidian", 0xe3b85c, 0x7a5a1c, 0x050506, true, SOFT),
];

pub fn rgb(hex: u32) -> Srgb {
    Srgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).into_format()
}

fn builder(look: &Look, dark: bool, strength: BlurStrength, clear: f32) -> ThemeBuilder {
    let mut b = if dark { ThemeBuilder::dark() } else { ThemeBuilder::light() };
    let accent = rgb(look.accent);
    b.accent = Some(if dark == look.dark {
        accent
    } else if dark {
        blend(accent, Srgb::new(1.0, 1.0, 1.0), 0.25)
    } else {
        blend(accent, Srgb::new(0.0, 0.0, 0.0), 0.35)
    });
    let tint = rgb(look.tint);
    let ground = if dark == look.dark {
        tint
    } else if dark {
        blend(rgb(look.accent), Srgb::new(0.05, 0.05, 0.07), 0.88)
    } else {
        blend(rgb(look.accent), Srgb::new(0.97, 0.97, 0.98), 0.88)
    };
    b.bg_color = Some(ground.with_alpha(1.0));
    b.neutral_tint = Some(blend(ground, rgb(look.accent), 0.3));
    let [r0, xs, s, m, l, xl] = look.radii;
    b.corner_radii = CornerRadii {
        radius_0: [r0; 4],
        radius_xs: [xs; 4],
        radius_s: [s; 4],
        radius_m: [m; 4],
        radius_l: [l; 4],
        radius_xl: [xl; 4],
    };
    b.active_hint = 0;
    b.gaps = (0, 10);
    b.frosted = strength;
    b.frosted_windows = true;
    b.frosted_system_interface = true;
    b.frosted_panel = true;
    b.frosted_applets = true;
    b.frosted_maximized_apps = true;
    set_clear(&mut b, clear);
    b
}

fn blend(a: Srgb, b: Srgb, t: f32) -> Srgb {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Srgb::new(mix(a.red, b.red), mix(a.green, b.green), mix(a.blue, b.blue))
}

/// COSMIC ties transparency to blur strength; one value for every strength sets it free.
fn set_clear(b: &mut ThemeBuilder, clear: f32) {
    let solid = (1.0 - clear).clamp(0.15, 1.0);
    let map = &mut b.alpha_map;
    for alpha in [
        &mut map.extremely_low,
        &mut map.extremely_low_2,
        &mut map.very_low,
        &mut map.very_low_2,
        &mut map.low,
        &mut map.low_2,
        &mut map.medium,
        &mut map.medium_2,
        &mut map.high,
        &mut map.high_2,
        &mut map.very_high,
        &mut map.very_high_2,
        &mut map.extremely_high,
        &mut map.extremely_high_2,
    ] {
        *alpha = solid;
    }
}

fn saved_builder(dark: bool) -> Result<ThemeBuilder> {
    let id = if dark { DARK_THEME_BUILDER_ID } else { LIGHT_THEME_BUILDER_ID };
    let config = cosmic::cosmic_config::Config::new(id, ThemeBuilder::VERSION)?;
    Ok(ThemeBuilder::get_entry(&config).unwrap_or_else(|(_, b)| b))
}

fn write_theme(b: ThemeBuilder, dark: bool) -> Result<()> {
    let (builder_id, theme_id) = if dark {
        (DARK_THEME_BUILDER_ID, DARK_THEME_ID)
    } else {
        (LIGHT_THEME_BUILDER_ID, LIGHT_THEME_ID)
    };
    let config = |id, version| cosmic::cosmic_config::Config::new(id, version);
    b.write_entry(&config(builder_id, ThemeBuilder::VERSION)?)
        .map_err(|err| err.to_string())?;
    b.build()
        .write_entry(&config(theme_id, Theme::VERSION)?)
        .map_err(|err| err.to_string())?;
    Ok(())
}

pub fn apply_look(look: &Look) -> Result<()> {
    let glass = Glass::load();
    for dark in [true, false] {
        let mut b = builder(look, dark, glass.strength(), glass.clear);
        // icons and letters are a choice of their own
        let old = saved_builder(dark)?;
        (b.icon_theme, b.font, b.mono_font) = (old.icon_theme, old.font, old.mono_font);
        write_theme(b, dark)?;
    }
    set_dark(look.dark)?;
    set_wallpaper(&format!("{WALLPAPERS}/{}.jpg", look.id))?;
    remember("look", look.id)?;
    Ok(())
}

pub fn is_dark() -> bool {
    get("com.system76.CosmicTheme.Mode", "is_dark").is_none_or(|value| value.trim() == "true")
}

pub fn set_dark(dark: bool) -> io::Result<()> {
    put("com.system76.CosmicTheme.Mode", "is_dark", if dark { "true" } else { "false" })
}

pub fn set_wallpaper(path: &str) -> Result<()> {
    let entry = format!(
        "(output: \"all\", source: Path({}), filter_by_theme: false, rotation_frequency: 3600, \
         transition_duration: 900, filter_method: Lanczos, scaling_mode: Zoom, \
         sampling_method: Alphanumeric)",
        ron::to_string(path)?
    );
    // COSMIC keeps one wallpaper for dark and one for light, the plain name is what older parts read
    for id in ["", ".Dark", ".Light"] {
        let id = format!("com.system76.CosmicBackground{id}");
        put(&id, "all", &entry)?;
        put(&id, "same-on-all", "true")?;
    }
    Ok(())
}

/// What was picked last, so that the Center can show it.
pub fn remember(key: &str, value: &str) -> io::Result<()> {
    put("org.weenos.Center", key, value)
}

pub fn remembered(key: &str) -> Option<String> {
    get("org.weenos.Center", key)
}

// ---------------------------------------------------------------- glass

/// The same fields as the compositor's `WeenConfig`, which keeps them within its limits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glass {
    pub refraction: f32,
    pub rim: f32,
    pub dispersion: f32,
    pub highlight: f32,
    pub saturation: f32,
    pub grain: f32,
    pub open: Effect,
    pub close: Effect,
    pub minimize: Minimize,
    pub popups: bool,
    pub speed: f32,
    #[serde(skip)]
    pub blur: u8,
    #[serde(skip)]
    pub clear: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    Fade,
    Pop,
    Drop,
    Glide,
    Tilt,
    Embers,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Minimize {
    Genie,
    Zoom,
}

pub const EFFECTS: [(Effect, &str); 7] = [
    (Effect::Pop, "Pop"),
    (Effect::Drop, "Drop"),
    (Effect::Glide, "Glide"),
    (Effect::Tilt, "Tilt"),
    (Effect::Embers, "Embers"),
    (Effect::Fade, "Fade"),
    (Effect::None, "None"),
];

impl Default for Glass {
    fn default() -> Self {
        GLASSES[0].1
    }
}

const fn glass(
    refraction: f32,
    rim: f32,
    dispersion: f32,
    highlight: f32,
    saturation: f32,
    grain: f32,
    blur: u8,
    clear: f32,
) -> Glass {
    Glass {
        refraction,
        rim,
        dispersion,
        highlight,
        saturation,
        grain,
        open: Effect::Pop,
        close: Effect::Pop,
        minimize: Minimize::Genie,
        popups: true,
        speed: 1.0,
        blur,
        clear,
    }
}

pub static GLASSES: [(&str, Glass); 5] = [
    ("Liquid", glass(34.0, 22.0, 0.35, 0.85, 1.45, 0.012, 3, 0.48)),
    ("Crystal", glass(58.0, 34.0, 0.8, 1.0, 1.7, 0.0, 1, 0.66)),
    ("Frosted", glass(14.0, 14.0, 0.1, 0.6, 1.25, 0.03, 10, 0.4)),
    ("Smoke", glass(22.0, 18.0, 0.0, 0.45, 0.6, 0.02, 7, 0.3)),
    ("Calm", glass(0.0, 1.0, 0.0, 0.25, 1.0, 0.0, 6, 0.08)),
];

impl Glass {
    pub fn load() -> Self {
        let mut glass: Glass = get(COMP, "ween")
            .and_then(|text| ron::from_str(&text).ok())
            .unwrap_or_default();
        let number = |key| remembered(key).and_then(|value| value.trim().parse::<f32>().ok());
        glass.blur = number("blur").map_or(GLASSES[0].1.blur, |blur| blur as u8);
        glass.clear = number("clear").unwrap_or(GLASSES[0].1.clear);
        glass
    }

    fn strength(&self) -> BlurStrength {
        BlurStrength::try_from(self.blur).unwrap_or_default()
    }

    /// Light that the compositor draws; cheap enough to follow a slider.
    pub fn save(&self) -> Result<()> {
        put(COMP, "ween", &ron::to_string(self)?)?;
        Ok(())
    }

    /// Blur and clearness belong to the theme, every app reloads on a change.
    pub fn save_theme(&self) -> Result<()> {
        remember("blur", &self.blur.to_string())?;
        remember("clear", &self.clear.to_string())?;
        for dark in [true, false] {
            let mut b = saved_builder(dark)?;
            b.frosted = self.strength();
            set_clear(&mut b, self.clear);
            write_theme(b, dark)?;
        }
        Ok(())
    }

    /// A glass preset keeps the chosen motion.
    pub fn with_glass_of(self, other: Glass) -> Self {
        Glass {
            open: self.open,
            close: self.close,
            minimize: self.minimize,
            popups: self.popups,
            speed: self.speed,
            ..other
        }
    }
}

// ---------------------------------------------------------------- cursor

pub const CURSORS: [(&str, &str); 4] = [
    ("Ween-Glass", "Glass"),
    ("Ween-Night", "Night"),
    ("Ween-Aurora", "Aurora"),
    ("Adwaita", "Classic"),
];

pub fn cursor() -> (String, u32) {
    let name = get(COMP, "cursor_theme").and_then(|text| ron::from_str::<Option<String>>(&text).ok());
    let size = get(COMP, "cursor_size").and_then(|text| ron::from_str::<Option<u32>>(&text).ok());
    (
        name.flatten().unwrap_or_else(|| CURSORS[0].0.into()),
        size.flatten().unwrap_or(28),
    )
}

pub fn set_cursor(name: &str, size: u32) -> Result<()> {
    put(COMP, "cursor_theme", &ron::to_string(&Some(name))?)?;
    put(COMP, "cursor_size", &format!("Some({size})"))?;
    // apps that draw their own pointer follow the GNOME setting
    for (key, value) in [("cursor-theme", name), ("cursor-size", &size.to_string())] {
        let _ = std::process::Command::new("gsettings")
            .args(["set", "org.gnome.desktop.interface", key, value])
            .status();
    }
    Ok(())
}

/// What the dock starts with, and the icons and letters of Ween.
pub fn set_apps() -> Result<()> {
    let dock = [
        "prizma",
        "com.system76.CosmicFiles",
        "com.system76.CosmicStore",
        "steam",
        "com.system76.CosmicTerm",
        "org.weenos.Center",
        "com.system76.CosmicSettings",
    ];
    put("com.system76.CosmicAppList", "favorites", &ron::to_string(&dock.to_vec())?)?;
    for dark in [true, false] {
        let mut b = saved_builder(dark)?;
        b.icon_theme = "Ween".into();
        b.font = FontConfig::new("Inter");
        b.mono_font = FontConfig::new("JetBrains Mono");
        write_theme(b, dark)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- layouts

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
}

#[derive(Clone, Copy)]
pub struct Bar {
    pub edge: Edge,
    /// Floats away from the edge.
    pub floating: bool,
    /// Reaches from one side of the screen to the other.
    pub wide: bool,
    pub size: &'static str,
    pub hides: bool,
    pub start: &'static [&'static str],
    pub center: &'static [&'static str],
    pub end: &'static [&'static str],
}

pub struct Layout {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub panel: Bar,
    pub dock: Option<Bar>,
}

const STATUS: &[&str] = &[
    "AppletInputSources", "AppletStatusArea", "AppletAudio", "AppletBluetooth", "AppletNetwork",
    "AppletBattery", "AppletNotifications", "AppletPower",
];
const STATUS_AND_TIME: &[&str] = &[
    "AppletInputSources", "AppletStatusArea", "AppletAudio", "AppletBluetooth", "AppletNetwork",
    "AppletBattery", "AppletTime", "AppletNotifications", "AppletPower",
];
const APPS: &[&str] = &["PanelAppButton", "AppList", "AppletMinimize"];

const DOCK: Bar = Bar {
    edge: Edge::Bottom,
    floating: true,
    wide: false,
    size: "L",
    hides: false,
    start: &[],
    center: APPS,
    end: &[],
};

pub static LAYOUTS: &[Layout] = &[
    Layout {
        id: "ween",
        name: "Ween",
        about: "A floating glass bar on top, a glass dock below",
        panel: Bar {
            edge: Edge::Top,
            floating: true,
            wide: true,
            size: "XS",
            hides: false,
            start: &["PanelWorkspacesButton", "PanelLauncherButton"],
            center: &["AppletTime"],
            end: STATUS,
        },
        dock: Some(DOCK),
    },
    Layout {
        id: "mac",
        name: "Orchard",
        about: "A menu bar along the top edge and a dock, like on a Mac",
        panel: Bar {
            edge: Edge::Top,
            floating: false,
            wide: true,
            size: "XS",
            hides: false,
            start: &["PanelAppButton", "PanelWorkspacesButton"],
            center: &[],
            end: STATUS_AND_TIME,
        },
        dock: Some(Bar { center: &["PanelLauncherButton", "AppList", "AppletMinimize"], ..DOCK }),
    },
    Layout {
        id: "windows",
        name: "Taskbar",
        about: "Everything in one bar at the bottom, like on Windows",
        panel: Bar {
            edge: Edge::Bottom,
            floating: false,
            wide: true,
            size: "M",
            hides: false,
            start: &["PanelWorkspacesButton"],
            center: APPS,
            end: STATUS_AND_TIME,
        },
        dock: None,
    },
    Layout {
        id: "classic",
        name: "Classic",
        about: "The start button and the apps on the left, like on older Windows",
        panel: Bar {
            edge: Edge::Bottom,
            floating: false,
            wide: true,
            size: "S",
            hides: false,
            start: &["PanelAppButton", "PanelLauncherButton", "AppList", "AppletMinimize"],
            center: &[],
            end: STATUS_AND_TIME,
        },
        dock: None,
    },
    Layout {
        id: "island",
        name: "Island",
        about: "A small glass island on top, and a dock that hides from windows",
        panel: Bar {
            edge: Edge::Top,
            floating: true,
            wide: false,
            size: "S",
            hides: false,
            start: &[],
            center: &[
                "PanelWorkspacesButton", "AppletTime", "AppletStatusArea", "AppletAudio",
                "AppletNetwork", "AppletBattery", "AppletNotifications", "AppletPower",
            ],
            end: &[],
        },
        dock: Some(Bar { hides: true, ..DOCK }),
    },
    Layout {
        id: "side",
        name: "Side",
        about: "The dock stands on the left, more room for wide screens",
        panel: Bar {
            edge: Edge::Top,
            floating: true,
            wide: true,
            size: "XS",
            hides: false,
            start: &["PanelWorkspacesButton"],
            center: &["AppletTime"],
            end: STATUS,
        },
        dock: Some(Bar { edge: Edge::Left, size: "M", ..DOCK }),
    },
    Layout {
        id: "focus",
        name: "Focus",
        about: "Bars slide away, only the window you work in remains",
        panel: Bar {
            edge: Edge::Top,
            floating: true,
            wide: true,
            size: "XS",
            hides: true,
            start: &["PanelWorkspacesButton"],
            center: &["AppletTime"],
            end: STATUS,
        },
        dock: Some(Bar { hides: true, ..DOCK }),
    },
    Layout {
        id: "console",
        name: "Console",
        about: "One big dock for the sofa and a gamepad",
        panel: Bar {
            edge: Edge::Bottom,
            floating: true,
            wide: false,
            size: "XL",
            hides: true,
            start: &[],
            center: &["PanelAppButton", "AppList", "AppletTime", "AppletAudio", "AppletNetwork", "AppletPower"],
            end: &[],
        },
        dock: None,
    },
];

fn applets(names: &[&str]) -> String {
    let list: Vec<_> = names.iter().map(|name| format!("\"com.system76.Cosmic{name}\"")).collect();
    format!("[{}]", list.join(", "))
}

fn write_bar(name: &str, bar: &Bar) -> io::Result<()> {
    let component = format!("com.system76.CosmicPanel.{name}");
    let edge = match bar.edge {
        Edge::Top => "Top",
        Edge::Bottom => "Bottom",
        Edge::Left => "Left",
    };
    let wings = if bar.wide {
        format!("Some(({}, {}))", applets(bar.start), applets(bar.end))
    } else {
        "None".into()
    };
    for (key, value) in [
        ("name", format!("\"{name}\"")),
        ("anchor", edge.into()),
        ("anchor_gap", bar.floating.to_string()),
        ("expand_to_edges", bar.wide.to_string()),
        ("margin", if bar.floating { "6" } else { "0" }.into()),
        ("size", bar.size.into()),
        ("autohide", if bar.hides { "OnOverlap" } else { "Never" }.into()),
        ("exclusive_zone", (!bar.hides).to_string()),
        ("plugins_wings", wings),
        ("plugins_center", format!("Some({})", applets(bar.center))),
    ] {
        put(&component, key, &value)?;
    }
    Ok(())
}

pub fn apply_layout(layout: &Layout) -> Result<()> {
    write_bar("Panel", &layout.panel)?;
    if let Some(dock) = &layout.dock {
        write_bar("Dock", dock)?;
    }
    let entries = if layout.dock.is_some() { "[\"Panel\", \"Dock\"]" } else { "[\"Panel\"]" };
    put("com.system76.CosmicPanel", "entries", entries)?;
    remember("layout", layout.id)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_written_and_read_back() {
        let folder = std::env::temp_dir().join(format!("ween-look-{}", std::process::id()));
        // SAFETY: the only test that touches the environment
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &folder) };
        for look in LOOKS {
            apply_look(look).unwrap();
        }
        for layout in LAYOUTS {
            apply_layout(layout).unwrap();
        }
        let glass = Glass { speed: 1.5, open: Effect::Tilt, blur: 9, clear: 0.25, ..GLASSES[1].1 };
        glass.save().unwrap();
        glass.save_theme().unwrap();
        assert_eq!(Glass::load(), glass);
        assert_eq!(remembered("layout").as_deref(), Some("console"));
        assert!(is_dark());
        let theme = folder.join("cosmic").join(DARK_THEME_ID);
        assert!(theme.join(format!("v{}", Theme::VERSION)).join("accent").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
