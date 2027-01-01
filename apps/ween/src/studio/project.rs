//! What a recording is made of: scenes, sources, sounds and settings. All of it is one file.

use std::{collections::HashMap, fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub scenes: Vec<Scene>,
    pub current: usize,
    pub sources: Vec<Source>,
    pub sounds: Vec<Sound>,
    pub targets: Vec<Target>,
    pub settings: Settings,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    /// The last one is in front.
    pub items: Vec<Item>,
}

/// A source in a scene. Places and sizes are parts of the picture, so any resolution fits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub source: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub alpha: f32,
    pub shown: bool,
    pub locked: bool,
}

impl Default for Item {
    fn default() -> Self {
        Self { source: 0, x: 0.0, y: 0.0, w: 1.0, h: 1.0, alpha: 1.0, shown: true, locked: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    pub effects: Effects,
    /// Only media files make a sound of their own.
    pub volume: f64,
    pub muted: bool,
}

impl Default for Source {
    fn default() -> Self {
        Self { id: 0, name: String::new(), kind: Kind::Chat, effects: Effects::default(), volume: 1.0, muted: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    /// The token lets the desktop remember which screen or window it was.
    Screen { token: String },
    Camera { device: String },
    Image { path: PathBuf },
    Media { path: PathBuf, again: bool },
    Text { text: String, size: f32, color: [u8; 3], bold: bool },
    Color { color: [u8; 3] },
    Chat,
}

/// What the graphics card does to a source on its way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// Cut off: left, top, right, bottom
    pub crop: [f32; 4],
    /// 0 is a rectangle, 1 is a circle
    pub round: f32,
    pub border: f32,
    pub border_color: [u8; 3],
    pub mirror: bool,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// The colour of the wall behind somebody that shall disappear
    pub key: Option<[u8; 3]>,
    pub key_range: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            crop: [0.0; 4],
            round: 0.0,
            border: 0.0,
            border_color: [255; 3],
            mirror: false,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            key: None,
            key_range: 0.35,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub id: u32,
    pub name: String,
    pub from: From,
    pub volume: f64,
    pub muted: bool,
    /// Takes keyboards and fans out of a microphone
    pub clean: bool,
}

impl Default for Sound {
    fn default() -> Self {
        Self { id: 0, name: String::new(), from: From::Desktop, volume: 1.0, muted: false, clean: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum From {
    /// Everything that is heard on the computer
    Desktop,
    /// An empty name is the microphone chosen in the system
    Microphone(String),
    /// Only the programs whose windows are recorded
    Windows,
    /// One program alone, by the name it has in the mixer of the system
    Program(String),
}

/// What is heard besides the microphones
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    Computer,
    Windows,
    Programs,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    pub id: u32,
    pub service: Service,
    pub url: String,
    pub on: bool,
}

impl Default for Target {
    fn default() -> Self {
        Self { id: 0, service: Service::Custom, url: String::new(), on: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    Twitch,
    YouTube,
    Kick,
    Facebook,
    Custom,
}

impl Service {
    pub const ALL: [Service; 5] =
        [Service::Twitch, Service::YouTube, Service::Kick, Service::Facebook, Service::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Service::Twitch => "Twitch",
            Service::YouTube => "YouTube",
            Service::Kick => "Kick",
            Service::Facebook => "Facebook",
            Service::Custom => "Own server",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Service::Twitch => "rtmps://ingest.global-contribute.live-video.net:443/app",
            Service::YouTube => "rtmps://a.rtmps.youtube.com:443/live2",
            Service::Kick => "rtmps://fa723fc1b171.global-contribute.live-video.net:443/app",
            Service::Facebook => "rtmps://live-api-s.facebook.com:443/rtmp",
            Service::Custom => "rtmp://",
        }
    }

    /// Where the streamer finds the key.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Service::Twitch => Some("https://dashboard.twitch.tv/settings/stream"),
            Service::YouTube => Some("https://www.youtube.com/live_dashboard"),
            Service::Kick => Some("https://dashboard.kick.com/channel/stream"),
            Service::Facebook => Some("https://www.facebook.com/live/producer"),
            Service::Custom => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Small,
    Good,
    High,
    Best,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Cut,
    Glide,
    Slide,
    Dip,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub height: u32,
    pub fps: u32,
    /// Streams may be smaller than the picture; 0 is the same size.
    pub stream_height: u32,
    pub stream_kbps: u32,
    pub codec: Codec,
    pub quality: Quality,
    /// Files that open everywhere, instead of mkv
    pub mp4: bool,
    /// One track per sound in recordings, for cutting later
    pub tracks: bool,
    pub folder: PathBuf,
    pub replay_seconds: u32,
    pub countdown: u32,
    pub change: Change,
    pub change_ms: u32,
    /// Also records the middle of the picture upright, for phones
    pub upright: bool,
    pub record_with_stream: bool,
    /// The Twitch channel whose chat is shown
    pub channel: String,
    pub show_scenes: bool,
    pub show_sounds: bool,
    pub show_side: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            height: 1080,
            fps: 60,
            stream_height: 0,
            stream_kbps: 6000,
            codec: Codec::H264,
            quality: Quality::High,
            mp4: true,
            tracks: false,
            folder: PathBuf::new(),
            replay_seconds: 30,
            countdown: 0,
            change: Change::Glide,
            change_ms: 450,
            upright: false,
            record_with_stream: false,
            channel: String::new(),
            show_scenes: true,
            show_sounds: true,
            show_side: true,
        }
    }
}

impl Settings {
    /// Values come from a file anybody can edit.
    fn sane(mut self) -> Self {
        self.height = self.height.clamp(360, 4320) / 2 * 2;
        self.fps = self.fps.clamp(10, 240);
        self.stream_kbps = self.stream_kbps.clamp(300, 60_000);
        self.replay_seconds = self.replay_seconds.clamp(5, 600);
        self.change_ms = self.change_ms.clamp(50, 5000);
        self.countdown = self.countdown.min(30);
        self
    }

    pub fn size(&self) -> (u32, u32) {
        (wide(self.height), self.height)
    }

    pub fn folder(&self) -> PathBuf {
        if self.folder.is_absolute() { self.folder.clone() } else { videos() }
    }
}

/// The width of a 16:9 picture; encoders want even numbers.
pub fn wide(height: u32) -> u32 {
    (height * 16 / 9).next_multiple_of(2)
}

fn videos() -> PathBuf {
    let asked = std::process::Command::new("xdg-user-dir").arg("VIDEOS").output();
    asked
        .ok()
        .map(|output| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join("Videos"))
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

impl Default for Project {
    fn default() -> Self {
        Self {
            scenes: vec![Scene::default()],
            current: 0,
            sources: vec![],
            sounds: vec![
                Sound { id: 1, from: From::Desktop, ..Default::default() },
                Sound { id: 2, from: From::Microphone(String::new()), clean: true, ..Default::default() },
            ],
            targets: vec![],
            settings: Settings::default(),
        }
    }
}

impl Project {
    pub fn load() -> Self {
        let mut project: Project = read("project.ron").unwrap_or_default();
        project.settings = project.settings.sane();
        if project.scenes.is_empty() {
            project.scenes.push(Scene::default());
        }
        project.current = project.current.min(project.scenes.len() - 1);
        let known: Vec<u32> = project.sources.iter().map(|source| source.id).collect();
        for scene in &mut project.scenes {
            scene.items.retain(|item| known.contains(&item.source));
        }
        project
    }

    pub fn save(&self) -> std::io::Result<()> {
        write("project.ron", self)
    }

    pub fn scene(&self) -> &Scene {
        &self.scenes[self.current]
    }

    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scenes[self.current]
    }

    pub fn source(&self, id: u32) -> Option<&Source> {
        self.sources.iter().find(|source| source.id == id)
    }

    pub fn source_mut(&mut self, id: u32) -> Option<&mut Source> {
        self.sources.iter_mut().find(|source| source.id == id)
    }

    /// Sources, sounds and targets share their numbers.
    pub fn new_id(&self) -> u32 {
        let sources = self.sources.iter().map(|source| source.id);
        let sounds = self.sounds.iter().map(|sound| sound.id);
        let targets = self.targets.iter().map(|target| target.id);
        sources.chain(sounds).chain(targets).max().unwrap_or(0) + 1
    }

    pub fn hears(&self) -> Hears {
        let heard = |wanted: fn(&From) -> bool| self.sounds.iter().any(|sound| !sound.muted && wanted(&sound.from));
        if heard(|from| *from == From::Desktop) {
            Hears::Computer
        } else if heard(|from| *from == From::Windows) {
            Hears::Windows
        } else if heard(|from| matches!(from, From::Program(_))) {
            Hears::Programs
        } else {
            Hears::Nothing
        }
    }

    pub fn hear(&mut self, what: Hears) {
        for sound in &mut self.sounds {
            match sound.from {
                From::Microphone(_) => {}
                From::Program(_) => sound.muted = what != Hears::Programs,
                From::Desktop | From::Windows => sound.muted = true,
            }
        }
        let from = match what {
            Hears::Computer => From::Desktop,
            Hears::Windows => From::Windows,
            _ => return,
        };
        // the same sound goes on from elsewhere, so it keeps its volume and its track in a recording
        match self.sounds.iter_mut().find(|sound| matches!(sound.from, From::Desktop | From::Windows)) {
            Some(sound) => (sound.from, sound.muted) = (from, false),
            None => self.sounds.insert(0, Sound { id: self.new_id(), from, ..Default::default() }),
        }
    }

    /// A source that no scene shows any more is gone.
    pub fn tidy(&mut self) {
        let used: Vec<u32> = self.scenes.iter().flat_map(|scene| scene.items.iter().map(|item| item.source)).collect();
        self.sources.retain(|source| used.contains(&source.id));
    }
}

/// Gives something the shape of its picture: `shape` is its width through its height. What is new is
/// put into the box that waits for it; what has changed keeps its height, if there is room.
pub fn fit(item: &mut Item, shape: f32, new: bool) {
    // sizes are parts of a 16:9 picture
    let shape = shape * 9.0 / 16.0;
    let middle = (item.x + item.w / 2.0, item.y + item.h / 2.0);
    let room = if new { item.w } else { 1.0 };
    let high = item.h.min(room / shape);
    (item.w, item.h) = (high * shape, high);
    (item.x, item.y) = (keep(middle.0 - item.w / 2.0, item.w), keep(middle.1 - item.h / 2.0, item.h));
}

/// What is smaller than the picture stays inside of it, what is larger keeps covering it.
pub fn keep(start: f32, size: f32) -> f32 {
    let end = 1.0 - size;
    start.clamp(end.min(0.0), end.max(0.0))
}

/// Stream keys are passwords: they have their own file that only its owner can read.
pub type Keys = HashMap<u32, String>;

pub fn keys() -> Keys {
    read("keys.ron").unwrap_or_default()
}

pub fn save_keys(keys: &Keys) -> std::io::Result<()> {
    write("keys.ron", keys)
}

fn folder() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    config.unwrap_or_else(|| home().join(".config")).join("ween-studio")
}

fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    ron::from_str(&fs::read_to_string(folder().join(name)).ok()?).ok()
}

fn write<T: Serialize>(name: &str, value: &T) -> std::io::Result<()> {
    let text = ron::ser::to_string_pretty(value, Default::default()).map_err(std::io::Error::other)?;
    let folder = folder();
    fs::create_dir_all(&folder)?;
    let new = folder.join(format!("{name}.new"));
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, folder.join(name))
}

// ---------------------------------------------------------------- the way from one scene to the next

/// Where a source is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub source: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub alpha: f32,
}

