//! How the start menu, the drop and the widgets look.

use cosmic::{
    Element,
    iced::{Alignment, Background, Border, Color, ContentFit, Length, widget::Canvas, widget::image},
    theme,
    widget::{self, button, container, icon, text, tooltip},
};

use crate::{
    finder::{App, Hit},
    look::{Kind, Widget},
    orbit::{Bars, Dial, Face, Orbit, Ring, short},
    player::Track,
    shell::{Desk, FACE, Message, SEARCH, size_of},
    system,
    text::t,
};

type View<'a> = Element<'a, Message>;

pub const START: u32 = 680;
pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn row(children: Vec<View<'_>>) -> cosmic::iced::widget::Row<'_, Message, cosmic::Theme> {
    widget::row::with_children(children)
}

fn column(children: Vec<View<'_>>) -> cosmic::iced::widget::Column<'_, Message, cosmic::Theme> {
    widget::column::with_children(children)
}

/// A pane that lets the glass of the compositor through, with a breath of colour.
fn pane<'a>(content: impl Into<View<'a>>, radius: f32, breath: Option<Color>) -> View<'a> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::custom(move |theme| {
            let (ink, _, ground) = Desk::colors();
            let ground = match breath {
                Some(color) => Color {
                    r: ground.r + (color.r - ground.r) * 0.22,
                    g: ground.g + (color.g - ground.g) * 0.22,
                    b: ground.b + (color.b - ground.b) * 0.22,
                    a: ground.a,
                },
                None => ground,
            };
            container::Style {
                icon_color: Some(ink),
                text_color: Some(ink),
                background: Some(Background::Color(ground)),
                border: Border { radius: radius.into(), ..Default::default() },
                ..container::Catalog::style(theme, &theme::Container::Transparent)
            }
        }))
        .into()
}

fn sign<'a>(name: &'static str, size: u16, does: Message) -> View<'a> {
    button::custom(icon::from_name(name).size(size).icon())
        .padding(size / 2)
        .class(theme::Button::Icon)
        .on_press(does)
        .into()
}

fn date(now: &jiff::Zoned) -> String {
    let day = DAYS[now.weekday().to_monday_zero_offset() as usize];
    format!("{} {}. · {}", t(MONTHS[now.month() as usize - 1]), now.day(), t(day))
}

fn clock(now: &jiff::Zoned) -> String {
    format!("{}:{:02}", now.hour(), now.minute())
}

// ---------------------------------------------------------------- the Orbit and the drop

pub fn orbit(desk: &Desk) -> View<'_> {
    let (ink, accent, ground) = Desk::colors();
    let orbit = Orbit {
        apps: &desk.apps,
        hits: &desk.hits,
        query: &desk.query,
        track: desk.track.as_ref(),
        time: clock(&desk.now),
        date: date(&desk.now),
        hint: t("Type to search"),
        ground,
        ink,
        accent,
    };
    Element::from(Canvas::new(orbit).width(Length::Fill).height(Length::Fill)).map(Message::Orbit)
}

