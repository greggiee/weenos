//! Ween Center, and the small commands the rest of the system calls.

mod agenda;
mod applet;
mod finder;
mod install;
mod look;
mod orbit;
mod paint;
#[allow(dead_code)]
mod parts;
mod player;
mod profile;
mod shell;
mod system;
mod text;
mod view;
mod wallpaper;
mod weather;
mod widgets;

use std::{path::PathBuf, process::ExitCode, time::Instant};

use cosmic::{
    Application, ApplicationExt, Core, Element,
    app::{Settings, Task},
    executor,
    iced::{Size, Subscription},
    widget::{icon, nav_bar},
};

use crate::{
    install::{Done, Engine, Found, Installed},
    look::{Glass, Icons, Kind, Layout, Look, Opens, Shell, Widget},
    system::{Card, Update},
    text::t,
    wallpaper::{Live, Own, Sound},
};

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match words[..] {
        [] => window(Page::Home, None, None),
        ["open", file] => {
            let file = file.strip_prefix("file://").unwrap_or(file);
            // a program that was started before starts at once
            if install::trusted(file.as_ref()) && install::start(file.as_ref(), false).is_ok() {
                return ExitCode::SUCCESS;
            }
            window(Page::Apps, Some(file.into()), None)
        }
        ["page", name] => match PAGES.iter().find(|page| page.id() == name) {
            Some(page) => window(*page, None, None),
            None => Err(format!("{name}: no such page")),
        },
        // Ween Store sends everybody here who wants the Epic Games Launcher
        ["epic"] => window(Page::Games, None, None),
        // Original shortcuts from 1.1 always use Proton.
        [verb @ ("run" | "wine"), program] => {
            let engine = if verb == "wine" { Engine::Wine } else { Engine::Proton };
            let result = engine.run(std::path::Path::new(program));
            if let Err(message) = &result {
                system::start("notify-send", &["-a", "Ween OS", "--", t("Windows program failed"), message]);
            }
            result
        }
        ["shell"] => shell::run(false),
        ["menu"] => shell::open_menu(),
        // GameMode says when a game starts and ends
        [word @ ("quiet" | "loud")] => {
            shell::tell(word);
            wallpaper::quiet(word == "quiet").map_err(|err| err.to_string())
        }
        ["shot"] => shot(),
        ["seek", seconds] => seconds.parse().map_err(|_| format!("{seconds}: not a number")).and_then(|seconds| {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            runtime.map_err(|err| err.to_string())?.block_on(player::seek(seconds)).map_err(|err| err.to_string())
        }),
        ["playing"] => {
            system::draw_with(true);
            cosmic::applet::run::<applet::Playing>(()).map_err(|err| err.to_string())
        }
        ["look", id] => match look::LOOKS.iter().find(|look| look.id == id) {
            Some(look) => look::apply_look(look).map_err(|err| err.to_string()),
            None => Err(format!("{id}: no such look")),
        },
        ["layout", id] => match look::LAYOUTS.iter().find(|layout| layout.id == id) {
            Some(layout) => look::apply_layout(layout).map(|()| look::fill_desktop()).map_err(|err| err.to_string()),
            None => Err(format!("{id}: no such layout")),
        },
        ["effects", mode @ ("low" | "restore")] => Glass::reduced(mode == "low").map_err(|err| err.to_string()),
        ["defaults"] => defaults().map_err(|err| err.to_string()),
        ["notify"] => {
            notify();
            Ok(())
        }
        _ => Err("ween [open FILE | page NAME | wine PROGRAM.exe | run GAME.exe | effects low|restore | look NAME | layout NAME | menu | shot | seek SECONDS]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

/// Writes every default, the image build copies them to where COSMIC looks for system settings.
fn defaults() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    look::apply_layout(&look::LAYOUTS[0])?;
    Glass::default().save()?;
    look::apply_look(&look::LOOKS[0])?;
    look::set_cursor(look::CURSORS[0].0, 28)?;
    look::keep_cursor_still()?;
    look::set_apps()?;
    Ok(())
}

/// A picture of the whole screen: into a file, onto the clipboard, and a note about it.
fn shot() -> Result<(), String> {
    let run = |program: &str, arguments: &[&str]| {
        std::process::Command::new(program).args(arguments).output().map_err(|err| format!("{program}: {err}"))
    };
    // the portal would ask for permission the first time, and wait for the answer
    let store = "org.freedesktop.impl.portal.PermissionStore";
    let place = "/org/freedesktop/impl/portal/PermissionStore";
    run("busctl", &["--user", "call", store, place, store, "SetPermission", "sbssas", "screenshot", "true", "screenshot", "", "1", "yes"])?;
    let pictures = run("xdg-user-dir", &["PICTURES"])?;
    let folder = PathBuf::from(String::from_utf8_lossy(&pictures.stdout).trim()).join("Screenshots");
    std::fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
    let taken = run("cosmic-screenshot", &["--interactive=false", "--notify=false", "--save-dir", &folder.to_string_lossy()])?;
    let file = String::from_utf8_lossy(&taken.stdout).trim().to_string();
    let picture = std::fs::File::open(&file).map_err(|err| format!("{file}: {err} {}", String::from_utf8_lossy(&taken.stderr)))?;
    std::process::Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(picture)
        .status()
        .map_err(|err| err.to_string())?;
    let name = file.rsplit('/').next().unwrap_or(&file);
    let answer = run("notify-send", &["-a", "Ween OS", "-i", &file, "-t", "6000", "-A", &format!("open={}", t("Show")), t("Screenshot saved and copied"), name])?;
    if answer.stdout.starts_with(b"open") {
        system::start("xdg-open", &[&file]);
    }
    Ok(())
}

/// Tells about new updates once, however often it is called.
fn notify() {
    let updates = system::updates();
    let mark = updates
        .iter()
        .map(|update| format!("{} {}\n", update.name, update.version))
        .collect::<String>();
    if updates.is_empty() || look::remembered("notified").as_deref() == Some(&mark) {
        return;
    }
    let _ = look::remember("notified", &mark);
    let title = if updates[0].ween {
        t("A new version of Ween OS is here")
    } else {
        t("Updates are waiting")
    };
    let output = std::process::Command::new("notify-send")
        .args(["-a", "Ween OS", "-i", "org.weenos.Center", "-A"])
        .arg(format!("open={}", t("Show")))
        .arg(title)
        .arg(format!("{}: {}", t("Updates"), updates.len()))
        .output();
    if output.is_ok_and(|output| output.stdout.starts_with(b"open")) {
        system::start("ween", &["page", "updates"]);
    }
}

fn window(page: Page, file: Option<PathBuf>, first: Option<Message>) -> Result<(), String> {
    let size = if file.is_some() { Size::new(620., 520.) } else { Size::new(1120., 760.) };
    let settings = Settings::default().size(size).size_limits(
        cosmic::iced::Limits::NONE.min_width(380.).min_height(360.),
    );
    system::draw_with(false);
    cosmic::app::run::<Center>(settings, (page, file, first)).map_err(|err| err.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Looks,
    Wallpaper,
    Layouts,
    Widgets,
    Calendar,
    Glass,
    Motion,
    Cursor,
    Games,
    Apps,
    Drivers,
    Updates,
}

pub const PAGES: [Page; 13] = [
    Page::Home,
    Page::Looks,
    Page::Wallpaper,
    Page::Layouts,
    Page::Widgets,
    Page::Calendar,
    Page::Glass,
    Page::Motion,
    Page::Cursor,
    Page::Games,
    Page::Apps,
    Page::Drivers,
    Page::Updates,
];

impl Page {
    fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Looks => "looks",
            Page::Wallpaper => "wallpaper",
            Page::Layouts => "layouts",
            Page::Widgets => "widgets",
            Page::Calendar => "calendar",
            Page::Glass => "glass",
            Page::Motion => "motion",
            Page::Cursor => "cursor",
            Page::Games => "games",
            Page::Apps => "apps",
            Page::Drivers => "drivers",
            Page::Updates => "updates",
        }
    }

    fn title(self) -> &'static str {
        t(match self {
            Page::Home => "Home",
            Page::Looks => "Themes",
            Page::Wallpaper => "Wallpaper and sound",
            Page::Layouts => "Desktop",
            Page::Widgets => "Widgets",
            Page::Calendar => "Calendar",
            Page::Glass => "Glass and surfaces",
            Page::Motion => "Animations",
            Page::Cursor => "Pointer",
            Page::Games => "Games",
            Page::Apps => "Install files",
            Page::Drivers => "Drivers",
            Page::Updates => "Updates",
        })
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Home => "user-home-symbolic",
            Page::Looks => "preferences-appearance-symbolic",
            Page::Wallpaper => "preferences-desktop-wallpaper-symbolic",
            Page::Layouts => "view-dual-symbolic",
            Page::Widgets => "view-grid-symbolic",
            Page::Calendar => "x-office-calendar-symbolic",
            Page::Glass => "applications-graphics-symbolic",
            Page::Motion => "media-playback-start-symbolic",
            Page::Cursor => "input-mouse-symbolic",
            Page::Games => "applications-games-symbolic",
            Page::Apps => "folder-download-symbolic",
            Page::Drivers => "video-display-symbolic",
            Page::Updates => "software-update-available-symbolic",
        }
    }
}