pub fn placed(scene: &Scene) -> Vec<Placed> {
    let shown = scene.items.iter().filter(|item| item.shown);
    shown.map(|i| Placed { source: i.source, x: i.x, y: i.y, w: i.w, h: i.h, alpha: i.alpha }).collect()
}

/// What is seen at `t` (0 to 1) on the way between two scenes, from back to front.
pub fn moment(change: Change, from: &Scene, to: &Scene, t: f32) -> Vec<Placed> {
    let (old, new) = (placed(from), placed(to));
    if t >= 1.0 || change == Change::Cut {
        return new;
    }
    // quick at first, soft at the end
    let soft = 1.0 - (1.0 - t.max(0.0)).powi(3);
    if change == Change::Dip {
        let (scene, light) = if t < 0.5 { (old, 1.0 - 2.0 * t) } else { (new, 2.0 * t - 1.0) };
        return scene.into_iter().map(|p| Placed { alpha: p.alpha * light, ..p }).collect();
    }
    let slides = change == Change::Slide;
    let leaves = old.iter().filter(|p| !new.iter().any(|q| q.source == p.source)).map(|p| {
        if slides { Placed { x: p.x - soft, ..*p } } else { Placed { alpha: p.alpha * (1.0 - soft), ..*p } }
    });
    let comes = new.iter().map(|q| match old.iter().find(|p| p.source == q.source) {
        // a source of both scenes travels to its new place
        Some(p) => {
            let mix = |a: f32, b: f32| a + (b - a) * soft;
            Placed {
                source: q.source,
                x: mix(p.x, q.x),
                y: mix(p.y, q.y),
                w: mix(p.w, q.w),
                h: mix(p.h, q.h),
                alpha: mix(p.alpha, q.alpha),
            }
        }
        None if slides => Placed { x: q.x + 1.0 - soft, ..*q },
        None => Placed { alpha: q.alpha * soft, ..*q },
    });
    leaves.chain(comes).collect()
}