pub fn drop(desk: &Desk) -> View<'_> {
    let (ink, accent, _) = Desk::colors();
    let track = desk.track.as_ref();
    let face = Face {
        track,
        hours: format!("{:02}", desk.now.hour()),
        minutes: format!("{:02}", desk.now.minute()),
        share: (desk.now.minute() as f32 + 1.0) / 60.0,
        ink,
        accent,
    };
    let face = widget::mouse_area(Canvas::new(face).width(FACE).height(FACE))
        .on_press(Message::Menu)
        .on_scroll(|delta| match delta {
            cosmic::iced::mouse::ScrollDelta::Lines { y, .. } => Message::Volume(y),
            cosmic::iced::mouse::ScrollDelta::Pixels { y, .. } => Message::Volume(y / 20.0),
        });
    let mut all: Vec<View<'_>> = vec![face.into()];
    if desk.drop_wide > FACE + 30.0 {
        let inside: View<'_> = match track {
            Some(track) => row(vec![
                column(vec![
                    text::heading(short(&track.title, 26)).into(),
                    text::caption(short(&track.artist, 30)).into(),
                ])
                .width(Length::Fill)
                .into(),
                controls(track, 16),
                text::heading(clock(&desk.now)).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
            None => {
                let apps = desk.pinned.iter().filter_map(|id| desk.apps.iter().find(|app| app.id == *id));
                let mut list: Vec<View<'_>> = apps
                    .take(6)
                    .map(|app| {
                        button::custom(app.picture.view(36.0))
                            .padding(5)
                            .class(theme::Button::Icon)
                            .on_press(Message::Open(app.path.clone()))
                            .into()
                    })
                    .collect();
                list.push(widget::space::horizontal().into());
                let month: String = t(MONTHS[desk.now.month() as usize - 1]).chars().take(3).collect();
                let day = format!("{month}. {}.", desk.now.day());
                list.push(text::caption(day).into());
                row(list).spacing(4).align_y(Alignment::Center).into()
            }
        };
        all.push(container(inside).padding([0, 26, 0, 8]).width(Length::Fill).center_y(FACE).clip(true).into());
    }
    let breath = track.and_then(|track| track.art.as_ref()).map(|art| art.color);
    pane(row(all).height(FACE), FACE / 2.0, breath)
}

fn controls<'a>(track: &Track, size: u16) -> View<'a> {
    let middle = if track.playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" };
    row(vec![
        sign("media-skip-backward-symbolic", size, Message::Player("Previous")),
        sign(middle, size + 4, Message::Player("PlayPause")),
        sign("media-skip-forward-symbolic", size, Message::Player("Next")),
    ])
    .align_y(Alignment::Center)
    .into()
}

// ---------------------------------------------------------------- the start menu

fn app_tile<'a>(desk: &'a Desk, app: &'a App) -> View<'a> {
    let index = desk.apps.iter().position(|other| other.id == app.id);
    let tile = button::custom(
        column(vec![app.picture.view(44.0), text::caption(short(&app.name, 14)).into()])
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([10, 4])
    .width(Length::Fixed(100.0))
    .class(theme::Button::Icon)
    .on_press(Message::Open(app.path.clone()));
    widget::mouse_area(tile).on_right_press(Message::Aside(index)).into()
}

fn line<'a>(picture: View<'a>, name: String, about: String, does: Message) -> View<'a> {
    button::custom(
        row(vec![
            picture,
            column(if about.is_empty() {
                vec![text::body(name).into()]
            } else {
                vec![text::body(name).into(), text::caption(about).into()]
            })
            .width(Length::Fill)
            .into(),
        ])
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .padding([7, 12])
    .width(Length::Fill)
    .class(theme::Button::Icon)
    .on_press(does)
    .into()
}

fn found(hit: &Hit) -> View<'_> {
    line(hit.picture.view(32.0), short(&hit.name, 60), short(&hit.about, 80), Message::Pick(hit.id))
}

