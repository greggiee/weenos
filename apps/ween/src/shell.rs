//! `ween shell`: the start menu, the Orbit, the living drop and the widgets. One program for all of
//! them, and it only runs when one of them is wanted.

use std::{
    os::unix::net::UnixDatagram,
    path::PathBuf,
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

use cosmic::{
    Application, Core, Element,
    app::{Settings, Task},
    iced::{
        Color, Event, Length, Limits, Point, Size, Subscription,
        core::event::wayland::{Event as Wayland, LayerEvent, OutputEvent},
        event::{self, PlatformSpecific},
        futures::{SinkExt, channel::mpsc},
        keyboard::{self, Key, key::Named},
        mouse,
        platform_specific::shell::commands::activation,
        runtime::platform_specific::wayland::{
            CornerRadius,
            layer_surface::{IcedMargin, IcedOutput, SctkLayerSurfaceSettings},
        },
        stream, window,
    },
    surface::action::{LiveSettings, app_layer_shell, destroy_layer_shell},
    theme,
    widget::text_input,
};
use cosmic::cctk::{
    sctk::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    wayland_client::protocol::wl_output::WlOutput,
};

use crate::{
    finder::{self, Answer, App, Ask, Hit},
    look::{self, Kind, Opens, Shell, Widget},
    orbit::{DISC, RESTING, Touch},
    player::{self, Track},
    system,
    weather::{self, Weather},
    widgets,
};

fn socket() -> PathBuf {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    folder.join("ween-shell")
}

/// Sends a word to the running shell. False when there is none.
pub fn tell(word: &str) -> bool {
    let sent = || UnixDatagram::unbound()?.send_to(word.as_bytes(), socket());
    if sent().is_ok() {
        return true;
    }
    if word == "reload" && Shell::load().needed() {
        // somebody who plays with the switches must not run into the limit that stops a crashing program
        let start = "systemctl --user reset-failed ween-shell; exec systemctl --user restart ween-shell";
        system::start("sh", &["-c", start]);
    }
    false
}

/// What the Super key and the Ween button run.
pub fn open_menu() -> Result<(), String> {
    match Shell::load().opens {
        Opens::Search => system::start("cosmic-launcher", &[]),
        Opens::Library => system::start("cosmic-app-library", &[]),
        Opens::Start | Opens::Orbit | Opens::Overview if tell("menu") => {}
        Opens::Start | Opens::Orbit | Opens::Overview => return run(true),
    }
    Ok(())
}

pub fn run(menu: bool) -> Result<(), String> {
    if !menu {
        if let Err(err) = look::migrate_dock() { eprintln!("ween dock: {err}"); }
        // COSMIC's own settings may have changed it since
        let _ = look::share_cursor();
    }
    if !menu && !Shell::load().needed() {
        return Ok(());
    }
    if tell("hello") {
        return Err("ween shell: already running".into());
    }
    system::draw_with(true);
    let settings = Settings::default().no_main_window(true).exit_on_close(false).transparent(true);
    cosmic::app::run::<Desk>(settings, menu).map_err(|err| err.to_string())
}

#[derive(Clone, Debug)]
pub enum Message {
    Word(String),
    Apps(Vec<App>),
    Track(Option<Track>),
    Search(Answer),
    Tick,
    Grow,
    Weather(Option<Weather>),
    Output(OutputEvent, WlOutput),
    Unfocused(window::Id),
    Orbit(Touch),
    Query(String),
    First,
    Open(PathBuf),
    Pick(u32),
    Pin(usize),
    ToDesktop(usize),
    Aside(Option<usize>),
    Menu,
    Close,
    Player(&'static str),
    Volume(f32),
    Run(&'static str, &'static [&'static str]),
    Entered(window::Id),
    Left(window::Id),
    Press(window::Id),
    Move(Point),
    Release,
    /// The app, and the permission to come to the front
    Go(PathBuf, Option<String>),
    Nothing,
}

struct Drag {
    id: window::Id,
    from: Option<Point>,
    start: (i32, i32),
}

pub struct Desk {
    core: Core,
    pub shell: Shell,
    output: Option<WlOutput>,
    pub screen: Size,
    pub apps: Vec<App>,
    pub pinned: Vec<String>,
    pub track: Option<Track>,
    menu: Option<(window::Id, Opens)>,
    /// The apps below the overview.
    dash: Option<window::Id>,
    closed: Option<Instant>,
    pub query: String,
    pub hits: Vec<Hit>,
    /// The app whose extra buttons are open in the start menu.
    pub aside: Option<usize>,
    ask: Option<mpsc::Sender<Ask>>,
    drop: Option<window::Id>,
    pub drop_wide: f32,
    hovered: bool,
    placed: Vec<(window::Id, usize)>,
    drag: Option<Drag>,
    pub now: jiff::Zoned,
    pub load: system::Load,
    pub weather: Option<Weather>,
    weather_at: Option<Instant>,
    open_at_start: bool,
}

pub const SEARCH: &str = "ween-start-search";
pub const FACE: f32 = 68.0;
const DROP_WIDE: f32 = 470.0;

fn action(action: cosmic::surface::Action<Message>) -> Task<Message> {
    cosmic::task::message(cosmic::Action::Surface(action))
}

fn round(radius: u32) -> CornerRadius {
    CornerRadius { top_left: radius, top_right: radius, bottom_left: radius, bottom_right: radius }
}

pub fn size_of(widget: &Widget) -> (u32, u32) {
    match (widget.kind, widget.large) {
        (Kind::Clock, false) => (260, 130),
        (Kind::Clock, true) => (440, 210),
        (Kind::Dial, false) => (190, 190),
        (Kind::Dial, true) => (300, 300),
        (Kind::Calendar, false) => (270, 270),
        (Kind::Calendar, true) => (360, 350),
        (Kind::Music, false) => (380, 132),
        (Kind::Music, true) => (320, 458),
        (Kind::Sound, false) => (380, 100),
        (Kind::Sound, true) => (720, 160),
        (Kind::System, false) => (270, 130),
        (Kind::System, true) => (400, 180),
        (Kind::Weather, false) => (260, 130),
        (Kind::Weather, true) => (380, 210),
    }
}

/// How round the glass of a surface is.
fn radius_of(widget: &Widget) -> u32 {
    match widget.kind {
        Kind::Dial => 255,
        _ => theme::active().cosmic().radius_l()[0] as u32,
    }
}

impl Desk {
    fn layer(&self, settings: SctkLayerSurfaceSettings, radius: u32) -> Task<Message> {
        let output = self.output.clone().map_or(IcedOutput::Active, IcedOutput::Output);
        let live = LiveSettings { corners: Some(round(radius)), ..Default::default() };
        action(app_layer_shell::<Self>(
            move |_| live,
            move |_| SctkLayerSurfaceSettings {
                output: output.clone(),
                size_limits: Limits::NONE,
                ..settings.clone()
            },
            None,
        ))
    }

    fn show_menu(&mut self, opens: Opens) -> Task<Message> {
        // the key that closed the menu by taking its focus must not open it again
        if self.closed.is_some_and(|closed| closed.elapsed() < Duration::from_millis(250)) {
            return Task::none();
        }
        let id = window::Id::unique();
        self.menu = Some((id, opens));
        self.query.clear();
        self.hits.clear();
        self.aside = None;
        self.pinned = look::pinned();
        let common = SctkLayerSurfaceSettings {
            id,
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            namespace: "ween-menu".into(),
            exclusive_zone: 0,
            ..Default::default()
        };
        let show = if opens == Opens::Orbit {
            // the whole disc must fit, whatever the screen is
            let side = DISC.min(self.screen.height.max(480.0) - 20.0) as u32;
            let settings = SctkLayerSurfaceSettings {
                size: Some((Some(side), Some(side))),
                exclusive_zone: -1,
                ..common
            };
            self.layer(settings, 255)
        } else if opens == Opens::Overview {
            // the compositor spreads the windows out while a surface of this name is there
            let search = SctkLayerSurfaceSettings {
                size: Some((Some(widgets::SEARCH_WIDE), Some(widgets::SEARCH_TALL))),
                anchor: Anchor::TOP,
                margin: IcedMargin { top: 14, ..Default::default() },
                namespace: "ween-overview".into(),
                ..common.clone()
            };
            let dash = window::Id::unique();
            self.dash = Some(dash);
            let apps = SctkLayerSurfaceSettings {
                id: dash,
                size: Some((Some(widgets::dash_wide(self)), Some(widgets::DASH_TALL))),
                anchor: Anchor::BOTTOM,
                margin: IcedMargin { bottom: 16, ..Default::default() },
                keyboard_interactivity: KeyboardInteractivity::None,
                namespace: "ween-dash".into(),
                ..common
            };
            let radius = theme::active().cosmic().radius_l()[0] as u32;
            Task::batch([
                self.layer(search, radius),
                self.layer(apps, radius),
                text_input::focus(cosmic::widget::Id::new(SEARCH)),
            ])
        } else {
            let height = (self.screen.height.max(480.0) - 90.0).min(690.0) as u32;
            let edge = if look::bar_on_top() { Anchor::TOP } else { Anchor::BOTTOM };
            let side = if look::menu_on_the_left() { Anchor::LEFT } else { Anchor::empty() };
            let settings = SctkLayerSurfaceSettings {
                size: Some((Some(widgets::START), Some(height))),
                anchor: edge | side,
                margin: IcedMargin { top: 10, right: 0, bottom: 10, left: 10 },
                ..common
            };
            let radius = theme::active().cosmic().radius_l()[0] as u32;
            Task::batch([
                self.layer(settings, radius),
                text_input::focus(cosmic::widget::Id::new(SEARCH)),
            ])
        };
        let fresh = cosmic::task::future(async {
            Message::Apps(tokio::task::spawn_blocking(finder::apps).await.unwrap_or_default())
        });
        Task::batch([show, fresh])
    }

    fn close_menu(&mut self) -> Task<Message> {
        self.ask = None;
        self.hits.clear();
        self.query.clear();
        let dash = self.dash.take().map_or_else(Task::none, |id| action(destroy_layer_shell(id)));
        match self.menu.take() {
            Some((id, _)) => {
                self.closed = Some(Instant::now());
                Task::batch([dash, action(destroy_layer_shell(id))])
            }
            None => Task::none(),
        }
    }

    fn ask(&mut self, ask: Ask) {
        if let Some(sender) = &mut self.ask {
            let _ = sender.try_send(ask);
        }
    }

    /// Takes everything off the desktop and puts it up as the settings say.
    fn rebuild(&mut self) -> Task<Message> {
        let mut tasks: Vec<_> =
            self.placed.drain(..).map(|(id, _)| action(destroy_layer_shell(id))).collect();
        tasks.extend(self.drop.take().map(|id| action(destroy_layer_shell(id))));
        if self.output.is_none() {
            return Task::batch(tasks);
        }
        for index in 0..self.shell.widgets.len() {
            let widget = self.shell.widgets[index];
            let id = window::Id::unique();
            self.placed.push((id, index));
            let (wide, tall) = size_of(&widget);
            let settings = SctkLayerSurfaceSettings {
                id,
                layer: Layer::Bottom,
                keyboard_interactivity: KeyboardInteractivity::None,
                namespace: "ween-widget".into(),
                anchor: Anchor::TOP | Anchor::LEFT,
                margin: self.margin(&widget),
                size: Some((Some(wide), Some(tall))),
                exclusive_zone: -1,
                ..Default::default()
            };
            tasks.push(self.layer(settings, radius_of(&widget)));
        }
        if self.shell.drop {
            let id = window::Id::unique();
            self.drop = Some(id);
            self.drop_wide = FACE;
            let settings = SctkLayerSurfaceSettings {
                id,
                layer: Layer::Top,
                keyboard_interactivity: KeyboardInteractivity::None,
                namespace: "ween-drop".into(),
                anchor: Anchor::BOTTOM,
                margin: IcedMargin { bottom: 8, ..Default::default() },
                size: Some((Some(FACE as u32), Some(FACE as u32))),
                exclusive_zone: FACE as i32,
                ..Default::default()
            };
            tasks.push(self.layer(settings, 255));
        }
        self.listen();
        Task::batch(tasks)
    }

    /// Keeps a widget on the screen, however small the screen has become.
    fn margin(&self, widget: &Widget) -> IcedMargin {
        let (wide, tall) = size_of(widget);
        let fit = |at: i32, long: u32, full: f32| at.clamp(0, (full as i32 - long as i32).max(0));
        IcedMargin {
            left: fit(widget.x, wide, self.screen.width),
            top: fit(widget.y, tall, self.screen.height),
            ..Default::default()
        }
    }

    /// The sound is only followed while something shows it.
    fn listen(&self) {
        let playing = self.track.as_ref().is_some_and(|track| track.playing);
        let shown = self.drop.is_some()
            || matches!(self.menu, Some((_, Opens::Orbit)))
            || self.shell.widgets.iter().any(|widget| matches!(widget.kind, Kind::Music | Kind::Sound));
        player::listen(playing && shown && !RESTING.load(Relaxed));
    }

    fn has(&self, kinds: &[Kind]) -> bool {
        self.shell.widgets.iter().any(|widget| kinds.contains(&widget.kind))
    }

    fn weather_task(&mut self) -> Task<Message> {
        let due = self.weather_at.is_none_or(|at| at.elapsed() > Duration::from_secs(1800));
        if !due || !self.has(&[Kind::Weather]) || self.shell.city.trim().is_empty() {
            return Task::none();
        }
        self.weather_at = Some(Instant::now());
        let city = self.shell.city.clone();
        cosmic::task::future(async move { Message::Weather(weather::read(&city).await) })
    }

    fn launch(&mut self, entry: PathBuf) -> Task<Message> {
        let token = activation::request_token(Some(Self::APP_ID.into()), None);
        let open = token.map(move |token| cosmic::Action::App(Message::Go(entry.clone(), token)));
        Task::batch([open, self.close_menu()])
    }

    /// Ink, accent and ground for what is drawn by hand.
    pub fn colors() -> (Color, Color, Color) {
        let theme = theme::active();
        let cosmic = theme.cosmic();
        let ground = if cosmic.frosted_system_interface {
            cosmic.background(true).base
        } else {
            cosmic.background(false).base
        };
        (cosmic.on_bg_color().into(), cosmic.accent_color().into(), ground.into())
    }
}

impl Application for Desk {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = bool;
    type Message = Message;
    const APP_ID: &'static str = "org.weenos.Shell";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, menu: bool) -> (Self, Task<Message>) {
        core.set_app_type(cosmic::core::AppType::System);
        let app = Self {
            core,
            shell: Shell::load(),
            output: None,
            screen: Size::new(1280.0, 720.0),
            apps: Vec::new(),
            pinned: look::pinned(),
            track: None,
            menu: None,
            dash: None,
            closed: None,
            query: String::new(),
            hits: Vec::new(),
            aside: None,
            ask: None,
            drop: None,
            drop_wide: FACE,
            hovered: false,
            placed: Vec::new(),
            drag: None,
            now: jiff::Zoned::now(),
            load: system::Load::default(),
            weather: None,
            weather_at: None,
            open_at_start: menu,
        };
        let apps = cosmic::task::future(async {
            Message::Apps(tokio::task::spawn_blocking(finder::apps).await.unwrap_or_default())
        });
        (app, apps)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut list = vec![words(), event::listen_with(heard)];
        if self.shell.drop || self.menu.is_some() || self.has(&[Kind::Music, Kind::Sound]) {
            list.push(player::watch().map(Message::Track));
        }
        if self.menu.is_some() {
            list.push(finder::search().map(Message::Search));
        }
        let seconds = self.has(&[Kind::Dial, Kind::System])
            || self.menu.is_some()
            || (self.shell.drop || self.has(&[Kind::Music])) && self.track.as_ref().is_some_and(|track| track.playing);
        let pace = if seconds { 1 } else { 10 };
        list.push(cosmic::iced::time::every(Duration::from_secs(pace)).map(|_| Message::Tick));
        if self.drop.is_some() && self.drop_wide != self.drop_goal() {
            list.push(cosmic::iced::time::every(Duration::from_millis(15)).map(|_| Message::Grow));
        }
        if self.drag.is_some() {
            list.push(event::listen_with(dragged));
        }
        Subscription::batch(list)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Word(word) => match word.as_str() {
                "menu" => return self.update(Message::Menu),
                "reload" => {
                    let new = Shell::load();
                    if !new.needed() {
                        // as the unit is told, so that systemd does not bring it back
                        std::process::exit(0);
                    }
                    if new.city != self.shell.city {
                        self.weather_at = None;
                    }
                    self.shell = new;
                    return Task::batch([self.rebuild(), self.weather_task()]);
                }
                "quiet" | "loud" => {
                    RESTING.store(word == "quiet", Relaxed);
                    self.listen();
                }
                _ => {}
            },
            Message::Apps(apps) => {
                self.apps = apps;
                if self.shell.opens != Opens::Start {
                    // the ring begins with the favourites
                    let place = |app: &App| self.pinned.iter().position(|id| *id == app.id).unwrap_or(usize::MAX);
                    self.apps.sort_by_key(place);
                }
            }
            Message::Track(track) => {
                self.track = track;
                self.listen();
            }
            Message::Search(answer) => match answer {
                Answer::Ready(sender) => {
                    self.ask = Some(sender);
                    let query = self.query.clone();
                    self.ask(Ask::Search(query));
                }
                Answer::Found(hits) => {
                    self.hits = if self.query.is_empty() {
                        hits.into_iter().filter(|hit| hit.window).collect()
                    } else {
                        hits
                    };
                }
                Answer::Open(path) => return self.launch(path),
                Answer::Fill(text) => return self.update(Message::Query(text)),
                Answer::Close => return self.close_menu(),
            },
            Message::Tick => {
                self.now = jiff::Zoned::now();
                if self.has(&[Kind::System]) {
                    self.load = self.load.next();
                }
                return self.weather_task();
            }
            Message::Grow => {
                let goal = self.drop_goal();
                let step = (goal - self.drop_wide) * 0.24;
                self.drop_wide = if (goal - self.drop_wide).abs() < 1.5 { goal } else { self.drop_wide + step };
                if let Some(id) = self.drop {
                    let size = (Some(self.drop_wide as u32), Some(FACE as u32));
                    return cosmic::iced::platform_specific::shell::commands::layer_surface::set_size(id, size.0, size.1);
                }
            }
            Message::Weather(weather) => {
                if weather.is_none() {
                    // no network yet: try again in a minute
                    self.weather_at = Instant::now().checked_sub(Duration::from_secs(1740));
                }
                self.weather = weather.or(self.weather.take());
            }
            Message::Output(event, output) => match event {
                OutputEvent::Created(Some(info)) | OutputEvent::InfoUpdate(info) => {
                    let ours = self.output.as_ref().is_none_or(|old| *old == output);
                    let size = info.logical_size.map(|(w, h)| Size::new(w as f32, h as f32));
                    let same = self.output.is_some() && size.is_none_or(|size| size == self.screen);
                    if !ours || same {
                        return Task::none();
                    }
                    self.output = Some(output);
                    self.screen = size.unwrap_or(self.screen);
                    let build = self.rebuild();
                    let weather = self.weather_task();
                    if std::mem::take(&mut self.open_at_start) {
                        return Task::batch([build, weather, self.update(Message::Menu)]);
                    }
                    return Task::batch([build, weather]);
                }
                OutputEvent::Removed if self.output.as_ref() == Some(&output) => {
                    self.output = None;
                    return self.rebuild();
                }
                _ => {}
            },
            Message::Unfocused(id) => {
                if self.menu.is_some_and(|(menu, _)| menu == id) {
                    return self.close_menu();
                }
            }
            Message::Menu => {
                if self.menu.is_some() {
                    return self.close_menu();
                }
                let opens = match self.shell.opens {
                    opens @ (Opens::Start | Opens::Overview) => opens,
                    _ => Opens::Orbit,
                };
                let task = self.show_menu(opens);
                self.listen();
                return task;
            }
            Message::Close => return self.close_menu(),
            Message::Orbit(touch) => match touch {
                Touch::App(index) => {
                    if let Some(app) = self.apps.get(index) {
                        return self.launch(app.path.clone());
                    }
                }
                Touch::Hit(id) => return self.update(Message::Pick(id)),
                Touch::Type(text) => return self.update(Message::Query(text)),
                Touch::First => return self.update(Message::First),
                Touch::Hub if self.track.is_some() => return self.update(Message::Player("PlayPause")),
                Touch::Hub => {}
                Touch::Close => return self.close_menu(),
            },
            Message::Query(text) => {
                if text.is_empty() {
                    self.hits.clear();
                }
                let grows = self.query.is_empty() != text.is_empty();
                self.query = text.clone();
                self.aside = None;
                self.ask(Ask::Search(text));
                if let Some((id, Opens::Overview)) = self.menu
                    && grows
                {
                    let tall = if self.query.is_empty() { widgets::SEARCH_TALL } else { widgets::FOUND_TALL };
                    return cosmic::iced::platform_specific::shell::commands::layer_surface::set_size(
                        id,
                        Some(widgets::SEARCH_WIDE),
                        Some(tall),
                    );
                }
            }
            Message::First => {
                if let Some(hit) = self.hits.first() {
                    let id = hit.id;
                    return self.update(Message::Pick(id));
                }
            }
            Message::Pick(id) => {
                let window = self.hits.iter().any(|hit| hit.id == id && hit.window);
                self.ask(Ask::Pick(id));
                if window {
                    // the search only says when to close after it has raised the window
                    return cosmic::task::future(async {
                        tokio::time::sleep(Duration::from_millis(120)).await;
                        Message::Close
                    });
                }
            }
            Message::Open(path) => return self.launch(path),
            Message::Go(path, token) => system::open_apart(&path, token),
            Message::Aside(index) => self.aside = if self.aside == index { None } else { index },
            Message::Pin(index) => {
                if let Some(app) = self.apps.get(index) {
                    self.pinned = look::pin(&app.id);
                }
                self.aside = None;
            }
            Message::ToDesktop(index) => {
                if let Some(app) = self.apps.get(index) {
                    look::to_desktop(&app.path);
                }
                self.aside = None;
            }
            Message::Player(what) => {
                if let Some(track) = &self.track {
                    let player = track.player.clone();
                    return cosmic::task::future(async move {
                        player::command(player, what).await;
                        Message::Nothing
                    });
                }
            }
            Message::Volume(steps) => {
                let change = format!("{:.0}%{}", steps.abs().min(5.0) * 4.0, if steps > 0.0 { "+" } else { "-" });
                system::start("wpctl", &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &change]);
            }
            Message::Run(program, arguments) => {
                system::start(program, arguments);
                return self.close_menu();
            }
            Message::Entered(id) if self.drop == Some(id) => self.hovered = true,
            Message::Left(id) if self.drop == Some(id) => self.hovered = false,
            Message::Press(id) => {
                if let Some((_, index)) = self.placed.iter().find(|(placed, _)| *placed == id) {
                    let margin = self.margin(&self.shell.widgets[*index]);
                    self.drag = Some(Drag { id, from: None, start: (margin.left, margin.top) });
                }
            }
            Message::Move(at) => {
                let Some(drag) = &mut self.drag else { return Task::none() };
                // while the button is down the compositor counts from where the widget was at first
                let from = *drag.from.get_or_insert(at);
                let id = drag.id;
                let (x, y) = (drag.start.0 + (at.x - from.x) as i32, drag.start.1 + (at.y - from.y) as i32);
                if let Some((_, index)) = self.placed.iter().find(|(placed, _)| *placed == id) {
                    let index = *index;
                    (self.shell.widgets[index].x, self.shell.widgets[index].y) = (x, y);
                    let margin = self.margin(&self.shell.widgets[index]);
                    (self.shell.widgets[index].x, self.shell.widgets[index].y) = (margin.left, margin.top);
                    return cosmic::iced::platform_specific::shell::commands::layer_surface::set_margin(
                        id, margin.top, margin.right, margin.bottom, margin.left,
                    );
                }
            }
            Message::Release => {
                if self.drag.take().is_some_and(|drag| drag.from.is_some()) {
                    if let Err(err) = self.shell.keep() {
                        eprintln!("widgets: {err}");
                    }
                }
            }
            Message::Entered(_) | Message::Left(_) | Message::Nothing => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        cosmic::widget::space().into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if let Some((menu, opens)) = self.menu
            && menu == id
        {
            return match opens {
                Opens::Orbit => widgets::orbit(self),
                Opens::Overview => widgets::search(self),
                _ => widgets::start(self),
            };
        }
        if self.dash == Some(id) {
            return widgets::dash(self);
        }
        if self.drop == Some(id) {
            return widgets::drop(self);
        }
        match self.placed.iter().find(|(placed, _)| *placed == id) {
            Some((_, index)) => widgets::widget(self, &self.shell.widgets[*index]),
            None => cosmic::widget::space().width(Length::Fixed(1.0)).height(Length::Fixed(1.0)).into(),
        }
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl Desk {
    fn drop_goal(&self) -> f32 {
        if self.hovered { DROP_WIDE } else { FACE }
    }
}

fn heard(event: Event, status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::PlatformSpecific(PlatformSpecific::Wayland(event)) => match event {
            // the compositor asks to close when a window of the overview was chosen
            Wayland::Layer(LayerEvent::Unfocused | LayerEvent::Done, _, id) => Some(Message::Unfocused(id)),
            Wayland::Output(event, output) => Some(Message::Output(event, output)),
            _ => None,
        },
        Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::Escape), .. })
            if status == event::Status::Ignored =>
        {
            Some(Message::Close)
        }
        Event::Mouse(mouse::Event::CursorEntered) => Some(Message::Entered(id)),
        Event::Mouse(mouse::Event::CursorLeft) => Some(Message::Left(id)),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if status == event::Status::Ignored => {
            Some(Message::Press(id))
        }
        _ => None,
    }
}

fn dragged(event: Event, _: event::Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::Move(position)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::Release),
        _ => None,
    }
}

/// Words that `ween menu` and Ween Center send.
fn words() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(8, async |mut out: mpsc::Sender<Message>| {
            let path = socket();
            let _ = std::fs::remove_file(&path);
            let ear = match tokio::net::UnixDatagram::bind(&path) {
                Ok(ear) => ear,
                Err(err) => {
                    eprintln!("{}: {err}", path.display());
                    return;
                }
            };
            let mut word = [0u8; 64];
            while let Ok(long) = ear.recv(&mut word).await {
                let word = String::from_utf8_lossy(&word[..long]).into_owned();
                if out.send(Message::Word(word)).await.is_err() {
                    return;
                }
            }
        })
    })
}
