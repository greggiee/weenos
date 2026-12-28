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
use crate::wallpaper::{Fit, Live};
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
    let default = |root: &str| fs::read_to_string(format!("{root}/cosmic/{component}/v1/{key}"));
    fs::read_to_string(setting(component, key))
        .or_else(|_| default("/usr/local/share"))
        .or_else(|_| default("/usr/share"))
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

fn builder(look: &Look, dark: bool, glass: &Glass) -> ThemeBuilder {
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
    glass.cover(&mut b);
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
        let mut b = builder(look, dark, &glass);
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

/// A picture, or a folder whose pictures take turns.
pub fn set_wallpaper(path: &str) -> Result<()> {
    let live = Live::load();
    let fit = match live.fit {
        Fit::Zoom => "Zoom",
        Fit::Fit => "Fit((0.0, 0.0, 0.0))",
        Fit::Stretch => "Stretch",
    };
    let entry = format!(
        "(output: \"all\", source: Path({}), filter_by_theme: false, rotation_frequency: {}, \
         transition_duration: 900, filter_method: Lanczos, scaling_mode: {fit}, \
         sampling_method: Alphanumeric)",
        ron::to_string(path)?,
        live.every,
    );
    // COSMIC keeps one wallpaper for dark and one for light, the plain name is what older parts read
    for id in ["", ".Dark", ".Light"] {
        let id = format!("com.system76.CosmicBackground{id}");
        put(&id, "all", &entry)?;
        put(&id, "same-on-all", "true")?;
    }
    Ok(())
}

/// The picture or folder COSMIC shows, or the still picture of the film above it.
pub fn wallpaper() -> Option<String> {
    let entry = get("com.system76.CosmicBackground", "all")?;
    let path = entry.split_once("Path(")?.1.split_once("\"),").or(entry.split_once("Path(")?.1.split_once("\")"))?.0;
    ron::from_str(&format!("{path}\"")).ok()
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
    pub wobble: f32,
    pub games: bool,
    pub speed: f32,
    /// Rings that a touch sends through the glass
    pub waves: f32,
    /// Light that follows the pointer along the edges
    pub light: f32,
    /// How liquid menus and the drop stretch and melt
    pub flow: f32,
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
    Liquid,
    Ripple,
    Swirl,
    Flip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Minimize {
    Genie,
    Zoom,
    Drain,
}

pub const EFFECTS: [(Effect, &str); 11] = [
    (Effect::Liquid, "Liquid"),
    (Effect::Ripple, "Ripple"),
    (Effect::Swirl, "Swirl"),
    (Effect::Flip, "Flip"),
    (Effect::Pop, "Pop"),
    (Effect::Drop, "Drop"),
    (Effect::Glide, "Glide"),
    (Effect::Tilt, "Tilt"),
    (Effect::Embers, "Embers"),
    (Effect::Fade, "Fade"),
    (Effect::None, "None"),
];

/// Whole ways to move: opening, closing, minimising, wobble, flow and speed.
pub const MOODS: [(&str, Effect, Effect, Minimize, f32, f32, f32); 5] = [
    ("Liquid", Effect::Liquid, Effect::Liquid, Minimize::Drain, 0.6, 1.0, 1.0),
    ("Playful", Effect::Swirl, Effect::Ripple, Minimize::Genie, 0.8, 1.0, 1.0),
    ("Lively", Effect::Pop, Effect::Drop, Minimize::Genie, 0.35, 0.7, 1.0),
    ("Calm", Effect::Fade, Effect::Fade, Minimize::Zoom, 0.0, 0.3, 1.0),
    ("Fast", Effect::Pop, Effect::Fade, Minimize::Zoom, 0.0, 0.4, 2.0),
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
    waves: f32,
    light: f32,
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
        wobble: 0.0,
        games: true,
        speed: 1.0,
        waves,
        light,
        flow: 0.7,
        blur,
        clear,
    }
}

pub static GLASSES: [(&str, Glass); 7] = [
    ("Liquid", glass(34.0, 22.0, 0.35, 0.85, 1.45, 0.012, 3, 0.48, 0.6, 0.6)),
    ("Crystal", glass(58.0, 34.0, 0.8, 1.0, 1.7, 0.0, 1, 0.66, 0.9, 1.0)),
    ("Frosted", glass(14.0, 14.0, 0.1, 0.6, 1.25, 0.03, 10, 0.4, 0.4, 0.4)),
    ("Smoke", glass(22.0, 18.0, 0.0, 0.45, 0.6, 0.02, 7, 0.3, 0.3, 0.2)),
    ("Calm", glass(0.0, 1.0, 0.0, 0.25, 1.0, 0.0, 6, 0.08, 0.0, 0.0)),
    ("Clear", glass(0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0, 0.3, 0.0, 0.0)),
    ("Solid", glass(0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0, 0.0, 0.0, 0.0)),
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

    /// Save a single restore point, including the two theme values not stored in the compositor.
    pub fn reduced(on: bool) -> Result<()> {
        let backup = "before-reduced";
        let current = Self::load();
        let next = if on {
            if remembered(backup).is_none_or(|v| v.is_empty()) {
                remember(backup, &ron::to_string(&(current, current.blur, current.clear))?)?;
            }
            Self {
                open: Effect::None,
                close: Effect::None,
                minimize: Minimize::Zoom,
                wobble: 0.,
                flow: 0.,
                popups: false,
                games: current.games,
                ..GLASSES[6].1
            }
        } else {
            let Some(saved) = remembered(backup).filter(|s| !s.is_empty()) else { return Ok(()) };
            let (glass, blur, clear): (Glass, u8, f32) = ron::from_str(&saved)?;
            Self { blur, clear, ..glass }
        };
        next.save()?;
        next.save_theme()?;
        if !on {
            remember(backup, "")?;
        }
        Ok(())
    }

    /// Without blur and clearness every surface is plain and nothing is computed for it.
    fn cover(&self, b: &mut ThemeBuilder) {
        let glass = self.blur > 0 || self.clear > 0.0;
        b.frosted = BlurStrength::try_from(self.blur).unwrap_or_default();
        b.frosted_windows = glass;
        b.frosted_system_interface = glass;
        b.frosted_panel = glass;
        b.frosted_applets = glass;
        b.frosted_maximized_apps = glass;
        set_clear(b, self.clear);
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
            self.cover(&mut b);
            write_theme(b, dark)?;
        }
        Ok(())
    }

    pub fn in_mood(self, mood: usize) -> Self {
        let (_, open, close, minimize, wobble, flow, speed) = MOODS[mood];
        Glass { open, close, minimize, wobble, flow, speed, popups: true, ..self }
    }

    /// A glass preset keeps the chosen motion.
    pub fn with_glass_of(self, other: Glass) -> Self {
        Glass {
            open: self.open,
            close: self.close,
            minimize: self.minimize,
            popups: self.popups,
            wobble: self.wobble,
            games: self.games,
            speed: self.speed,
            flow: self.flow,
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
    share_cursor()?;
    Ok(())
}

/// A quick move is no reason for the pointer to grow.
pub fn keep_cursor_still() -> io::Result<()> {
    put(COMP, "cursor_shake_to_find", "false")
}

/// Apps that draw their own pointer must find the chosen one too, or it turns black above them.
pub fn share_cursor() -> io::Result<()> {
    let (name, size) = cursor();
    let index = format!("[Icon Theme]\nName=Default\nInherits={name}\n");
    // the first place is for X11, the second one is what Flatpak shows to its apps
    for icons in [".icons", ".local/share/icons"] {
        let folder = crate::home().join(icons).join("default");
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("index.theme"), &index)?;
    }
    for (key, value) in [("cursor-theme", name), ("cursor-size", size.to_string())] {
        let _ = std::process::Command::new("gsettings")
            .args(["set", "org.gnome.desktop.interface", key, &value])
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
        "org.weenos.Studio",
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
    pub opens: Opens,
    /// Files and shortcuts lie on the desktop.
    pub icons: bool,
    pub drop: bool,
}

/// What the Super key and the Ween button open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opens {
    #[default]
    Search,
    Start,
    Orbit,
    Overview,
    Library,
}

pub const OPENS: [(Opens, &str); 5] = [
    (Opens::Start, "Start menu"),
    (Opens::Orbit, "Orbit"),
    (Opens::Overview, "Overview of windows"),
    (Opens::Library, "App library"),
    (Opens::Search, "Search"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Clock,
    Dial,
    Calendar,
    Music,
    Sound,
    System,
    Weather,
    Agenda,
    Notes,
}

pub const KINDS: [(Kind, &str); 9] = [
    (Kind::Clock, "Clock"),
    (Kind::Dial, "Clock with hands"),
    (Kind::Calendar, "Calendar"),
    (Kind::Music, "Music"),
    (Kind::Sound, "Dancing bars"),
    (Kind::System, "Processor and memory"),
    (Kind::Weather, "Weather"),
    (Kind::Agenda, "Next events"),
    (Kind::Notes, "Notes"),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub kind: Kind,
    /// Logical pixels from the top left corner of the screen.
    pub x: i32,
    pub y: i32,
    pub large: bool,
}

/// What `ween shell` shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shell {
    pub opens: Opens,
    /// The living drop at the bottom of the screen.
    pub drop: bool,
    pub widgets: Vec<Widget>,
    /// For the weather, typed in by the user.
    pub city: String,
    /// The pointer in the top left corner opens the menu.
    pub corner: bool,
    /// Minutes before an event of the calendar; 0 is never.
    pub remind: u32,
}

impl Default for Shell {
    fn default() -> Self {
        Self { opens: Opens::default(), drop: false, widgets: Vec::new(), city: String::new(), corner: false, remind: 10 }
    }
}

impl Shell {
    pub fn load() -> Self {
        remembered("shell").and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
    }

    /// Writes it down without telling anybody.
    pub fn keep(&self) -> Result<()> {
        remember("shell", &ron::to_string(self)?)?;
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        self.keep()?;
        // the Super key alone and the search key are one action for COSMIC
        put(
            "com.system76.CosmicSettings.Shortcuts",
            "system_actions",
            match self.opens {
                Opens::Search => "{}",
                _ => "{Launcher: \"ween menu\"}",
            },
        )?;
        crate::shell::tell("reload");
        Ok(())
    }

    /// Whether anything has to run for it.
    pub fn needed(&self) -> bool {
        let reminds = self.remind > 0 && !crate::agenda::addresses().is_empty();
        self.drop || self.corner || reminds || !self.widgets.is_empty() || matches!(self.opens, Opens::Start | Opens::Orbit | Opens::Overview)
    }
}

const APP_LIST: &str = "com.system76.CosmicAppList";

/// The apps in the dock, they are the pinned ones of the start menu as well.
pub fn pinned() -> Vec<String> {
    get(APP_LIST, "favorites").and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
}

/// Pins an app, or lets it go when it is pinned already.
pub fn pin(id: &str) -> Vec<String> {
    let mut list = pinned();
    match list.iter().position(|old| old == id) {
        Some(at) => drop(list.remove(at)),
        None => list.push(id.into()),
    }
    if let Ok(text) = ron::to_string(&list) {
        let _ = put(APP_LIST, "favorites", &text);
    }
    list
}

pub fn bar_on_top() -> bool {
    get("com.system76.CosmicPanel.Panel", "anchor").is_some_and(|edge| edge.trim() == "Top")
}

/// The start menu opens where its button is.
pub fn menu_on_the_left() -> bool {
    get("com.system76.CosmicPanel.Panel", "plugins_wings")
        .and_then(|wings| Some(wings.split(')').next()?.split(']').next()?.contains(START)))
        .unwrap_or(false)
}

/// The same fields as in COSMIC's file manager, which draws the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Icons {
    pub grid_spacing: u16,
    pub icon_size: u16,
    pub show_content: bool,
    pub show_mounted_drives: bool,
    pub show_trash: bool,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            grid_spacing: 100,
            icon_size: 100,
            show_content: true,
            show_mounted_drives: false,
            show_trash: false,
        }
    }
}