pub fn start(desk: &Desk) -> View<'_> {
    let search = text_input(desk);
    let main: View<'_> = if !desk.query.is_empty() {
        let list: Vec<_> = desk.hits.iter().take(12).map(found).collect();
        widget::scrollable(column(list).spacing(2)).height(Length::Fill).into()
    } else {
        let pinned: Vec<_> =
            desk.pinned.iter().filter_map(|id| desk.apps.iter().find(|app| app.id == *id)).take(12).collect();
        let mut list: Vec<View<'_>> = vec![text::heading(t("Pinned")).into()];
        for apps in pinned.chunks(6) {
            list.push(row(apps.iter().map(|app| app_tile(desk, app)).collect()).spacing(4).into());
        }
        list.push(text::heading(t("All apps")).into());
        for (index, app) in desk.apps.iter().enumerate() {
            let entry = line(app.picture.view(28.0), app.name.clone(), String::new(), Message::Open(app.path.clone()));
            list.push(widget::mouse_area(entry).on_right_press(Message::Aside(Some(index))).into());
            if desk.aside == Some(index) {
                let pinned = desk.pinned.contains(&app.id);
                list.push(
                    row(vec![
                        button::standard(t(if pinned { "Unpin" } else { "Pin" })).on_press(Message::Pin(index)).into(),
                        button::standard(t("Put on the desktop")).on_press(Message::ToDesktop(index)).into(),
                    ])
                    .spacing(8)
                    .padding([2, 54])
                    .into(),
                );
            }
        }
        widget::scrollable(column(list).spacing(4).width(Length::Fill)).height(Length::Fill).into()
    };
    let foot = |name: &'static str, about: &'static str, does: Message| -> View<'_> {
        tooltip(sign(name, 18, does), text::caption(t(about)), tooltip::Position::Top).into()
    };
    let user = std::env::var("USER").unwrap_or_default();
    let footer = row(vec![
        icon::from_name("avatar-default-symbolic").size(20).icon().into(),
        text::heading(user).width(Length::Fill).into(),
        foot("folder-symbolic", "Files", Message::Run("cosmic-files", &[])),
        foot("emblem-system-symbolic", "Settings", Message::Run("cosmic-settings", &[])),
        foot("system-lock-screen-symbolic", "Lock", Message::Run("loginctl", &["lock-session"])),
        foot("system-log-out-symbolic", "Log out", Message::Run("cosmic-osd", &["log-out"])),
        foot("system-reboot-symbolic", "Restart", Message::Run("cosmic-osd", &["restart"])),
        foot("system-shutdown-symbolic", "Shut down", Message::Run("cosmic-osd", &["shutdown"])),
    ])
    .spacing(6)
    .align_y(Alignment::Center);
    pane(
        column(vec![search, main, footer.into()]).spacing(16).padding(22),
        theme::active().cosmic().radius_l()[0],
        None,
    )
}

// ---------------------------------------------------------------- the overview

pub const SEARCH_WIDE: u32 = 560;
pub const SEARCH_TALL: u32 = 64;
pub const FOUND_TALL: u32 = 520;
pub const DASH_TALL: u32 = 84;
const DASH_ICON: f32 = 48.0;
const DASH_STEP: f32 = DASH_ICON + 16.0;

pub fn search(desk: &Desk) -> View<'_> {
    let mut parts = vec![text_input(desk)];
    if !desk.query.is_empty() {
        let list: Vec<_> = desk.hits.iter().take(12).map(found).collect();
        parts.push(widget::scrollable(column(list).spacing(2)).height(Length::Fill).into());
    }
    pane(column(parts).spacing(12).padding(14), theme::active().cosmic().radius_l()[0], None)
}

fn dash_apps(desk: &Desk) -> impl Iterator<Item = &App> {
    let room = (((desk.screen.width - 80.0) / DASH_STEP) as usize).clamp(3, 14) - 1;
    desk.pinned.iter().filter_map(|id| desk.apps.iter().find(|app| app.id == *id)).take(room)
}

pub fn dash_wide(desk: &Desk) -> u32 {
    ((dash_apps(desk).count() + 1) as f32 * DASH_STEP + 24.0) as u32
}

pub fn dash(desk: &Desk) -> View<'_> {
    let tile = |picture: View<'static>, name: String, does: Message| -> View<'static> {
        let button = button::custom(picture).padding(8).class(theme::Button::Icon).on_press(does);
        tooltip(button, text::caption(name), tooltip::Position::Top).into()
    };
    let mut apps: Vec<View<'_>> = dash_apps(desk)
        .map(|app| tile(app.picture.view(DASH_ICON), app.name.clone(), Message::Open(app.path.clone())))
        .collect();
    let all = icon::from_name("com.system76.CosmicAppLibrary").size(DASH_ICON as u16).icon();
    apps.push(tile(all.into(), t("All apps").into(), Message::Run("cosmic-app-library", &[])));
    let row = row(apps).align_y(Alignment::Center);
    pane(container(row).center(Length::Fill), theme::active().cosmic().radius_l()[0], None)
}