/// What is being worked on; one thing at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Look,
    Wallpaper,
    Calendar,
    Install,
    Program,
    Windows,
    Effects,
    Epic,
    Eac,
    Photo,
    Update,
    Check,
    Nvidia,
    Firmware,
    UsbBoot,
    Undo,
}

#[derive(Clone, Debug)]
pub enum Message {
    Go(Page),
    Look(usize),
    Dark(bool),
    Layout(usize),
    GnomeDock(bool),
    Minimised(bool),
    Opens(Opens),
    Drop(bool),
    /// A still picture or a folder
    Wall(String),
    /// One of one's own, moving or not
    OwnWall(usize),
    ForgetWall(usize),
    ChooseWall,
    ChooseFolder,
    BringIn(Option<PathBuf>),
    BroughtIn(Result<wallpaper::Own, String>),
    ChooseMusic,
    /// While a slider moves, only shown
    Live(Live),
    KeepLive(Live),
    Icons(Icons),
    Widget(Kind),
    WidgetSize(usize, bool),
    WidgetGone(usize),
    City(String),
    Corner(bool),
    Remind(u32),
    Address(String),
    Connect,
    Connected(String, Option<agenda::Calendar>),
    Disconnect(usize),
    /// Names of the calendars, and what happens next
    Agenda(Vec<String>, Vec<agenda::Entry>),
    Web(&'static str),
    /// Light changes at once, the theme when the slider is let go.
    Glass(Glass),
    GlassTheme,
    ReduceEffects(bool),
    GlassPreset(Glass),
    Cursor(String, u32),
    ChoosePhoto,
    PhotoChosen(Option<PathBuf>),
    ClearPhoto,
    Checked(Vec<(&'static str, bool)>, bool),
    Choose,
    Chosen(Option<PathBuf>),
    Recognised(Result<Found, String>),
    Install,
    Engine(Engine),
    RunOnce,
    /// A Linux program; in a terminal or not
    RunProgram(bool),
    PinWindows,
    Installed(Result<Done, String>),
    Remove(usize),
    Open(PathBuf),
    Start(&'static str, &'static [&'static str]),
    Root(Job, &'static str),
    Epic,
    Finished(Job, Result<(), String>),
    Dismiss,
    Tick,
}

pub struct Center {
    core: Core,
    nav: nav_bar::Model,
    pub page: Page,
    /// Opened for one file, without the rest of the Center.
    pub single: bool,
    pub look: String,
    pub dark: bool,
    pub layout: String,
    pub photo: Option<cosmic::widget::image::Handle>,
    pub checks: Vec<(&'static str, bool)>,
    pub eac_active: bool,
    pub shell: Shell,
    pub live: Live,
    pub wall: Option<String>,
    pub walls: Vec<(Own, cosmic::widget::image::Handle)>,
    /// The secret address that is being typed in
    pub address: String,
    pub calendars: Vec<String>,
    pub calendar_names: Vec<String>,
    pub agenda: Vec<agenda::Entry>,
    pub icons: Icons,
    pub glass: Glass,
    pub can_restore: bool,
    pub cursor: (String, u32),
    pub found: Option<Found>,
    pub engine: Engine,
    pub done: Option<Done>,
    pub installed: Vec<Installed>,
    pub cards: Vec<Card>,
    pub updates: Vec<Update>,
    pub job: Option<Job>,
    pub note: Option<(bool, String)>,
    pub started: Instant,
    pub now: Instant,
}

fn own_walls() -> Vec<(Own, cosmic::widget::image::Handle)> {
    let thumb = |own: Own| {
        let picture = cosmic::widget::image::Handle::from_path(own.folder.join("thumb.jpg"));
        (own, picture)
    };
    wallpaper::all().into_iter().map(thumb).collect()
}

fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    message: impl Fn(T) -> Message + Send + 'static,
) -> Task<Message> {
    cosmic::task::future(async move {
        match tokio::task::spawn_blocking(work).await {
            Ok(value) => message(value),
            Err(_) => Message::Dismiss,
        }
    })
}

impl Center {
    fn failed(&mut self, err: impl ToString) {
        self.note = Some((false, err.to_string()));
    }

    fn keep<T, E: ToString>(&mut self, result: Result<T, E>) {
        if let Err(err) = result {
            self.failed(err);
        }
    }

    /// The desktop itself may have moved a widget since, so places come from the file.
    fn save_shell(&mut self) {
        let saved = Shell::load().widgets;
        for widget in &mut self.shell.widgets {
            if let Some(old) = saved.iter().find(|old| old.kind == widget.kind) {
                (widget.x, widget.y) = (old.x, old.y);
            }
        }
        let result = self.shell.save();
        self.keep(result);
    }

    /// The player reads its settings by itself, it only has to be there.
    fn save_live(&mut self) {
        let result = self.live.save();
        self.keep(result);
        system::start("systemctl", &["--user", "start", "ween-wallpaper.service"]);
    }

    fn hang(&mut self, path: &str, film: Option<PathBuf>) {
        // the still picture first, the player shows a film only above its own
        let result = look::set_wallpaper(path);
        self.keep(result);
        self.wall = Some(path.into());
        self.live.film = film;
        self.save_live();
    }

    fn work(&mut self, job: Job, work: impl FnOnce() -> Result<(), String> + Send + 'static) -> Task<Message> {
        self.job = Some(job);
        self.note = None;
        in_background(work, move |result| Message::Finished(job, result))
    }

    fn check_game(&self) -> Task<Message> {
        if self.single || !matches!(self.page, Page::Home | Page::Games) {
            return Task::none();
        }
        in_background(|| (system::anticheat(), system::eac_active()), |(checks, active)| Message::Checked(checks, active))
    }

    fn read_agenda(&self) -> Task<Message> {
        if self.page != Page::Calendar || self.calendars.is_empty() {
            return Task::none();
        }
        let calendars = self.calendars.clone();
        cosmic::task::future(async move {
            let all = futures_util::future::join_all(calendars.into_iter().map(agenda::fetch)).await;
            let all: Vec<_> = all.into_iter().map(Option::unwrap_or_default).collect();
            let now = jiff::Zoned::now();
            let to = now.checked_add(jiff::Span::new().days(35)).unwrap_or_else(|_| now.clone());
            let names = all.iter().map(|calendar| calendar.name.clone()).collect();
            Message::Agenda(names, agenda::between(&all, &now, &to))
        })
    }

    fn save_calendars(&mut self) {
        let result = agenda::keep(&self.calendars);
        self.keep(result);
        shell::tell("reload");
    }

    fn name_window(&mut self) -> Task<Message> {
        let title = self.page.title().to_string();
        match self.core.main_window_id() {
            Some(id) => self.set_window_title(title, id),
            None => Task::none(),
        }
    }

    fn recognise(&mut self, file: PathBuf) -> Task<Message> {
        if let Some(found) = self.found.take() {
            install::forget(&found);
        }
        self.done = None;
        self.job = Some(Job::Install);
        in_background(move || install::recognise(&file), Message::Recognised)
    }
}

impl Application for Center {
    type Executor = executor::Default;
    type Flags = (Page, Option<PathBuf>, Option<Message>);
    type Message = Message;
    const APP_ID: &'static str = "org.weenos.Center";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, (page, file, first): Self::Flags) -> (Self, Task<Message>) {
        let mut nav = nav_bar::Model::default();
        for entry in PAGES {
            nav.insert()
                .text(entry.title())
                .icon(icon::from_name(entry.icon()).size(16).icon())
                .data(entry);
        }
        nav.activate_position(PAGES.iter().position(|entry| *entry == page).unwrap_or(0) as u16);
        let single = file.is_some();
        core.nav_bar_set_toggled(!single);
        let now = Instant::now();
        let mut app = Self {
            core,
            nav,
            page,
            single,
            look: look::remembered("look").unwrap_or_else(|| look::LOOKS[0].id.into()),
            dark: look::is_dark(),
            layout: look::remembered("layout").unwrap_or_else(|| look::LAYOUTS[0].id.into()),
            photo: if single { None } else { profile::preview() },
            checks: Vec::new(),
            eac_active: false,
            shell: Shell::load(),
            live: Live::load(),
            wall: look::wallpaper(),
            walls: if single { Vec::new() } else { own_walls() },
            address: String::new(),
            calendars: agenda::addresses(),
            calendar_names: Vec::new(),
            agenda: Vec::new(),
            icons: Icons::load(),
            glass: Glass::load(),
            can_restore: look::remembered("before-reduced").is_some_and(|s| !s.is_empty()),
            cursor: look::cursor(),
            found: None,
            engine: Engine::Wine,
            done: None,
            installed: install::installed(),
            cards: system::cards(),
            updates: system::updates(),
            job: None,
            note: None,
            started: now,
            now,
        };
        let title = app.name_window();
        let first = match (file, first) {
            (Some(file), _) => app.recognise(file),
            (None, Some(message)) => app.update(message),
            (None, None) => Task::none(),
        };
        let tasks = Task::batch([title, first, app.check_game(), app.read_agenda()]);
        (app, tasks)
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        (!self.single).then_some(&self.nav)
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Message> {
        self.nav.activate(id);
        match self.nav.active_data::<Page>() {
            Some(page) => self.update(Message::Go(*page)),
            None => Task::none(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.page == Page::Motion {
            cosmic::iced::time::every(std::time::Duration::from_millis(16)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Go(page) => {
                self.page = page;
                self.nav.activate_position(PAGES.iter().position(|entry| *entry == page).unwrap_or(0) as u16);
                match page {
                    // the desktop itself may have moved a widget
                    Page::Layouts | Page::Widgets => self.shell = Shell::load(),
                    Page::Updates => self.updates = system::updates(),
                    Page::Wallpaper => (self.live, self.wall) = (Live::load(), look::wallpaper()),
                    Page::Apps | Page::Games => self.installed = install::installed(),
                    _ => {}
                }
                return Task::batch([self.name_window(), self.check_game(), self.read_agenda()]);
            }
            Message::Look(index) => {
                let chosen: &'static Look = &look::LOOKS[index];
                self.look = chosen.id.into();
                self.dark = chosen.dark;
                return self.work(Job::Look, || look::apply_look(chosen).map_err(|err| err.to_string()));
            }
            Message::Dark(dark) => {
                self.dark = dark;
                self.keep(look::set_dark(dark));
            }
            Message::GnomeDock(enabled) => self.keep(look::set_gnome_dock(enabled)),
            Message::Minimised(apart) => self.keep(look::set_minimised_apart(apart)),
            Message::Layout(index) => {
                let chosen: &'static Layout = &look::LAYOUTS[index];
                self.layout = chosen.id.into();
                self.keep(look::apply_layout(chosen));
                look::fill_desktop();
                self.shell = Shell::load();
                self.icons = Icons::load();
            }
            Message::Opens(opens) => {
                self.shell.opens = opens;
                self.save_shell();
            }
            Message::Drop(drop) => {
                self.shell.drop = drop;
                self.save_shell();
            }
            Message::Wall(path) => self.hang(&path, None),
            Message::OwnWall(index) => {
                if let Some((own, _)) = self.walls.get(index).cloned() {
                    self.hang(&own.still.to_string_lossy(), own.film);
                }
            }
            Message::ForgetWall(index) => {
                if index < self.walls.len() {
                    let (own, _) = self.walls.remove(index);
                    if self.wall.as_deref() == own.still.to_str() {
                        self.hang(&format!("{}/{}.jpg", look::WALLPAPERS, look::LOOKS[0].id), None);
                    }
                    self.keep(wallpaper::forget(&own));
                }
            }
            Message::ChooseWall => {
                return cosmic::task::future(async {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new().title(t("Choose a picture, video or GIF"));
                    let file = dialog.open_file().await.ok();
                    Message::BringIn(file.and_then(|file| file.url().to_file_path().ok()))
                });
            }
            Message::ChooseFolder => {
                return cosmic::task::future(async {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new().title(t("Choose a folder of pictures"));
                    let folder = dialog.open_folder().await.ok().and_then(|folder| folder.url().to_file_path().ok());
                    folder.map_or(Message::Dismiss, |folder| Message::Wall(folder.to_string_lossy().into_owned()))
                });
            }
            Message::BringIn(file) => {
                if let Some(file) = file.filter(|_| self.job.is_none()) {
                    (self.job, self.note) = (Some(Job::Wallpaper), None);
                    let rate = self.live.rate;
                    return in_background(move || wallpaper::bring_in(&file, rate), Message::BroughtIn);
                }
            }
            Message::BroughtIn(result) => {
                self.job = None;
                match result {
                    Ok(own) => {
                        self.walls = own_walls();
                        self.hang(&own.still.to_string_lossy(), own.film);
                    }
                    Err(err) => self.failed(err),
                }
            }
            Message::ChooseMusic => {
                let live = self.live.clone();
                return cosmic::task::future(async move {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new().title(t("Choose music"));
                    let files = dialog.open_files().await.ok();
                    let files = files.iter().flat_map(|files| files.urls()).filter_map(|url| url.to_file_path().ok());
                    let music: Vec<PathBuf> = files.collect();
                    if music.is_empty() { Message::Dismiss } else { Message::KeepLive(Live { music, sound: Sound::Music, ..live }) }
                });
            }
            Message::Live(live) => self.live = live,
            Message::KeepLive(live) => {
                let still = (self.live.fit, self.live.every) != (live.fit, live.every);
                self.live = live;
                self.save_live();
                if let Some(wall) = self.wall.clone().filter(|_| still) {
                    self.keep(look::set_wallpaper(&wall));
                }
            }
            Message::Icons(icons) => {
                self.icons = icons;
                self.keep(icons.save());
            }
            Message::Widget(kind) => {
                // they line up along the right side, where no icons are
                let below = self.shell.widgets.iter().map(|one| one.y + shell::size_of(one).1 as i32 + 14);
                let y = below.max().filter(|y| *y < 760).unwrap_or(56);
                self.shell.widgets.push(Widget { kind, x: 9000, y, large: false });
                self.save_shell();
            }
            Message::WidgetSize(index, large) => {
                if let Some(widget) = self.shell.widgets.get_mut(index) {
                    widget.large = large;
                    self.save_shell();
                }
            }
            Message::WidgetGone(index) => {
                if index < self.shell.widgets.len() {
                    self.shell.widgets.remove(index);
                    self.save_shell();
                }
            }
            Message::City(city) => {
                self.shell.city = city;
                self.save_shell();
            }
            Message::Corner(corner) => {
                self.shell.corner = corner;
                self.save_shell();
            }
            Message::Remind(minutes) => {
                self.shell.remind = minutes;
                self.save_shell();
            }
            Message::Address(address) => self.address = address,
            Message::Connect => {
                let Some(address) = agenda::tidy(&self.address).filter(|_| self.job.is_none()) else {
                    self.failed(t("This is not the address of a calendar."));
                    return Task::none();
                };
                (self.job, self.note) = (Some(Job::Calendar), None);
                return cosmic::task::future(async move {
                    let calendar = agenda::fetch(address.clone()).await;
                    Message::Connected(address, calendar)
                });
            }
            Message::Connected(address, calendar) => {
                self.job = None;
                if calendar.is_none() {
                    self.failed(t("No calendar answers at this address. Is it the secret one, in iCal format?"));
                    return Task::none();
                }
                self.address.clear();
                if !self.calendars.contains(&address) {
                    self.calendars.push(address);
                    self.save_calendars();
                }
                return self.read_agenda();
            }
            Message::Disconnect(index) => {
                if index < self.calendars.len() {
                    self.calendars.remove(index);
                    (self.calendar_names, self.agenda) = (Vec::new(), Vec::new());
                    self.save_calendars();
                    return self.read_agenda();
                }
            }
            Message::Agenda(names, entries) => (self.calendar_names, self.agenda) = (names, entries),
            Message::Web(address) => system::start("xdg-open", &[address]),
            Message::Glass(glass) => {
                let theme = (self.glass.blur, self.glass.clear) != (glass.blur, glass.clear);
                self.glass = glass;
                if !theme {
                    self.keep(glass.save());
                }
            }
            Message::GlassPreset(glass) => {
                self.glass = glass;
                return self.update(Message::GlassTheme);
            }
            Message::ReduceEffects(on) => {
                return self.work(Job::Effects, move || Glass::reduced(on).map_err(|e| e.to_string()));
            }
            Message::GlassTheme => {
                let glass = self.glass;
                return self.work(Job::Look, move || {
                    glass.save().and_then(|_| glass.save_theme()).map_err(|err| err.to_string())
                });
            }
            Message::Cursor(name, size) => {
                self.keep(look::set_cursor(&name, size));
                self.cursor = (name, size);
            }
            Message::Checked(checks, active) => {
                self.checks = checks;
                self.eac_active = active;
            }
            Message::ChoosePhoto => {
                return cosmic::task::future(async {
                    let file = cosmic::dialog::file_chooser::open::Dialog::new()
                        .title(t("Choose a profile picture")).open_file().await.ok();
                    Message::PhotoChosen(file.and_then(|file| file.url().to_file_path().ok()))
                });
            }
            Message::PhotoChosen(Some(path)) if self.job.is_none() => {
                return self.work(Job::Photo, move || profile::set(Some(path)).map_err(|e| e.to_string()));
            }
            Message::ClearPhoto if self.job.is_none() => {
                return self.work(Job::Photo, || profile::set(None).map_err(|e| e.to_string()));
            }
            Message::PhotoChosen(_) | Message::ClearPhoto => {}
            Message::Choose => {
                return cosmic::task::future(async {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new()
                        .title(t("Choose a downloaded file"));
                    let file = dialog.open_file().await.ok();
                    Message::Chosen(file.and_then(|file| file.url().to_file_path().ok()))
                });
            }
            Message::Chosen(file) => {
                if let Some(file) = file.filter(|_| self.job.is_none()) {
                    let page = self.update(Message::Go(Page::Apps));
                    return Task::batch([page, self.recognise(file)]);
                }
            }
            Message::Recognised(result) => {
                self.job = None;
                match result {
                    Ok(found) => self.found = Some(found),
                    Err(err) => self.failed(err),
                }
            }
            Message::Engine(engine) => {
                if self.job.is_none() {
                    self.engine = engine;
                }
            }
            Message::RunOnce => {
                if let Some(found) = self.found.as_ref().filter(|f| f.direct_exe() && self.job.is_none()) {
                    let file = found.file.clone();
                    let engine = self.engine;
                    return self.work(Job::Windows, move || engine.run(&file));
                }
            }
            Message::RunProgram(terminal) => {
                if let Some(found) = self.found.as_ref().filter(|_| self.job.is_none()) {
                    let file = found.file.clone();
                    return self.work(Job::Program, move || install::start(&file, terminal));
                }
            }
            Message::Install | Message::PinWindows => {
                if let Some(found) = self.found.clone().filter(|_| self.job.is_none()) {
                    let pin = matches!(message, Message::PinWindows);
                    let engine = self.engine;
                    self.job = Some(Job::Install);
                    self.note = None;
                    return in_background(move || {
                        if pin { install::pin_windows(&found, engine) }
                        else { install::install_with(&found, engine) }
                    }, Message::Installed);
                }
            }
            Message::Installed(result) => {
                self.job = None;
                match result {
                    Ok(done) => {
                        self.found = None;
                        self.done = Some(done);
                        self.installed = install::installed();
                    }
                    Err(err) => self.failed(err),
                }
            }
            Message::Remove(index) => {
                if let Some(app) = self.installed.get(index) {
                    let result = install::remove(app);
                    self.keep(result);
                    self.installed = install::installed();
                }
            }
            Message::Open(path) => system::open(&path),
            Message::Start(program, arguments) => system::start(program, arguments),
            Message::Root(job, tool) => {
                self.job = Some(job);
                self.note = None;
                return cosmic::task::future(async move {
                    Message::Finished(job, system::as_root(tool).await)
                });
            }
            Message::Epic => return self.work(Job::Epic, system::install_epic),
            Message::Finished(job, result) => {
                self.job = None;
                if job == Job::Effects {
                    self.glass = Glass::load();
                    self.can_restore = look::remembered("before-reduced").is_some_and(|s| !s.is_empty());
                }
                match (job, result) {
                    (_, Err(err)) => self.failed(err),
                    (Job::Update | Job::Nvidia | Job::UsbBoot | Job::Undo, Ok(())) => {
                        self.updates = system::updates();
                        self.note = Some((true, t("Done. A restart finishes it.").into()));
                    }
                    (Job::Photo, Ok(())) => {
                        self.photo = profile::preview();
                        self.note = Some((true, t("Done.").into()));
                    }
                    (Job::Eac, Ok(())) => {
                        self.note = Some((true, t("Restart Epic Games Launcher, then start Fortnite.").into()));
                        return self.check_game();
                    }
                    (Job::Check, Ok(())) => self.updates = system::updates(),
                    (Job::Epic, Ok(())) => self.installed = install::installed(),
                    (Job::Firmware, Ok(())) => self.note = Some((true, t("Done.").into())),
                    // nothing is left to do in a window that was opened for it
                    (Job::Program, Ok(())) if self.single => return cosmic::iced::exit(),
                    (Job::Program, Ok(())) => {}
                    (Job::Look, Ok(())) => (self.live, self.wall) = (Live::load(), look::wallpaper()),
                    (Job::Wallpaper | Job::Calendar | Job::Install | Job::Windows | Job::Effects, Ok(())) => {}
                }
            }
            Message::Dismiss => {
                self.note = None;
            }
            Message::Tick => self.now = Instant::now(),
        }
        Task::none()
    }

    fn on_app_exit(&mut self) -> Option<Message> {
        if let Some(found) = self.found.take() {
            install::forget(&found);
        }
        None
    }

    fn view(&self) -> Element<'_, Message> {
        view::page(self)
    }
}

#[cfg(test)]
mod tests {
    use crate::{look, system, text, widgets};

    #[test]
    fn every_used_text_is_translated() {
        let sources = [
            include_str!("main.rs"),
            include_str!("install.rs"),
            include_str!("view.rs"),
            include_str!("widgets.rs"),
            include_str!("applet.rs"),
        ];
        let layouts = look::LAYOUTS.iter().map(|layout| layout.about);
        let checks = system::anticheat().into_iter().map(|(name, _)| name);
        let names = look::EFFECTS.iter().map(|effect| effect.1);
        let glasses = look::GLASSES.iter().map(|glass| glass.0);
        let habits = look::OPENS.iter().map(|(_, name)| *name);
        let kinds = look::KINDS.iter().map(|(_, name)| *name);
        let dates = widgets::MONTHS.into_iter().chain(widgets::DAYS);
        let choices = [
            "Fill", "Whole", "Stretch", "5 minutes", "10 minutes", "30 minutes", "1 hour", "1 day", "Never", "Silence",
            "Behind full windows", "Behind any window", "Sound of the film", "My music", "Settings of Google Calendar",
            "New event in Google Calendar", "Connect your calendar in Ween Center", "Nothing in the next weeks",
        ];
        let moods = look::MOODS.iter().map(|mood| mood.0);
        let more = habits.chain(kinds).chain(dates).chain(choices).chain(moods);
        text::check(&sources, layouts.chain(checks).chain(names).chain(glasses).chain(more));
    }
}
