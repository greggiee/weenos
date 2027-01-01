//! Ween Studio: records and streams the screen, cameras, pictures and sounds.

mod chat;
mod engine;
mod letters;
mod output;
#[path = "../parts.rs"]
#[allow(dead_code)]
mod parts;
mod portal;
mod project;
mod stage;
#[path = "../text.rs"]
mod text;
mod view;

use std::sync::atomic::Ordering::Relaxed;
use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};

use cosmic::{
    Application, ApplicationExt, Core, Element,
    app::{CosmicFlags, Settings, Task},
    dbus_activation, executor,
    iced::{
        Event as Input, Size, Subscription, core::image::Allocation, event, futures::StreamExt, keyboard, runtime, time,
    },
    widget::image,
};

use crate::{
    chat::Line,
    engine::{Engine, Event, Use, encoder_for},
    letters::Picture,
    output::{Output, Status, new_file, next_kbps},
    portal::Opened,
    project::{Codec, From, Item, Keys, Kind, Project, Scene, Sound, Source, fit},
    text::t,
};

const WORDS: [&str; 7] = ["show", "record", "pause", "clip", "live", "mute", "scene"];
/// The mixer of the machine and the lists of the window are looked at this often.
const BEAT: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
    let mut words = std::env::args().skip(1);
    let order = Order { word: words.next(), rest: words.collect() };
    if order.word.as_ref().is_some_and(|word| !WORDS.contains(&word.as_str())) {
        eprintln!("ween-studio [{}]", WORDS.join(" | "));
        return ExitCode::FAILURE;
    }
    if order.word.as_ref().is_some_and(|word| word != "show") {
        // a shortcut must not bring the window in front of a game
        // SAFETY: nothing else runs yet
        unsafe { std::env::remove_var("XDG_ACTIVATION_TOKEN") };
    }
    parts::draw_with(false);
    let settings = Settings::default()
        .size(Size::new(1320., 860.))
        .size_limits(cosmic::iced::Limits::NONE.min_width(560.).min_height(420.))
        .exit_on_close(false);
    match cosmic::app::run_single_instance::<Studio>(settings, order) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

/// `ween-studio record` and the like; a keyboard shortcut reaches the open window this way.
#[derive(Clone, Debug)]
pub struct Order {
    word: Option<String>,
    rest: Vec<String>,
}

impl CosmicFlags for Order {
    type SubCommand = String;
    type Args = Vec<String>;

    fn action(&self) -> Option<&String> {
        self.word.as_ref()
    }

    fn args(&self) -> Vec<&str> {
        self.rest.iter().map(String::as_str).collect()
    }
}

/// A change of the project.
#[derive(Clone)]
pub struct Act(Arc<dyn Fn(&mut Project) + Send + Sync>);

impl fmt::Debug for Act {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Act")
    }
}

