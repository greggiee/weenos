//! Ween Center, and the small commands the rest of the system calls.

mod applet;
mod finder;
mod install;
mod look;
mod orbit;
mod paint;
#[allow(dead_code)]
mod parts;
mod player;
mod shell;
mod system;
mod text;
mod view;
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
    install::{Done, Found, Installed},
    look::{Glass, Icons, Kind, Layout, Look, Opens, Shell, Widget},
    system::{Card, Update},
    text::t,
};

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match words[..] {
        [] => window(Page::Home, None),
        ["open", file] => {
            let file = file.strip_prefix("file://").unwrap_or(file);
            window(Page::Apps, Some(file.into()))
        }
        ["page", name] => match PAGES.iter().find(|page| page.id() == name) {
            Some(page) => window(*page, None),
            None => Err(format!("{name}: no such page")),
        },
        ["run", program] => {
            let program = PathBuf::from(program);
            let folder = program.parent().map(PathBuf::from);
            let status = install::proton(&program, folder.as_deref()).status();
            status.map(drop).map_err(|err| err.to_string())
        }
        ["shell"] => shell::run(false),
        ["menu"] => shell::open_menu(),
        // GameMode says when a game starts and ends
        [word @ ("quiet" | "loud")] => {
            shell::tell(word);
            Ok(())
        }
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
        ["defaults"] => defaults().map_err(|err| err.to_string()),
        ["notify"] => {
            notify();
            Ok(())
        }
        _ => Err("ween [open FILE | page NAME | run PROGRAM.exe | look NAME | layout NAME | menu]".into()),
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
    look::set_apps()?;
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

fn window(page: Page, file: Option<PathBuf>) -> Result<(), String> {
    let size = if file.is_some() { Size::new(620., 520.) } else { Size::new(1120., 760.) };
    let settings = Settings::default().size(size).size_limits(
        cosmic::iced::Limits::NONE.min_width(380.).min_height(360.),
    );
    system::draw_with(false);
    cosmic::app::run::<Center>(settings, (page, file)).map_err(|err| err.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Looks,
    Layouts,
    Widgets,
    Glass,
    Motion,
    Cursor,
    Games,
    Apps,
    Drivers,
    Updates,
}

pub const PAGES: [Page; 11] = [
    Page::Home,
    Page::Looks,
    Page::Layouts,
    Page::Widgets,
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
            Page::Layouts => "layouts",
            Page::Widgets => "widgets",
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
            Page::Layouts => "Desktop",
            Page::Widgets => "Widgets",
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
            Page::Looks => "preferences-desktop-wallpaper-symbolic",
            Page::Layouts => "view-dual-symbolic",
            Page::Widgets => "view-grid-symbolic",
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
    Install,
    Epic,
    Update,
    Check,
    Nvidia,
    Firmware,
    Undo,
}

#[derive(Clone, Debug)]
pub enum Message {
    Go(Page),
    Look(usize),
    Dark(bool),
    Layout(usize),
    Opens(Opens),
    Drop(bool),
    Icons(Icons),
    Widget(Kind),
    WidgetSize(usize, bool),
    WidgetGone(usize),
    City(String),
    /// Light changes at once, the theme when the slider is let go.
    Glass(Glass),
    GlassTheme,
    GlassPreset(Glass),
    Cursor(String, u32),
    Choose,
    Chosen(Option<PathBuf>),
    Recognised(Result<Found, String>),
    Install,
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
    pub shell: Shell,
    pub icons: Icons,
    pub glass: Glass,
    pub cursor: (String, u32),
    pub found: Option<Found>,
    pub done: Option<Done>,
    pub installed: Vec<Installed>,
    pub cards: Vec<Card>,
    pub updates: Vec<Update>,
    pub job: Option<Job>,
    pub note: Option<(bool, String)>,
    pub started: Instant,
    pub now: Instant,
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

    fn work(&mut self, job: Job, work: impl FnOnce() -> Result<(), String> + Send + 'static) -> Task<Message> {
        self.job = Some(job);
        self.note = None;
        in_background(work, move |result| Message::Finished(job, result))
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
    type Flags = (Page, Option<PathBuf>);
    type Message = Message;
    const APP_ID: &'static str = "org.weenos.Center";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, (page, file): Self::Flags) -> (Self, Task<Message>) {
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
            shell: Shell::load(),
            icons: Icons::load(),
            glass: Glass::load(),
            cursor: look::cursor(),
            found: None,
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
        let first = file.map_or_else(Task::none, |file| app.recognise(file));
        (app, Task::batch([title, first]))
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
                    Page::Apps | Page::Games => self.installed = install::installed(),
                    _ => {}
                }
                return self.name_window();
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
            Message::Choose => {
                return cosmic::task::future(async {
                    let dialog = cosmic::dialog::file_chooser::open::Dialog::new()
                        .title(t("Choose a downloaded file"));
                    let file = dialog.open_file().await.ok();
                    Message::Chosen(file.and_then(|file| file.url().to_file_path().ok()))
                });
            }
            Message::Chosen(file) => {
                if let Some(file) = file {
                    return self.recognise(file);
                }
            }
            Message::Recognised(result) => {
                self.job = None;
                match result {
                    Ok(found) => self.found = Some(found),
                    Err(err) => self.failed(err),
                }
            }
            Message::Install => {
                if let Some(found) = self.found.clone() {
                    self.job = Some(Job::Install);
                    self.note = None;
                    return in_background(move || install::install(&found), Message::Installed);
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
                match (job, result) {
                    (_, Err(err)) => self.failed(err),
                    (Job::Update | Job::Nvidia | Job::Undo, Ok(())) => {
                        self.updates = system::updates();
                        self.note = Some((true, t("Done. A restart finishes it.").into()));
                    }
                    (Job::Check, Ok(())) => self.updates = system::updates(),
                    (Job::Epic, Ok(())) => self.installed = install::installed(),
                    (Job::Firmware, Ok(())) => self.note = Some((true, t("Done.").into())),
                    (Job::Look | Job::Install, Ok(())) => {}
                }
            }
            Message::Dismiss => {
                self.job = None;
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
        let more = habits.chain(kinds).chain(dates);
        text::check(&sources, layouts.chain(checks).chain(names).chain(glasses).chain(more));
    }
}