impl Icons {
    pub fn load() -> Self {
        get("com.system76.CosmicFiles", "desktop")
            .and_then(|text| ron::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        put("com.system76.CosmicFiles", "desktop", &ron::to_string(self)?)?;
        Ok(())
    }
}

fn desktop_folder() -> Option<PathBuf> {
    let output = std::process::Command::new("xdg-user-dir").arg("DESKTOP").output().ok()?;
    let folder = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    (folder.is_absolute() && folder != crate::home() && fs::create_dir_all(&folder).is_ok()).then_some(folder)
}

/// Puts a shortcut of an app on the desktop.
pub fn to_desktop(entry: &std::path::Path) {
    if let (Some(folder), Some(name)) = (desktop_folder(), entry.file_name()) {
        let _ = std::os::unix::fs::symlink(entry, folder.join(name));
    }
}

/// Puts the first few apps on an empty desktop, the way people know it from Windows.
pub fn fill_desktop() {
    if Shell::load().opens != Opens::Start {
        return;
    }
    let Some(folder) = desktop_folder() else { return };
    if fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_some()) {
        return;
    }
    for id in ["prizma", "com.system76.CosmicStore", "steam", "org.weenos.Studio", "org.weenos.Center"] {
        let entry = PathBuf::from(format!("/usr/share/applications/{id}.desktop"));
        if entry.exists() {
            to_desktop(&entry);
        }
    }
}