/// Changes with the same name that follow each other are taken back together.
pub fn edit(name: &'static str, act: impl Fn(&mut Project) + Send + Sync + 'static) -> Message {
    Message::Edit(name, Act(Arc::new(act)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    Add,
    Sounds,
    Stream,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Sources,
    Chat,
}

/// What somebody wants to begin with.
#[derive(Clone, Copy, Debug)]
pub enum Start {
    Screen,
    ScreenAndCamera,
    Camera,
}

/// What is plugged in and running: name for people, name for the computer.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub cameras: Vec<(String, String)>,
    pub microphones: Vec<(String, String)>,
    pub programs: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Engine(Event),
    /// A picture has arrived on the graphics card.
    Ready(Option<Allocation>),
    Tick,
    Edit(&'static str, Act),
    /// The mouse was let go: the next change is a new one.
    Settled,
    Undo,
    Redo,
    Select(Option<u32>),
    Nudge(f32, f32),
    Start(Start),
    /// A new source for this scene, in the box that is given
    Add(Kind, [f32; 4]),
    AddFile(bool),
    Again(u32),
    Opened(u32, Result<Opened, String>),
    Painted(u32, String, Result<Arc<Picture>, String>),
    Key(u32, String),
    Chat(Line),
    Do(&'static str),
    Replay(bool),
    Saved(Result<Option<PathBuf>, String>),
    Folder,
    Side(Side),
    Drawer(Option<Drawer>),
    Found(Found),
    Programs(Vec<String>),
    Encoders(HashMap<Codec, Option<&'static str>>),
    Awake(Option<zbus::Connection>),
    Shown(cosmic::iced::window::Id),
    Open(PathBuf),
    Web(&'static str),
    Dismiss,
    Quit,
    Nothing,
}

pub struct Note {
    pub good: bool,
    pub text: String,
    pub file: Option<PathBuf>,
}

pub struct Studio {
    core: Core,
    pub project: Project,
    pub keys: Keys,
    engine: Option<Engine>,
    /// Why there is no picture at all
    pub trouble: Option<String>,
    /// It is on the graphics card already: what is not would leave a hole until it is
    pub picture: Option<Allocation>,
    /// The next picture is on its way there
    loading: Option<Instant>,
    /// From 0 to 1, by the number of the sound; 0 is the mix
    pub loud: HashMap<u32, f32>,
    pub selected: Option<u32>,
    pub lost: HashMap<u32, String>,
    screens: HashMap<u32, Opened>,
    /// The desktop is asking the person which screen
    asked: HashSet<u32>,
    painted: HashMap<u32, String>,
    fresh: HashSet<u32>,
    /// The visible size of every source, to see when it changes
    shapes: HashMap<u32, (f32, f32)>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    last: &'static str,
    unsaved: bool,
    pub film: Vec<(Use, Arc<Output>)>,
    pub live: Vec<Arc<Output>>,
    pub replay: Option<Arc<Output>>,
    pub lines: Vec<Line>,
    pub side: Side,
    pub drawer: Option<Drawer>,
    pub note: Option<Note>,
    pub counting: Option<Instant>,
    pub found: Found,
    pub encoders: HashMap<Codec, Option<&'static str>>,
    /// Came before there was a picture
    waiting: Option<Order>,
    ticks: u32,
    /// While this is held, neither the screen nor the computer falls asleep.
    awake: Option<zbus::Connection>,
    /// Called from the keyboard, perhaps inside of a game: the window stays out of the way
    hidden: bool,
    /// Files that are still being completed
    finishing: u32,
    leaving: bool,
}

fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    message: impl Fn(T) -> Message + Send + 'static,
) -> Task<Message> {
    cosmic::task::future(async move {
        match tokio::task::spawn_blocking(work).await {
            Ok(value) => message(value),
            Err(_) => Message::Nothing,
        }
    })
}

/// For somebody who is in a game and does not see the window
fn tell(text: &str) {
    parts::start("notify-send", &["-a", "Ween Studio", "-i", "org.weenos.Studio", "-e", "Ween Studio", text]);
}

/// The desktop does not fall asleep for as long as this connection is there.
async fn stay_awake() -> zbus::Result<zbus::Connection> {
    let bus = zbus::Connection::session().await?;
    let name = "org.freedesktop.ScreenSaver";
    let why = ("org.weenos.Studio", "Recording");
    bus.call_method(Some(name), "/org/freedesktop/ScreenSaver", Some(name), "Inhibit", &why).await?;
    Ok(bus)
}

/// The look of a new camera: a circle in the corner, over a screen.
fn corner_camera(source: &mut Source) {
    let side = (1.0 - 9.0 / 16.0) / 2.0;
    source.effects.crop = [side, 0.0, side, 0.0];
    source.effects.round = 1.0;
    source.effects.border = 0.02;
    source.effects.mirror = true;
}

impl Studio {
    /// Nothing that decides over the encoders may change now.
    pub fn busy(&self) -> bool {
        !self.film.is_empty() || !self.live.is_empty() || self.replay.is_some()
    }

    pub fn seconds(&self) -> Option<u64> {
        self.film.first().map(|(_, film)| film.length().as_secs())
    }

    pub fn resting(&self) -> bool {
        self.film.first().is_some_and(|(_, film)| film.resting())
    }

    /// Pictures that the computer was too busy for, while something is recorded or streamed.
    pub fn skipped(&self) -> u64 {
        let works = !self.film.is_empty() || !self.live.is_empty();
        self.engine.as_ref().filter(|_| works).map_or(0, |engine| engine.skipped.load(Relaxed))
    }

    pub fn kbps(&self) -> u32 {
        self.engine.as_ref().map_or(0, Engine::kbps)
    }

    pub fn can_undo(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    fn failed(&mut self, text: impl Into<String>) {
        self.note = Some(Note { good: false, text: text.into(), file: None });
    }

    // ------------------------------------------------------------ the picture

    /// A new mixer, at the beginning and for another size of the picture.
    fn restart(&mut self) -> Task<Message> {
        self.engine = None;
        self.painted.clear();
        self.shapes.clear();
        self.trouble = None;
        for (_, screen) in self.screens.drain() {
            tokio::spawn(screen.close());
        }
        match Engine::new(&self.project.settings) {
            Ok((engine, events)) => {
                self.engine = Some(engine);
                cosmic::task::stream(events.map(Message::Engine))
            }
            Err(err) => {
                self.trouble = Some(err);
                Task::none()
            }
        }
    }

    /// Hands the newest picture to the graphics card, one at a time. The last one is shown until then.
    fn load(&mut self) -> Task<Message> {
        // an answer that never comes must not stop everything
        if self.loading.is_some_and(|since| since.elapsed() < Duration::from_secs(1)) {
            return Task::none();
        }
        let data = self.engine.as_ref().and_then(|engine| engine.view.lock().unwrap().take());
        let Some(data) = data else { return Task::none() };
        self.loading = Some(Instant::now());
        let (width, height) = engine::VIEW;
        runtime::image::allocate(image::Handle::from_rgba(width, height, data))
            .map(|picture| cosmic::Action::App(Message::Ready(picture.ok())))
    }

    /// The programs whose windows are recorded
    pub fn windows(&self) -> Vec<String> {
        self.engine.as_ref().map(Engine::windows).unwrap_or_default()
    }

    /// Brings everything in line with the project; `old` is what it was before.
    fn follow(&mut self, old: &Project) -> Task<Message> {
        self.unsaved = true;
        let mut tasks = Vec::new();
        let size = |project: &Project| (project.settings.height, project.settings.fps);
        if size(old) != size(&self.project) || self.engine.is_none() {
            tasks.push(self.restart());
        }
        let Some(engine) = &mut self.engine else { return Task::batch(tasks) };
        for (id, trouble) in engine.follow(&self.project) {
            self.lost.insert(id, trouble);
        }
        let settings = &self.project.settings;
        if old.current != self.project.current && old.scenes.get(old.current).is_some() {
            let time = Duration::from_millis(settings.change_ms.into());
            engine.change(old.scene().clone(), self.project.scene().clone(), settings.change, time);
        } else {
            engine.place(self.project.scene());
        }

        let project = &self.project;
        let here = |id: &u32| project.source(*id).is_some() || project.sounds.iter().any(|sound| sound.id == *id);
        self.painted.retain(|id, _| here(id));
        self.lost.retain(|id, _| here(id));
        self.shapes.retain(|id, _| here(id));
        self.fresh.retain(here);
        self.loud.retain(|id, _| *id == 0 || here(id));
        self.selected = self.selected.filter(|id| project.scene().items.iter().any(|item| item.source == *id));
        let gone: Vec<u32> = self.screens.keys().filter(|id| !here(id)).copied().collect();
        for id in gone {
            if let Some(screen) = self.screens.remove(&id) {
                tokio::spawn(screen.close());
            }
        }
        for source in &project.sources {
            if let Kind::Screen { token } = &source.kind
                && !engine.has_screen(source.id)
                && !self.lost.contains_key(&source.id)
                // the desktop would ask which screen: only for what is seen now
                && (!token.is_empty() || project.scene().items.iter().any(|item| item.source == source.id))
                && self.asked.insert(source.id)
            {
                let (id, token) = (source.id, token.clone());
                tasks.push(cosmic::task::future(async move { Message::Opened(id, portal::open(token).await) }));
            }
        }
        tasks.push(self.paint());
        Task::batch(tasks)
    }

    /// Texts, pictures, colours and the chat are painted here, and only when they have changed.
    fn paint(&mut self) -> Task<Message> {
        let height = self.project.settings.height;
        let mut tasks = Vec::new();
        for source in &self.project.sources {
            let mark = match &source.kind {
                Kind::Chat => format!("{:?}", self.lines.last().map(|line| (self.lines.len(), line))),
                kind @ (Kind::Text { .. } | Kind::Image { .. } | Kind::Color { .. }) => format!("{kind:?}"),
                _ => continue,
            };
            if self.painted.get(&source.id) == Some(&mark) {
                continue;
            }
            self.painted.insert(source.id, mark.clone());
            let (id, kind) = (source.id, source.kind.clone());
            let lines = if kind == Kind::Chat { self.lines[self.lines.len().saturating_sub(30)..].to_vec() } else { vec![] };
            let draw = move || match kind {
                Kind::Text { text, size, color, bold } => {
                    Ok(letters::write(&[(&text, color, bold)], size * height as f32 / 1080.0, None))
                }
                Kind::Image { path } => letters::open(&path),
                Kind::Color { color } => Ok(letters::plain(color)),
                _ => Ok(letters::chat(&lines)),
            };
            tasks.push(in_background(draw, move |picture| Message::Painted(id, mark.clone(), picture.map(Arc::new))));
        }
        Task::batch(tasks)
    }

    /// A window that changes its size, a camera that has just started: keep them in shape.
    fn reshape(&mut self) {
        let Some(engine) = &self.engine else { return };
        let mut moved = false;
        for source in &self.project.sources {
            // a colour fills whatever it is given, and texts know their size
            if matches!(source.kind, Kind::Color { .. } | Kind::Text { .. }) {
                continue;
            }
            let Some((width, height)) = engine.size_of(source.id) else { continue };
            let [left, top, right, bottom] = source.effects.crop;
            let size = (width as f32 * (1.0 - left - right), height as f32 * (1.0 - top - bottom));
            let before = self.shapes.insert(source.id, size);
            let new = self.fresh.remove(&source.id);
            if new || before.is_some_and(|before| before != size) {
                let items = self.project.scenes.iter_mut().flat_map(|scene| &mut scene.items);
                for item in items.filter(|item| item.source == source.id) {
                    fit(item, size.0 / size.1.max(1.0), new);
                }
                moved = true;
            }
        }
        if moved {
            for (id, trouble) in self.engine.as_mut().map(|engine| engine.follow(&self.project)).unwrap_or_default() {
                self.lost.insert(id, trouble);
            }
            if let Some(engine) = &self.engine {
                engine.place(self.project.scene());
            }
            self.unsaved = true;
        }
    }

    /// Puts a new source in front of everything else in this scene.
    fn add(&mut self, kind: Kind, [x, y, w, h]: [f32; 4]) -> u32 {
        let id = self.project.new_id();
        self.project.sources.push(Source { id, kind, ..Default::default() });
        self.project.scene_mut().items.push(Item { source: id, x, y, w, h, ..Default::default() });
        self.fresh.insert(id);
        self.selected = Some(id);
        id
    }

    fn remember(&mut self, old: Project, name: &'static str) {
        if name != self.last || name.is_empty() {
            self.undo.push(old);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.last = name;
        self.redo.clear();
    }

    // ------------------------------------------------------------ recording and streaming

    fn begin(&mut self, purpose: Use, target: output::Target) -> Result<Arc<Output>, String> {
        let engine = self.engine.as_mut().ok_or(t("There is no picture"))?;
        if self.film.is_empty() && self.live.is_empty() {
            engine.skipped.store(0, Relaxed);
        }
        let output = Output::new(target, engine.tracks(purpose))?;
        if let Err(err) = engine.attach(purpose, output.clone()) {
            let _ = output.finish(false);
            return Err(err);
        }
        Ok(output)
    }

    fn film(&mut self) {
        self.counting = None;
        let path = new_file(&self.project.settings.folder(), "Ween");
        let mut wanted = vec![(Use::File, path.clone())];
        if self.project.settings.upright {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            wanted.push((Use::Upright, path.with_file_name(format!("{name} 9x16.mkv"))));
        }
        for (purpose, path) in wanted {
            match self.begin(purpose, output::Target::File(path)) {
                Ok(film) => self.film.push((purpose, film)),
                Err(err) => self.failed(err),
            }
        }
    }

    fn cut(&mut self) -> Task<Message> {
        self.counting = None;
        let mp4 = self.project.settings.mp4;
        let mut tasks = Vec::new();
        for (purpose, film) in std::mem::take(&mut self.film) {
            if let Some(engine) = &mut self.engine {
                engine.detach(purpose, &film);
            }
            self.finishing += 1;
            tasks.push(in_background(move || film.finish(mp4), Message::Saved));
        }
        Task::batch(tasks)
    }

    fn go_live(&mut self) -> Task<Message> {
        for target in self.project.targets.clone().into_iter().filter(|target| target.on) {
            let key = self.keys.get(&target.id).map(|key| key.trim()).unwrap_or_default();
            let url = target.url.trim().trim_end_matches('/');
            if key.is_empty() && target.service != project::Service::Custom || !url.starts_with("rtmp") {
                continue;
            }
            let address = if key.is_empty() { url.to_string() } else { format!("{url}/{key}") };
            match self.begin(Use::Stream, output::Target::Net(target.id, address)) {
                Ok(live) => self.live.push(live),
                Err(err) => self.failed(err),
            }
        }
        if self.live.is_empty() {
            self.drawer = Some(Drawer::Stream);
            self.core.window.show_context = true;
        } else if self.project.settings.record_with_stream && self.film.is_empty() {
            self.film();
        }
        Task::none()
    }

    fn end_live(&mut self) {
        for live in std::mem::take(&mut self.live) {
            if let Some(engine) = &mut self.engine {
                engine.detach(Use::Stream, &live);
            }
            // closing a connection may wait for the other side
            std::thread::spawn(move || live.finish(false));
        }
    }

    fn set_replay(&mut self, on: bool) {
        if let Some(replay) = self.replay.take()
            && let Some(engine) = &mut self.engine
        {
            engine.detach(Use::File, &replay);
        }
        if on {
            let length = Duration::from_secs(self.project.settings.replay_seconds.into());
            match self.begin(Use::File, output::Target::Memory(length)) {
                Ok(replay) => self.replay = Some(replay),
                Err(err) => self.failed(err),
            }
        }
    }

    fn do_word(&mut self, word: &str, rest: &[String]) -> Task<Message> {
        match word {
            "record" if self.film.is_empty() && self.counting.is_none() => {
                let wait = self.project.settings.countdown;
                if self.project.scene().items.is_empty() {
                    // straight from the keyboard, before anything was set up
                    let task = self.update(Message::Start(Start::Screen));
                    self.waiting = Some(Order { word: Some(word.into()), rest: vec![] });
                    return task;
                }
                if wait == 0 {
                    self.film();
                } else {
                    self.counting = Some(Instant::now() + Duration::from_secs(wait.into()));
                }
            }
            "record" => return self.cut(),
            "pause" => {
                let resting = !self.resting();
                for (purpose, film) in &self.film {
                    film.rest(resting);
                    if let Some(engine) = &self.engine {
                        engine.key_picture(*purpose);
                    }
                }
            }
            "clip" => match self.replay.clone() {
                Some(replay) => {
                    let path = new_file(&self.project.settings.folder(), "Ween clip");
                    let mp4 = self.project.settings.mp4;
                    self.finishing += 1;
                    return in_background(move || replay.save(path, mp4), Message::Saved);
                }
                None => {
                    self.set_replay(true);
                    tell(t("From now on the last moments are kept"));
                }
            },
            "delete" => {
                let id = self.selected.filter(|id| {
                    self.project.scene().items.iter().any(|item| item.source == *id && !item.locked)
                });
                if let Some(id) = id {
                    return self.update(take_out(id));
                }
            }
            "live" if self.live.is_empty() => return self.go_live(),
            "live" => self.end_live(),
            "mute" => {
                let is_microphone = |sound: &&mut Sound| matches!(sound.from, From::Microphone(_));
                let old = self.project.clone();
                let muted = !self.project.sounds.iter_mut().filter(is_microphone).all(|sound| sound.muted);
                self.project.sounds.iter_mut().filter(is_microphone).for_each(|sound| sound.muted = muted);
                tell(t(if muted { "The microphone is off" } else { "The microphone is on" }));
                return self.follow(&old);
            }
            "scene" => {
                let number = rest.first().and_then(|number| number.parse::<usize>().ok()).unwrap_or(1);
                if (1..=self.project.scenes.len()).contains(&number) {
                    return self.update(edit("scene", move |project| project.current = number - 1));
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn tick(&mut self) -> Task<Message> {
        self.ticks = self.ticks.wrapping_add(1);
        self.reshape();
        let mut tasks = vec![self.paint(), self.load()];

        let works = !self.film.is_empty() || !self.live.is_empty();
        if works && self.awake.is_none() {
            tasks.push(cosmic::task::future(async { Message::Awake(stay_awake().await.ok()) }));
        } else if !works {
            self.awake = None;
        }

        let trouble = |status| if let Status::Failed(err) = status { Some(err) } else { None };
        if let Some(err) = self.film.iter().find_map(|(_, film)| trouble(film.status())) {
            tasks.push(self.cut());
            self.failed(format!("{} {err}", t("The recording has stopped.")));
        }
        let failed: Vec<_> = self.live.iter().filter(|live| trouble(live.status()).is_some()).cloned().collect();
        for live in failed {
            self.live.retain(|other| !Arc::ptr_eq(other, &live));
            if let Some(engine) = &mut self.engine {
                engine.detach(Use::Stream, &live);
            }
            self.failed(format!("{} {}", t("The stream has stopped."), trouble(live.status()).unwrap_or_default()));
            tell(t("The stream has stopped."));
        }
        if self.ticks % 4 == 0 {
            if let Some(engine) = &mut self.engine
                && let Some(lag) = self.live.iter().map(|live| live.lag()).max()
            {
                engine.set_kbps(next_kbps(engine.kbps(), self.project.settings.stream_kbps, lag));
            }
            if std::mem::take(&mut self.unsaved) {
                let project = self.project.clone();
                tasks.push(in_background(move || project.save(), |_| Message::Nothing));
            }
        }
        // a program shall come into the list as soon as it plays
        if self.ticks % 4 == 0 && matches!(self.drawer, Some(Drawer::Add | Drawer::Sounds)) {
            tasks.push(in_background(engine::programs, Message::Programs));
        }
        // what was pulled out may have been plugged in again
        if self.ticks % 10 == 0 {
            let project = &self.project;
            let returns = |id: &u32| match project.source(*id) {
                Some(source) => matches!(source.kind, Kind::Camera { .. }),
                None => true,
            };
            let again: Vec<u32> = self.lost.keys().filter(|id| returns(id)).copied().collect();
            if !again.is_empty() {
                tasks.push(self.again(&again));
            }
        }
        Task::batch(tasks)
    }

    fn again(&mut self, ids: &[u32]) -> Task<Message> {
        for id in ids {
            self.lost.remove(id);
            self.asked.remove(id);
            self.painted.remove(id);
            if let Some(engine) = &mut self.engine {
                engine.forget(*id);
            }
            if let Some(screen) = self.screens.remove(id) {
                tokio::spawn(screen.close());
            }
        }
        let same = self.project.clone();
        self.follow(&same)
    }
}

impl Application for Studio {
    type Executor = executor::Default;
    type Flags = Order;
    type Message = Message;
    const APP_ID: &'static str = "org.weenos.Studio";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, order: Order) -> (Self, Task<Message>) {
        let project = Project::load();
        let hidden = order.word.as_ref().is_some_and(|word| word != "show") && !project.scene().items.is_empty();
        let mut app = Self {
            core,
            keys: project::keys(),
            engine: None,
            trouble: None,
            picture: None,
            loading: None,
            loud: HashMap::new(),
            selected: None,
            lost: HashMap::new(),
            screens: HashMap::new(),
            asked: HashSet::new(),
            painted: HashMap::new(),
            fresh: HashSet::new(),
            shapes: HashMap::new(),
            undo: vec![],
            redo: vec![],
            last: "",
            unsaved: false,
            film: vec![],
            live: vec![],
            replay: None,
            lines: vec![],
            side: Side::Sources,
            drawer: None,
            note: None,
            counting: None,
            found: Found::default(),
            encoders: HashMap::new(),
            waiting: Some(order).filter(|order| order.word.is_some()),
            ticks: 0,
            awake: None,
            hidden,
            finishing: 0,
            leaving: false,
            project,
        };
        app.set_header_title("Ween Studio".into());
        let title = match app.core.main_window_id() {
            Some(id) => app.set_window_title("Ween Studio".into(), id),
            None => Task::none(),
        };
        let same = app.project.clone();
        let first = app.follow(&same);
        let encoders = in_background(
            || [Codec::H264, Codec::Hevc, Codec::Av1].into_iter().map(|codec| (codec, encoder_for(codec))).collect(),
            Message::Encoders,
        );
        (app, Task::batch([title, first, encoders]))
    }

    fn dbus_activation(&mut self, message: dbus_activation::Message) -> Task<Message> {
        match message.msg {
            dbus_activation::Details::ActivateAction { action, args } => self.do_word(&action, &args),
            _ => match self.core.main_window_id() {
                Some(id) => cosmic::iced::window::gain_focus(id),
                None => Task::none(),
            },
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = event::listen_with(|event, status, id| match event {
            Input::Window(cosmic::iced::window::Event::Opened { .. }) => Some(Message::Shown(id)),
            Input::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if status == event::Status::Ignored =>
            {
                shortcut(&key, modifiers)
            }
            _ => None,
        });
        Subscription::batch([
            time::every(BEAT).map(|_| Message::Tick),
            chat::read(&self.project.settings.channel).map(Message::Chat),
            keys,
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Engine(Event::Picture) => {
                let load = self.load();
                if !self.fresh.is_empty() {
                    self.reshape();
                }
                if self.counting.is_some_and(|end| Instant::now() >= end) {
                    self.film();
                }
                if self.asked.is_empty()
                    && let Some(order) = self.waiting.take()
                {
                    return Task::batch([load, self.do_word(&order.word.unwrap_or_default(), &order.rest)]);
                }
                return load;
            }
            Message::Ready(picture) => {
                self.loading = None;
                self.picture = picture.or(self.picture.take());
                return self.load();
            }
            // menus are windows as well
            Message::Shown(id) if self.core.main_window_id() != Some(id) => {}
            Message::Shown(id) if self.hidden => {
                // shortcut: the desktop ignores this until it has drawn the window, nothing tells when
                return cosmic::iced::Task::future(tokio::time::sleep(Duration::from_millis(600)))
                    .then(move |()| cosmic::iced::window::minimize(id, true));
            }
            // a workbench wants all the room there is
            Message::Shown(id) => return cosmic::iced::window::maximize(id, true),
            Message::Engine(Event::Loud(id, decibels)) => {
                let now = ((decibels as f32 + 60.0) / 60.0).clamp(0.0, 1.0);
                let shown = self.loud.entry(id).or_default();
                // falls slowly, like a needle
                *shown = now.max(*shown - 0.05);
            }
            Message::Engine(Event::Lost(id, err)) => {
                // the quick way of handing pictures over does not work with every graphics driver
                let new = self.screens.get(&id).is_some_and(|screen| screen.since.elapsed() < Duration::from_secs(5));
                if let Some(engine) = &mut self.engine
                    && new
                    && !engine.plain
                {
                    engine.plain = true;
                    return self.again(&[id]);
                }
                self.loud.remove(&id);
                self.lost.insert(id, err);
            }
            Message::Engine(Event::Broken(err)) => self.failed(err),
            Message::Tick => return self.tick(),
            Message::Edit(name, act) => {
                if name == "place"
                    && self.last != name
                    && let Some(engine) = &self.engine
                {
                    engine.hurry(true);
                }
                let old = self.project.clone();
                (act.0)(&mut self.project);
                self.project.tidy();
                if self.project == old {
                    return Task::none();
                }
                // going to another scene is nothing to take back
                if old != (Project { current: old.current, ..self.project.clone() }) {
                    self.remember(old.clone(), name);
                }
                return self.follow(&old);
            }
            Message::Settled => {
                self.last = "";
                if let Some(engine) = &self.engine {
                    engine.hurry(false);
                }
            }
            Message::Undo | Message::Redo => {
                let back = matches!(message, Message::Undo);
                let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
                if let Some(mut other) = from.pop() {
                    if !self.film.is_empty() || !self.live.is_empty() || self.replay.is_some() {
                        other.settings = self.project.settings.clone();
                    }
                    let old = std::mem::replace(&mut self.project, other);
                    to.push(old.clone());
                    self.last = "";
                    return self.follow(&old);
                }
            }
            Message::Select(id) => {
                self.selected = id;
                if id.is_some() {
                    self.side = Side::Sources;
                }
            }
            Message::Nudge(x, y) => {
                if let Some(id) = self.selected {
                    return self.update(edit("nudge", move |project| {
                        for item in project.scene_mut().items.iter_mut().filter(|item| item.source == id && !item.locked) {
                            item.x = project::keep(item.x + x, item.w);
                            item.y = project::keep(item.y + y, item.h);
                        }
                    }));
                }
            }
            Message::Start(start) => {
                let old = self.project.clone();
                self.remember(old.clone(), "");
                let camera = |found: &Found| Kind::Camera {
                    device: found.cameras.first().map_or("/dev/video0", |(_, device)| device).into(),
                };
                self.found.cameras = engine::devices("Video/Source");
                if !matches!(start, Start::Camera) {
                    self.add(Kind::Screen { token: String::new() }, [0.0, 0.0, 1.0, 1.0]);
                }
                match start {
                    Start::Screen => {}
                    Start::Camera => {
                        self.add(camera(&self.found), [0.0, 0.0, 1.0, 1.0]);
                    }
                    Start::ScreenAndCamera => {
                        let id = self.add(camera(&self.found), [0.76, 0.6, 0.21, 0.36]);
                        self.project.source_mut(id).map(corner_camera);
                    }
                }
                return self.follow(&old);
            }
            Message::Add(kind, place) => {
                let old = self.project.clone();
                self.remember(old.clone(), "");
                self.add(kind, place);
                self.drawer = None;
                self.core.window.show_context = false;
                // the chat of which channel is the next question
                let asks = self.project.settings.channel.is_empty()
                    && self.selected.and_then(|id| self.project.source(id)).is_some_and(|source| source.kind == Kind::Chat);
                self.side = if asks { Side::Chat } else { Side::Sources };
                return self.follow(&old);
            }
            Message::AddFile(film) => {
                return cosmic::task::future(async move {
                    let title = t(if film { "Choose a video or a song" } else { "Choose a picture" });
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new().title(title);
                    let file = dialog.open_file().await.ok().and_then(|file| file.url().to_file_path().ok());
                    match file {
                        Some(path) if film => Message::Add(Kind::Media { path, again: true }, [0.0, 0.0, 1.0, 1.0]),
                        Some(path) => Message::Add(Kind::Image { path }, [0.25, 0.25, 0.5, 0.5]),
                        None => Message::Nothing,
                    }
                });
            }
            Message::Again(id) => {
                // choose anew instead of opening the same again
                if let Some(Source { kind: Kind::Screen { token }, .. }) = self.project.source_mut(id) {
                    token.clear();
                }
                return self.again(&[id]);
            }
            Message::Opened(id, result) => {
                self.asked.remove(&id);
                match result {
                    Ok(opened) => {
                        let file = opened.file.lock().unwrap().take();
                        let source = self.project.source_mut(id);
                        if let (Some(source), Some(file), Some(engine)) = (source, file, &mut self.engine) {
                            source.kind = Kind::Screen { token: opened.token.clone() };
                            engine.open_screen(id, file, opened.node, opened.program.clone());
                            self.lost.remove(&id);
                            self.screens.insert(id, opened);
                            let same = self.project.clone();
                            return self.follow(&same);
                        }
                        // taken away while the question was open
                        tokio::spawn(opened.close());
                    }
                    Err(err) => {
                        self.lost.insert(id, err);
                        self.waiting = None;
                    }
                }
            }
            Message::Painted(id, mark, picture) => {
                if self.painted.get(&id) != Some(&mark) {
                    return Task::none();
                }
                match (picture, &self.engine) {
                    (Ok(picture), Some(engine)) => {
                        let (data, width, height) = Arc::unwrap_or_clone(picture);
                        engine.paint(id, data, width, height);
                        if matches!(self.project.source(id), Some(Source { kind: Kind::Text { .. }, .. })) {
                            let (all_width, all_height) = self.project.settings.size();
                            let items = self.project.scenes.iter_mut().flat_map(|scene| &mut scene.items);
                            for item in items.filter(|item| item.source == id) {
                                item.w = width as f32 / all_width as f32;
                                item.h = height as f32 / all_height as f32;
                            }
                            engine.place(self.project.scene());
                        }
                    }
                    (Err(err), _) => {
                        self.lost.insert(id, err);
                    }
                    _ => {}
                }
            }
            Message::Key(id, key) => {
                if key.is_empty() { self.keys.remove(&id) } else { self.keys.insert(id, key) };
                if let Err(err) = project::save_keys(&self.keys) {
                    self.failed(err.to_string());
                }
            }
            Message::Chat(line) => {
                self.lines.push(line);
                if self.lines.len() > 300 {
                    self.lines.drain(..100);
                }
            }
            Message::Do(word) => return self.do_word(word, &[]),
            Message::Replay(on) => self.set_replay(on),
            Message::Saved(result) => {
                self.finishing = self.finishing.saturating_sub(1);
                match result {
                    Ok(file) => {
                        let name = file.as_ref().and_then(|file| file.file_name()).unwrap_or_default();
                        let text = format!("{} {}", t("Saved:"), name.to_string_lossy());
                        tell(&text);
                        self.note = Some(Note { good: true, text, file });
                    }
                    Err(err) => self.failed(err),
                }
                if self.leaving && self.finishing == 0 {
                    return cosmic::iced::exit();
                }
            }
            Message::Folder => {
                return cosmic::task::future(async {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new().title(t("Where shall recordings go?"));
                    match dialog.open_folder().await.ok().and_then(|folder| folder.url().to_file_path().ok()) {
                        Some(folder) => edit("folder", move |project| project.settings.folder = folder.clone()),
                        None => Message::Nothing,
                    }
                });
            }
            Message::Side(side) => self.side = side,
            Message::Drawer(drawer) => {
                self.drawer = drawer;
                self.core.window.show_context = drawer.is_some();
                if matches!(drawer, Some(Drawer::Add | Drawer::Sounds)) {
                    let look = || Found {
                        cameras: engine::devices("Video/Source"),
                        microphones: engine::devices("Audio/Source"),
                        programs: engine::programs(),
                    };
                    return in_background(look, Message::Found);
                }
            }
            Message::Found(found) => self.found = found,
            Message::Programs(programs) => self.found.programs = programs,
            Message::Encoders(encoders) => self.encoders = encoders,
            Message::Awake(held) => self.awake = held,
            Message::Open(path) => parts::start("xdg-open", &[&path.to_string_lossy()]),
            Message::Web(address) => parts::start("xdg-open", &[address]),
            Message::Dismiss => self.note = None,
            Message::Quit => {
                self.end_live();
                self.set_replay(false);
                if let Err(err) = self.project.save() {
                    eprintln!("{err}");
                }
                let cut = self.cut();
                if self.finishing == 0 {
                    return cosmic::iced::exit();
                }
                self.leaving = true;
                return cut;
            }
            Message::Nothing => {}
        }
        Task::none()
    }

    fn on_app_exit(&mut self) -> Option<Message> {
        Some(Message::Quit)
    }

    fn on_close_requested(&self, _: cosmic::iced::window::Id) -> Option<Message> {
        Some(Message::Quit)
    }

    fn header_end(&self) -> Vec<Element<'_, Message>> {
        view::header(self)
    }

    fn context_drawer(&self) -> Option<cosmic::app::context_drawer::ContextDrawer<'_, Message>> {
        let drawer = self.drawer.filter(|_| self.core.window.show_context)?;
        let (title, content) = view::drawer(self, drawer);
        Some(cosmic::app::context_drawer::context_drawer(content, Message::Drawer(None)).title(title))
    }

    fn view(&self) -> Element<'_, Message> {
        view::window(self)
    }
}

fn shortcut(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<Message> {
    use keyboard::{Key, key::Named};
    // one pixel of a picture in Full HD, or ten
    let (across, down) = if modifiers.shift() { (10.0 / 1920.0, 10.0 / 1080.0) } else { (1.0 / 1920.0, 1.0 / 1080.0) };
    Some(match key.as_ref() {
        Key::Named(Named::ArrowLeft) => Message::Nudge(-across, 0.0),
        Key::Named(Named::ArrowRight) => Message::Nudge(across, 0.0),
        Key::Named(Named::ArrowUp) => Message::Nudge(0.0, -down),
        Key::Named(Named::ArrowDown) => Message::Nudge(0.0, down),
        Key::Named(Named::Escape) => Message::Select(None),
        Key::Named(Named::Delete | Named::Backspace) => Message::Do("delete"),
        Key::Character("z" | "Z") if modifiers.command() && modifiers.shift() => Message::Redo,
        Key::Character("z") if modifiers.command() => Message::Undo,
        Key::Character("y") if modifiers.command() => Message::Redo,
        Key::Character("r") if modifiers.command() => Message::Do("record"),
        Key::Character(number) if modifiers.command() => {
            let number = number.parse::<usize>().ok().filter(|number| *number > 0)?;
            edit("scene", move |project| project.current = (number - 1).min(project.scenes.len() - 1))
        }
        _ => return None,
    })
}

/// Takes a source out of this scene.
pub fn take_out(id: u32) -> Message {
    edit("", move |project| project.scene_mut().items.retain(|item| item.source != id))
}

pub fn scene_name(scene: &Scene, index: usize) -> String {
    if scene.name.is_empty() { format!("{} {}", t("Scene"), index + 1) } else { scene.name.clone() }
}

#[cfg(test)]
mod tests {
    use crate::{project::Service, text};

    #[test]
    fn every_used_text_is_translated() {
        let sources = [include_str!("main.rs"), include_str!("view.rs"), include_str!("stage.rs")];
        // these are chosen inside of the brackets
        let more = [
            "The microphone is off",
            "The microphone is on",
            "Choose a video or a song",
            "Choose a picture",
            "Screen or window",
            "Camera",
            "Picture",
            "Video or music",
            "Text",
            "Colour",
            "Chat",
            Service::Custom.name(),
        ];
        text::check(&sources, more.into_iter());
    }
}