fn text_input(desk: &Desk) -> View<'_> {
    widget::text_input::search_input(t("Search apps, files, windows, or type a sum"), &desk.query)
        .id(cosmic::widget::Id::new(SEARCH))
        .always_active()
        .on_input(Message::Query)
        .on_clear(Message::Query(String::new()))
        .on_submit(|_| Message::First)
        .width(Length::Fill)
        .into()
}

// ---------------------------------------------------------------- the widgets

fn cover<'a>(track: &Track, size: f32) -> View<'a> {
    match &track.art {
        Some(art) => image(art.handle.clone())
            .width(size)
            .height(size)
            .content_fit(ContentFit::Cover)
            .border_radius([size * 0.12; 4])
            .into(),
        None => container(icon::from_name("multimedia-audio-player-symbolic").size((size * 0.5) as u16))
            .center_x(size)
            .center_y(size)
            .into(),
    }
}

fn minutes(time: std::time::Duration) -> String {
    format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60)
}

fn music<'a>(track: Option<&Track>, large: bool) -> (View<'a>, Option<Color>) {
    let Some(track) = track else {
        let quiet = column(vec![
            icon::from_name("multimedia-audio-player-symbolic").size(40).icon().into(),
            text::body(t("Nothing is playing")).into(),
        ])
        .spacing(10)
        .align_x(Alignment::Center);
        return (container(quiet).center(Length::Fill).into(), None);
    };
    let (_, accent, _) = Desk::colors();
    let color = track.art.as_ref().map_or(accent, |art| art.color);
    let bar = widget::progress_bar::determinate_linear(track.progress()).width(Length::Fill);
    let bars = Canvas::new(Bars { count: if large { 24 } else { 8 }, on: track.playing, color });
    let words = |title: usize, artist: usize| -> View<'a> {
        column(vec![
            text::title4(short(&track.title, title)).into(),
            text::body(short(&track.artist, artist)).into(),
        ])
        .spacing(2)
        .width(Length::Fill)
        .into()
    };
    let content: View<'a> = if large {
        column(vec![
            cover(track, 288.0),
            words(26, 32),
            row(vec![text::caption(minutes(track.position())).into(), bar.into(), text::caption(minutes(track.length)).into()])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            row(vec![bars.width(Length::Fill).height(26).into(), controls(track, 18)])
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
        ])
        .spacing(10)
        .into()
    } else {
        row(vec![
            cover(track, 96.0),
            column(vec![
                words(20, 24),
                row(vec![controls(track, 14), widget::space::horizontal().into(), bars.width(52).height(24).into()])
                    .align_y(Alignment::Center)
                    .into(),
                bar.into(),
            ])
            .spacing(4)
            .into(),
        ])
        .spacing(16)
        .align_y(Alignment::Center)
        .into()
    };
    (content, Some(color))
}

fn calendar<'a>(now: &jiff::Zoned, large: bool) -> View<'a> {
    let (_, accent, _) = Desk::colors();
    let size = if large { 15.0 } else { 12.0 };
    let cell = move |what: String, lit: bool, quiet: bool| -> View<'a> {
        let label = widget::text(what).size(size);
        container(label)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .class(theme::Container::custom(move |_| container::Style {
                background: lit.then_some(Background::Color(accent)),
                text_color: match (lit, quiet) {
                    (true, _) => Some(Color::BLACK),
                    (_, true) => Some(Color { a: 0.6, ..Desk::colors().0 }),
                    _ => None,
                },
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            }))
            .into()
    };
    let first = now.date().first_of_month();
    let skip = first.weekday().to_monday_zero_offset() as i32;
    let last = now.date().last_of_month().day() as i32;
    let title = format!("{} {}", t(MONTHS[now.month() as usize - 1]), now.year());
    let initials = DAYS.iter().map(|day| cell(t(day).chars().take(2).collect(), false, true)).collect();
    let mut rows: Vec<View<'a>> = vec![text::heading(title).into(), row(initials).height(Length::Fill).into()];
    let mut day = 1 - skip;
    while day <= last {
        let week = (day..day + 7).map(|day| {
            let what = if (1..=last).contains(&day) { day.to_string() } else { String::new() };
            cell(what, day == now.day() as i32, false)
        });
        rows.push(row(week.collect()).height(Length::Fill).into());
        day += 7;
    }
    column(rows).spacing(3).align_x(Alignment::Center).into()
}