const PLAYING: &str = "org.weenos.Playing";
const START: &str = "org.weenos.Start";
const STATUS: &[&str] = &[
    PLAYING, "AppletInputSources", "AppletStatusArea", "AppletAudio", "AppletBluetooth", "AppletNetwork",
    "AppletBattery", "AppletNotifications", "AppletPower",
];
const STATUS_AND_TIME: &[&str] = &[
    PLAYING, "AppletInputSources", "AppletStatusArea", "AppletAudio", "AppletBluetooth", "AppletNetwork",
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
        about: "No bars: a living drop holds the time, the music and your apps, the Super key opens the Orbit",
        panel: Bar {
            edge: Edge::Top,
            floating: true,
            wide: false,
            size: "XS",
            hides: true,
            start: &[],
            center: &[
                "PanelWorkspacesButton", "AppletMinimize", "AppletTime", "AppletInputSources", "AppletStatusArea",
                "AppletAudio", "AppletBluetooth", "AppletNetwork", "AppletBattery", "AppletNotifications", "AppletPower",
            ],
            end: &[],
        },
        dock: None,
        opens: Opens::Orbit,
        icons: false,
        drop: true,
    },
    Layout {
        id: "windows",
        name: "Windows",
        about: "Taskbar, start menu on the Super key, icons on the desktop",
        panel: Bar {
            edge: Edge::Bottom,
            floating: false,
            wide: true,
            size: "S",
            hides: false,
            start: &["PanelWorkspacesButton"],
            center: &[START, "AppList", "AppletMinimize"],
            end: STATUS_AND_TIME,
        },
        dock: None,
        opens: Opens::Start,
        icons: true,
        drop: false,
    },
    Layout {
        id: "gnome",
        name: "GNOME",
        about: "A bar on top, the Super key shows every window, a search and your apps",
        panel: Bar {
            edge: Edge::Top,
            floating: false,
            wide: true,
            size: "XS",
            hides: false,
            start: &[START, "PanelWorkspacesButton"],
            center: &["AppletTime"],
            end: STATUS,
        },
        dock: None,
        opens: Opens::Overview,
        icons: false,
        drop: false,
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
        opens: Opens::Search,
        icons: true,
        drop: false,
    },
    Layout {
        id: "glass",
        name: "Glass",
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
        opens: Opens::Search,
        icons: true,
        drop: false,
    },
    Layout {
        id: "classic",
        name: "Classic",
        about: "Like Windows, with the start button and the apps on the left",
        panel: Bar {
            edge: Edge::Bottom,
            floating: false,
            wide: true,
            size: "S",
            hides: false,
            start: &[START, "AppList", "AppletMinimize"],
            center: &[],
            end: STATUS_AND_TIME,
        },
        dock: None,
        opens: Opens::Start,
        icons: true,
        drop: false,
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
        opens: Opens::Library,
        icons: false,
        drop: false,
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
        opens: Opens::Search,
        icons: true,
        drop: false,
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
        opens: Opens::Search,
        icons: false,
        drop: false,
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
        opens: Opens::Library,
        icons: false,
        drop: false,
    },
];