/// Lets an edge or the middle of something that is moved stick to the edges, the middle and the
/// other sources. Gives the corrected position, and the line that it sticks to.
pub fn snap(start: f32, size: f32, lines: &[f32], reach: f32) -> (f32, Option<f32>) {
    let mut best: Option<(f32, f32)> = None;
    for part in [0.0, size / 2.0, size] {
        // the middle of something belongs to the middle of the picture, not to an edge
        for line in lines.iter().filter(|line| part != size / 2.0 || **line == 0.5) {
            let off = line - (start + part);
            if off.abs() < best.map_or(reach, |(off, _)| f32::abs(off)) {
                best = Some((off, *line));
            }
        }
    }
    best.map_or((start, None), |(off, line)| (start + off, Some(line)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(items: &[(u32, f32)]) -> Scene {
        let items = items.iter().map(|(source, x)| Item { source: *source, x: *x, w: 0.5, ..Default::default() });
        Scene { name: String::new(), items: items.collect() }
    }

    #[test]
    fn scenes_flow_into_each_other() {
        let (a, b) = (scene(&[(1, 0.0), (2, 0.5)]), scene(&[(1, 0.5), (3, 0.0)]));
        for change in [Change::Cut, Change::Glide, Change::Slide, Change::Dip] {
            assert_eq!(moment(change, &a, &b, 1.0), placed(&b), "{change:?}");
        }
        assert_eq!(moment(Change::Dip, &a, &b, 0.0), placed(&a));
        let start = moment(Change::Glide, &a, &b, 0.0);
        let at = |list: &[Placed], id| *list.iter().find(|p| p.source == id).unwrap();
        assert_eq!((at(&start, 1).x, at(&start, 2).alpha, at(&start, 3).alpha), (0.0, 1.0, 0.0));
        let half = moment(Change::Glide, &a, &b, 0.5);
        assert!(at(&half, 1).x > 0.25 && at(&half, 1).x < 0.5 && at(&half, 2).alpha < 0.5);
    }

    #[test]
    fn pictures_keep_their_shape() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} {b}");
        let mut item = Item { x: 0.6, y: 0.0, w: 0.4, h: 1.0, ..Default::default() };
        fit(&mut item, 16.0 / 9.0, true);
        near(item.w, 0.4);
        near(item.h, 0.4);
        near(item.y, 0.3);
        // a window that becomes narrow and wide again is as large as before
        fit(&mut item, 8.0 / 9.0, false);
        near(item.w, 0.2);
        fit(&mut item, 16.0 / 9.0, false);
        near(item.w, 0.4);
        near(item.x, 0.6);
    }

    #[test]
    fn things_stick_to_edges_and_the_middle() {
        assert_eq!(snap(0.01, 0.3, &[0.0, 0.5, 1.0], 0.02), (0.0, Some(0.0)));
        assert_eq!(snap(0.36, 0.3, &[0.0, 0.5, 1.0], 0.02).1, Some(0.5));
        assert_eq!(snap(0.2, 0.1, &[0.0, 0.5, 1.0], 0.02), (0.2, None));
        assert_eq!(snap(0.2, 0.1, &[0.25, 1.0], 0.02), (0.2, None));
    }

    #[test]
    fn nothing_hangs_over_the_edge() {
        assert_eq!((keep(-0.2, 0.3), keep(0.9, 0.5), keep(0.3, 0.3)), (0.0, 0.5, 0.3));
        assert_eq!((keep(0.3, 1.0), keep(0.1, 1.5), keep(-0.7, 1.5)), (0.0, 0.0, -0.5));
    }

    #[test]
    fn a_project_survives_its_file() {
        let mut project = Project::default();
        project.sources.push(Source { id: 9, kind: Kind::Color { color: [1, 2, 3] }, ..Default::default() });
        project.scene_mut().items.push(Item { source: 9, ..Default::default() });
        let text = ron::ser::to_string(&project).unwrap();
        assert_eq!(ron::from_str::<Project>(&text).unwrap(), project);
        assert_eq!(project.new_id(), 10);
        project.scene_mut().items.clear();
        project.tidy();
        assert!(project.sources.is_empty());
        assert_eq!(ron::from_str::<Project>("()").unwrap().sounds.len(), 2);
    }

    #[test]
    fn only_one_kind_of_sound_is_heard() {
        let mut project = Project::default();
        assert_eq!(project.hears(), Hears::Computer);
        project.sounds[0].volume = 0.5;
        project.sounds.push(Sound { id: 3, from: From::Program("mpv".into()), ..Default::default() });
        for what in [Hears::Windows, Hears::Programs, Hears::Nothing, Hears::Computer, Hears::Windows] {
            project.hear(what);
            assert_eq!(project.hears(), what);
            assert!(!project.sounds[1].muted, "the microphone stays as it is");
        }
        assert_eq!((project.sounds.len(), project.sounds[0].id, project.sounds[0].volume), (3, 1, 0.5));
        project.sounds.remove(0);
        project.hear(Hears::Windows);
        assert_eq!((project.hears(), project.sounds.len()), (Hears::Windows, 3));
        let wild = Settings { height: 7, fps: 0, ..Default::default() }.sane();
        assert_eq!((wild.size(), wild.fps), ((640, 360), 10));
        assert_eq!(Settings::default().size(), (1920, 1080));
    }
}