fn weather<'a>(desk: &Desk, large: bool) -> View<'a> {
    let Some(weather) = &desk.weather else {
        let what = if desk.shell.city.trim().is_empty() { t("Type your town in Ween Center") } else { t("Looking at the sky…") };
        return container(
            column(vec![icon::from_name("weather-symbolic").size(36).icon().into(), text::caption(what).into()])
                .spacing(8)
                .align_x(Alignment::Center),
        )
        .center(Length::Fill)
        .into();
    };
    let head = row(vec![
        icon::from_name(weather.sky).size(if large { 64 } else { 54 }).icon().into(),
        column(vec![
            widget::text(format!("{:.0}°", weather.now)).size(38).into(),
            text::body(short(&weather.town, 18)).into(),
        ])
        .into(),
    ])
    .spacing(18)
    .align_y(Alignment::Center);
    if !large {
        return container(head).center(Length::Fill).into();
    }
    let days = weather.days.iter().skip(1).take(4).map(|(day, sky, low, high)| {
        column(vec![
            text::caption(t(DAYS[*day]).chars().take(3).collect::<String>()).into(),
            icon::from_name(*sky).size(24).icon().into(),
            text::caption(format!("{low:.0}° / {high:.0}°")).into(),
        ])
        .spacing(4)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    });
    column(vec![head.into(), row(days.collect()).into()]).spacing(14).into()
}

pub fn widget<'a>(desk: &'a Desk, one: &Widget) -> View<'a> {
    let (ink, accent, _) = Desk::colors();
    let (wide, tall) = size_of(one);
    let mut radius = theme::active().cosmic().radius_l()[0];
    let mut breath = None;
    let large = one.large;
    let content: View<'a> = match one.kind {
        Kind::Clock => container(
            column(vec![
                widget::text(clock(&desk.now)).size(if large { 104 } else { 58 }).into(),
                widget::text(date(&desk.now)).size(if large { 20 } else { 14 }).into(),
            ])
            .align_x(Alignment::Center),
        )
        .center(Length::Fill)
        .into(),
        Kind::Dial => {
            radius = wide as f32 / 2.0;
            Canvas::new(Dial { time: desk.now.time(), ink, accent }).width(Length::Fill).height(Length::Fill).into()
        }
        Kind::Calendar => calendar(&desk.now, large),
        Kind::Music => {
            let (view, color) = music(desk.track.as_ref(), large);
            breath = color;
            view
        }
        Kind::Sound => {
            let track = desk.track.as_ref();
            let color = track.and_then(|track| track.art.as_ref()).map_or(accent, |art| art.color);
            let on = track.is_some_and(|track| track.playing);
            Canvas::new(Bars { count: 24, on, color }).width(Length::Fill).height(Length::Fill).into()
        }
        Kind::System => {
            let side = if large { 104.0 } else { 74.0 };
            let ring = |name: &'static str, share: f32| -> View<'a> {
                let ring = Ring { share, label: format!("{:.0}%", share * 100.0), ink, accent };
                column(vec![Canvas::new(ring).width(side).height(side).into(), text::caption(name).into()])
                    .spacing(4)
                    .align_x(Alignment::Center)
                    .into()
            };
            let (used, all) = system::memory();
            let mut rings = vec![ring("CPU", desk.load.processor), ring("RAM", used / all.max(0.1))];
            rings.extend(desk.load.graphics.map(|share| ring("GPU", share)));
            container(row(rings).spacing(if large { 20 } else { 10 })).center(Length::Fill).into()
        }
        Kind::Weather => weather(desk, large),
    };
    let edge = if one.kind == Kind::Dial { 6 } else { 16 };
    container(pane(container(content).padding(edge), radius, breath))
        .width(wide as f32)
        .height(tall as f32)
        .into()
}