fn applets(names: &[&str]) -> String {
    let full = |name: &&str| match name.contains('.') {
        true => format!("\"{name}\""),
        false => format!("\"com.system76.Cosmic{name}\""),
    };
    let apart = minimised_apart();
    let list: Vec<_> = names.iter().filter(|name| apart || **name != "AppletMinimize").map(full).collect();
    format!("[{}]", list.join(", "))
}

fn write_bar(name: &str, bar: &Bar, edge_dock: bool) -> io::Result<()> {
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
        ("autohide", if edge_dock { "Always" } else if bar.hides { "OnOverlap" } else { "Never" }.into()),
        ("exclusive_zone", (!(bar.hides || edge_dock)).to_string()),
        ("plugins_wings", wings),
        ("plugins_center", format!("Some({})", applets(bar.center))),
    ] {
        put(&component, key, &value)?;
    }
    if edge_dock {
        put(&component, "autohide_behavior", "(wait_time:400,transition_time:190,handle_size:3,unhide_delay:60)")?;
        put(&component, "opacity", "0.68")?;
        put(&component, "padding_override", "Some(5)")?;
        put(&component, "border_radius_override", "Some(24)")?;
        put(&component, "keep_style_on_maximize", "true")?;
    }
    Ok(())
}

const PANEL: &str = "com.system76.CosmicPanel";
const MINIMISED: &str = "com.system76.CosmicAppletMinimize";

/// Whether minimised windows wait in a place of their own beside the apps.
pub fn minimised_apart() -> bool {
    remembered("minimised-apart").as_deref() != Some("off")
}

fn mark_minimised(list: &mut Vec<String>, on: bool) {
    list.retain(|name| name != MINIMISED);
    if on && let Some(apps) = list.iter().position(|name| name == APP_LIST) {
        list.insert(apps + 1, MINIMISED.into());
    }
}

/// Changes the bars as they are now, whatever the user has put into them.
pub fn set_minimised_apart(on: bool) -> Result<()> {
    remember("minimised-apart", if on { "on" } else { "off" })?;
    for name in panel_entries()? {
        let bar = format!("{PANEL}.{name}");
        if let Some(text) = get(&bar, "plugins_center") {
            let mut center: Option<Vec<String>> = ron::from_str(&text)?;
            center.iter_mut().for_each(|list| mark_minimised(list, on));
            put(&bar, "plugins_center", &ron::to_string(&center)?)?;
        }
        if let Some(text) = get(&bar, "plugins_wings") {
            let mut wings: Option<(Vec<String>, Vec<String>)> = ron::from_str(&text)?;
            if let Some((start, end)) = &mut wings {
                mark_minimised(start, on);
                mark_minimised(end, on);
            }
            put(&bar, "plugins_wings", &ron::to_string(&wings)?)?;
        }
    }
    Ok(())
}
// A distinct component keeps GNOME timing and opacity out of the other layouts.
const EDGE_DOCK: &str = "WeenDock";

pub fn gnome_dock() -> bool {
    remembered("gnome-dock").as_deref() != Some("off")
}

fn panel_entries() -> Result<Vec<String>> {
    match get(PANEL, "entries") {
        Some(entries) => Ok(ron::from_str(&entries)?),
        None => Ok(vec!["Panel".into()]),
    }
}

fn dock_entries(mut entries: Vec<String>, enabled: bool) -> Result<()> {
    entries.retain(|name| name != EDGE_DOCK);
    if enabled {
        write_bar(EDGE_DOCK, &DOCK, true)?;
        entries.push(EDGE_DOCK.into());
    }
    put(PANEL, "entries", &ron::to_string(&entries)?)?;
    Ok(())
}

pub fn set_gnome_dock(enabled: bool) -> Result<()> {
    if remembered("layout").as_deref() == Some("gnome") {
        dock_entries(panel_entries()?, enabled)?;
    }
    remember("gnome-dock", if enabled { "on" } else { "off" })?;
    Ok(())
}

// Upgrade just the stock 1.2 GNOME layout. Respect hand-edited panel lists.
pub fn migrate_dock() -> Result<()> {
    if remembered("layout").as_deref() == Some("gnome") && remembered("gnome-dock").is_none() {
        let entries = panel_entries()?;
        if entries == ["Panel"] {
            set_gnome_dock(true)?;
        } else {
            remember("gnome-dock", if entries.iter().any(|e| e == EDGE_DOCK) { "on" } else { "off" })?;
        }
    }
    Ok(())
}

pub fn apply_layout(layout: &Layout) -> Result<()> {
    write_bar("Panel", &layout.panel, false)?;
    let mut entries = vec!["Panel".into()];
    if let Some(dock) = &layout.dock {
        write_bar("Dock", dock, false)?;
        entries.push("Dock".into());
    }
    dock_entries(entries, layout.id == "gnome" && gnome_dock())?;
    Icons {
        show_content: layout.icons,
        show_trash: layout.opens == Opens::Start,
        show_mounted_drives: layout.opens == Opens::Start,
        ..Icons::load()
    }
    .save()?;
    Shell { opens: layout.opens, drop: layout.drop, ..Shell::load() }.save()?;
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
        let gnome = LAYOUTS.iter().find(|layout| layout.id == "gnome").unwrap();
        remember("layout", "gnome").unwrap();
        put(PANEL, "entries", r#"["Panel"]"#).unwrap();
        migrate_dock().unwrap();
        migrate_dock().unwrap();
        assert_eq!(panel_entries().unwrap(), ["Panel", EDGE_DOCK]);
        assert_eq!(get("com.system76.CosmicPanel.WeenDock", "autohide").as_deref(), Some("Always"));
        put(PANEL, "entries", r#"["Panel","Custom","WeenDock"]"#).unwrap();
        set_gnome_dock(false).unwrap();
        assert_eq!(panel_entries().unwrap(), ["Panel", "Custom"]);
        apply_layout(gnome).unwrap();
        assert_eq!(panel_entries().unwrap(), ["Panel"]);
        set_gnome_dock(true).unwrap();
        for layout in LAYOUTS {
            apply_layout(layout).unwrap();
            assert_eq!(panel_entries().unwrap().iter().any(|name| name == EDGE_DOCK), layout.id == "gnome");
        }
        let orchard = LAYOUTS.iter().find(|layout| layout.id == "mac").unwrap();
        apply_layout(orchard).unwrap();
        let dock = || get("com.system76.CosmicPanel.Dock", "plugins_center").unwrap();
        let before = dock().replace(' ', "");
        set_minimised_apart(false).unwrap();
        assert!(!dock().contains(MINIMISED));
        apply_layout(orchard).unwrap();
        assert!(!dock().contains(MINIMISED));
        set_minimised_apart(true).unwrap();
        assert_eq!(dock().replace(' ', ""), before);
        apply_layout(LAYOUTS.last().unwrap()).unwrap();
        let glass = Glass { speed: 1.5, wobble: 0.6, open: Effect::Tilt, blur: 9, clear: 0.25, ..GLASSES[1].1 };
        glass.save().unwrap();
        glass.save_theme().unwrap();
        assert_eq!(Glass::load(), glass);
        Glass::reduced(true).unwrap();
        Glass::reduced(true).unwrap();
        let lean = Glass::load();
        assert_eq!((lean.open, lean.close, lean.wobble, lean.blur, lean.clear), (Effect::None, Effect::None, 0., 0, 0.));
        assert!(!lean.popups && lean.games == glass.games);
        Glass::reduced(false).unwrap();
        assert_eq!(Glass::load(), glass);
        assert_eq!(remembered("layout").as_deref(), Some("console"));
        assert!(is_dark() && !Shell::load().needed());
        let widget = Widget { kind: Kind::Music, x: -3, y: 40, large: true };
        let shell = Shell { opens: Opens::Orbit, city: "Győr \"x\"".into(), widgets: vec![widget], drop: true, ..Default::default() };
        shell.save().unwrap();
        assert_eq!(Shell::load(), shell);
        let theme = folder.join("cosmic").join(DARK_THEME_ID);
        assert!(theme.join(format!("v{}", Theme::VERSION)).join("accent").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
