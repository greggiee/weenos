//! What the window shows.

use std::{borrow::Cow, time::Instant};

use cosmic::{
    Element, Theme,
    iced::{
        Alignment, Border, Color, ContentFit, Length,
        widget::{canvas::Canvas, stack},
    },
    theme,
    widget::{self, button, icon, image, settings, text},
};

use crate::{
    Drawer, Message, Side, Start, Studio, edit,
    engine::on_graphics_card,
    output::Status,
    parts::{card, tile, tiles, title, wide},
    project::{Change, Codec, Effects, From, Hears, Item, Kind, Project, Quality, Scene, Service, Sound, Source, Target},
    scene_name,
    stage::{Meter, Plan, Stage},
    take_out,
    text::t,
};

type View<'a> = Element<'a, Message>;

const COLORS: [[u8; 3]; 12] = [
    [255, 255, 255],
    [20, 20, 24],
    [239, 68, 68],
    [249, 115, 22],
    [250, 204, 21],
    [34, 197, 94],
    [0, 177, 64],
    [45, 212, 191],
    [59, 130, 246],
    [30, 27, 75],
    [139, 92, 246],
    [236, 72, 153],
];

fn sign<'a>(name: &'static str, size: u16) -> View<'a> {
    icon::from_name(name).size(size).into()
}

/// A small button with only a picture, and words for whoever rests on it.
fn small<'a>(name: &'static str, about: &'static str, message: Option<Message>) -> View<'a> {
    let button = button::icon(icon::from_name(name).size(16)).on_press_maybe(message);
    widget::tooltip(button, text::caption(about), widget::tooltip::Position::Bottom).into()
}

fn kind_icon(kind: &Kind) -> &'static str {
    match kind {
        Kind::Screen { .. } => "video-display-symbolic",
        Kind::Camera { .. } => "camera-web-symbolic",
        Kind::Image { .. } => "image-x-generic-symbolic",
        Kind::Media { .. } => "video-x-generic-symbolic",
        Kind::Text { .. } => "insert-text-symbolic",
        Kind::Color { .. } => "applications-graphics-symbolic",
        Kind::Chat => "chat-symbolic",
    }
}

fn kind_name(kind: &Kind) -> &'static str {
    t(match kind {
        Kind::Screen { .. } => "Screen or window",
        Kind::Camera { .. } => "Camera",
        Kind::Image { .. } => "Picture",
        Kind::Media { .. } => "Video or music",
        Kind::Text { .. } => "Text",
        Kind::Color { .. } => "Colour",
        Kind::Chat => "Chat",
    })
}

fn source_name(source: &Source) -> String {
    let file = |path: &std::path::Path| path.file_name().map(|name| name.to_string_lossy().into_owned());
    match &source.kind {
        _ if !source.name.is_empty() => source.name.clone(),
        Kind::Text { text, .. } if !text.trim().is_empty() => text.lines().next().unwrap_or_default().chars().take(24).collect(),
        Kind::Image { path } | Kind::Media { path, .. } => file(path).unwrap_or_default(),
        kind => kind_name(kind).into(),
    }
}

fn sound_name(sound: &Sound) -> String {
    match &sound.from {
        _ if !sound.name.is_empty() => sound.name.clone(),
        From::Desktop => t("Sound of the computer").into(),
        From::Microphone(_) => t("Microphone").into(),
        From::Windows => t("Sound of the recorded window").into(),
        From::Program(name) => name.clone(),
    }
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

// ---------------------------------------------------------------- the window

pub fn header(app: &Studio) -> Vec<View<'_>> {
    let settings = &app.project.settings;
    let (undo, redo) = app.can_undo();
    let panel = |name: &'static str, about: &'static str, on: bool, change: fn(&mut Project)| {
        let button = tile(sign(name, 16), on, edit("panel", change));
        widget::tooltip(button, text::caption(about), widget::tooltip::Position::Bottom).into()
    };
    vec![
        small("edit-undo-symbolic", t("Undo"), undo.then_some(Message::Undo)),
        small("edit-redo-symbolic", t("Redo"), redo.then_some(Message::Redo)),
        panel("view-paged-symbolic", t("Scenes"), settings.show_scenes, |project| {
            project.settings.show_scenes ^= true;
        }),
        panel("audio-volume-high-symbolic", t("Sounds"), settings.show_sounds, |project| {
            project.settings.show_sounds ^= true;
        }),
        panel("view-list-symbolic", t("Sources and chat"), settings.show_side, |project| {
            project.settings.show_side ^= true;
        }),
        small("network-wireless-symbolic", t("Streaming"), Some(Message::Drawer(Some(Drawer::Stream)))),
        small("emblem-system-symbolic", t("Settings"), Some(Message::Drawer(Some(Drawer::Settings)))),
    ]
}

pub fn window(app: &Studio) -> View<'_> {
    let settings = &app.project.settings;
    let mut middle = widget::column::with_capacity(4).spacing(12).width(Length::Fill);
    if let Some(note) = &app.note {
        let name = if note.good { "emblem-ok-symbolic" } else { "dialog-warning-symbolic" };
        // the buttons go below when the window is narrow
        let mut parts: Vec<View<'_>> = vec![widget::container(text::body(note.text.clone())).padding([6, 0]).into()];
        if let Some(file) = &note.file {
            parts.push(button::standard(t("Play")).on_press(Message::Open(file.clone())).into());
            if let Some(folder) = file.parent() {
                parts.push(button::standard(t("Show in folder")).on_press(Message::Open(folder.into())).into());
            }
        }
        let row = widget::row::with_children(vec![
            sign(name, 20),
            widget::flex_row(parts).row_spacing(8).column_spacing(12).width(Length::Fill).into(),
            button::icon(icon::from_name("window-close-symbolic").size(16)).on_press(Message::Dismiss).into(),
        ]);
        middle = middle.push(card(row.spacing(12).align_y(Alignment::Center)));
    }
    middle = middle.push(picture(app));
    if settings.show_sounds {
        middle = middle.push(sounds(app));
    }
    middle = middle.push(controls(app));

    let mut row = widget::row::with_capacity(3).spacing(12).padding([0, 12, 12, 12]);
    if settings.show_scenes {
        row = row.push(scenes(app));
    }
    row = row.push(middle.height(Length::Fill));
    if settings.show_side {
        row = row.push(side(app));
    }
    row.height(Length::Fill).into()
}

fn picture(app: &Studio) -> View<'_> {
    if app.project.scene().items.is_empty() {
        return begin(app);
    }
    let count = app.counting.map(|end| end.saturating_duration_since(Instant::now()).as_secs() + 1);
    let inside: View = match (&app.trouble, &app.picture) {
        (Some(trouble), _) => widget::container(text::body(trouble.clone())).center(Length::Fill).into(),
        (None, None) => widget::container(widget::indeterminate_circular()).center(Length::Fill).into(),
        (None, Some(picture)) => {
            image(picture.handle().clone()).content_fit(ContentFit::Contain).width(Length::Fill).height(Length::Fill).into()
        }
    };
    let stage = Canvas::new(Stage { project: &app.project, selected: app.selected, count });
    stack![inside, stage.width(Length::Fill).height(Length::Fill)].width(Length::Fill).height(Length::Fill).into()
}

/// An empty scene asks what it is for.
fn begin(app: &Studio) -> View<'_> {
    let choice = |name, title: &'static str, about: &'static str, message| {
        tile(
            widget::column::with_children(vec![sign(name, 40), text::heading(title).into(), text::caption(about).into()])
                .spacing(8)
                .width(190),
            false,
            message,
        )
    };
    let mut list = vec![
        choice(
            "video-display-symbolic",
            t("Record the screen"),
            t("The whole screen or one window, with its sound"),
            Message::Start(Start::Screen),
        ),
        choice(
            "camera-web-symbolic",
            t("Screen and camera"),
            t("You in the corner, in a round frame"),
            Message::Start(Start::ScreenAndCamera),
        ),
        choice("user-available-symbolic", t("Only the camera"), t("For talking to people"), Message::Start(Start::Camera)),
        choice(
            "list-add-symbolic",
            t("Something else"),
            t("Pictures, videos, texts, colours and the chat"),
            Message::Drawer(Some(Drawer::Add)),
        ),
    ];
    if app.project.scenes.len() > 1 {
        list.truncate(4);
    }
    let column = widget::column::with_children(vec![
        title(t("What do you want to show?"), t("Everything can be moved, changed and combined later.")),
        tiles(list),
    ])
    .spacing(20)
    .max_width(960);
    widget::scrollable(widget::container(column).padding(24).center_x(Length::Fill)).height(Length::Fill).into()
}

// ---------------------------------------------------------------- scenes

fn scenes(app: &Studio) -> View<'_> {
    let project = &app.project;
    let mut column = widget::column::with_capacity(project.scenes.len() + 2).spacing(10);
    column = column.push(
        widget::row::with_children(vec![
            text::heading(t("Scenes")).width(Length::Fill).into(),
            small("edit-copy-symbolic", t("Copy this scene"), Some(edit("", |project| {
                let copy = Scene { name: String::new(), ..project.scene().clone() };
                project.current += 1;
                project.scenes.insert(project.current, copy);
            }))),
            small("list-add-symbolic", t("New scene"), Some(edit("", |project| {
                project.scenes.push(Scene::default());
                project.current = project.scenes.len() - 1;
            }))),
        ])
        .align_y(Alignment::Center),
    );
    for (index, scene) in project.scenes.iter().enumerate() {
        let plan = Canvas::new(Plan { project, index }).width(Length::Fill).height(84);
        let inside = widget::column::with_children(vec![plan.into(), text::body(scene_name(scene, index)).into()])
            .spacing(6)
            .width(Length::Fill);
        column = column.push(wide(inside, index == project.current, edit("scene", move |project| project.current = index)));
    }
    let current = project.current;
    let name = widget::text_input(scene_name(&Scene::default(), current), project.scene().name.clone())
        .on_input(|name| edit("scene name", move |project| project.scene_mut().name = name.clone()));
    let swap = |to: usize| {
        edit("", move |project| {
            let from = project.current;
            if to < project.scenes.len() {
                project.scenes.swap(from, to);
                project.current = to;
            }
        })
    };
    let more = project.scenes.len() > 1;
    let tools = widget::row::with_children(vec![
        small("go-up-symbolic", t("Move up"), (current > 0).then(|| swap(current.wrapping_sub(1)))),
        small("go-down-symbolic", t("Move down"), (current + 1 < project.scenes.len()).then(|| swap(current + 1))),
        widget::space::horizontal().into(),
        small("edit-delete-symbolic", t("Delete this scene"), more.then(|| {
            edit("", |project| {
                project.scenes.remove(project.current);
                project.current = project.current.min(project.scenes.len() - 1);
            })
        })),
    ]);
    let bottom = widget::column::with_children(vec![name.into(), tools.into()]).spacing(6);
    let list = widget::scrollable(column.padding([0, 10, 0, 0])).height(Length::Fill);
    let whole = widget::column::with_children(vec![list.into(), bottom.into()]).spacing(10);
    widget::container(card(whole)).width(200).into()
}

// ---------------------------------------------------------------- sounds

fn sounds(app: &Studio) -> View<'_> {
    let project = &app.project;
    let media = project.sources.iter().filter(|source| matches!(source.kind, Kind::Media { .. }));
    let strips = project
        .sounds
        .iter()
        .map(|sound| (sound.id, sound_name(sound), sound.volume, sound.muted))
        .chain(media.map(|source| (source.id, source_name(source), source.volume, source.muted)));
    let mut column = widget::column::with_capacity(6).spacing(8);
    for (id, name, volume, muted) in strips {
        let set = move |name, change: std::sync::Arc<dyn Fn(&mut f64, &mut bool) + Send + Sync>| {
            edit(name, move |project| {
                if let Some(sound) = project.sounds.iter_mut().find(|sound| sound.id == id) {
                    change(&mut sound.volume, &mut sound.muted);
                } else if let Some(source) = project.source_mut(id) {
                    change(&mut source.volume, &mut source.muted);
                }
            })
        };
        let lost = app.lost.contains_key(&id);
        let mute = if muted || lost { "audio-volume-muted-symbolic" } else { "audio-volume-high-symbolic" };
        let state: View = if lost {
            text::caption(t("Not connected")).width(Length::Fill).into()
        } else {
            let level = app.loud.get(&id).copied().unwrap_or(0.0);
            Canvas::new(Meter { level, muted }).width(Length::Fill).height(10).into()
        };
        let slider = widget::slider(0.0..=1.5, volume as f32, move |volume| {
            set("volume", std::sync::Arc::new(move |old: &mut f64, _: &mut bool| *old = volume as f64))
        })
        .step(0.01f32)
        .on_release(Message::Settled)
        .width(110);
        column = column.push(
            widget::row::with_children(vec![
                small(mute, t("On or off"), Some(set("", std::sync::Arc::new(|_: &mut f64, muted: &mut bool| *muted ^= true)))),
                text::body(name).width(165).wrapping(cosmic::iced::widget::text::Wrapping::None).into(),
                state,
                slider.into(),
                text::caption(format!("{:.0}%", volume * 100.0)).width(38).into(),
            ])
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }
    let whole = widget::row::with_children(vec![
        widget::container(widget::scrollable(column)).max_height(150).width(Length::Fill).into(),
        small("list-add-symbolic", t("Microphones and programs"), Some(Message::Drawer(Some(Drawer::Sounds)))),
    ])
    .spacing(8);
    card(whole)
}

// ---------------------------------------------------------------- the large buttons

fn large<'a>(name: &'static str, label: String, color: Option<Color>, message: Message) -> View<'a> {
    let inside = widget::row::with_children(vec![sign(name, 20), text::heading(label).into()])
        .spacing(10)
        .align_y(Alignment::Center);
    let style = move |lift: f32| {
        move |_: bool, theme: &Theme| {
            let cosmic = theme.cosmic();
            let ink = if color.is_some() { Color::WHITE } else { Color::from(cosmic.on_bg_color()) };
            let ground = color.unwrap_or(Color { a: 0.10, ..ink });
            let mut style = button::Style::new();
            style.background = Some(Color { a: (ground.a + lift).min(1.0), ..ground }.into());
            style.border_radius = cosmic.corner_radii.radius_xl.into();
            style.border_width = 1.0;
            style.border_color = Color { a: 0.18, ..ink };
            style.text_color = Some(ink);
            style.icon_color = Some(ink);
            style
        }
    };
    button::custom(inside)
        .padding([12, 22])
        .class(theme::Button::Custom {
            active: Box::new(style(0.0)),
            disabled: Box::new(move |theme| style(0.0)(false, theme)),
            hovered: Box::new(style(0.08)),
            pressed: Box::new(style(0.16)),
        })
        .on_press(message)
        .into()
}

fn controls(app: &Studio) -> View<'_> {
    let red = Color { a: 0.88, ..Color::from_rgb8(225, 48, 58) };
    let violet = Color { a: 0.88, ..Color::from_rgb8(124, 58, 237) };
    let mut row = Vec::new();
    let filming = app.seconds();
    row.push(match filming {
        Some(seconds) => large("media-playback-stop-symbolic", clock(seconds), Some(red), Message::Do("record")),
        None => large("media-record-symbolic", t("Record").into(), Some(red), Message::Do("record")),
    });
    if filming.is_some() {
        let (name, label) =
            if app.resting() { ("media-playback-start-symbolic", t("Go on")) } else { ("media-playback-pause-symbolic", t("Pause")) };
        row.push(large(name, label.into(), None, Message::Do("pause")));
    }
    row.push(if app.live.is_empty() {
        large("network-wireless-symbolic", t("Go live").into(), Some(violet), Message::Do("live"))
    } else {
        large("media-playback-stop-symbolic", t("End the stream").into(), Some(violet), Message::Do("live"))
    });
    if app.replay.is_some() {
        let label = format!("{} {} s", t("Save the last"), app.project.settings.replay_seconds);
        row.push(large("document-save-symbolic", label, None, Message::Do("clip")));
        row.push(small("window-close-symbolic", t("Stop keeping the last moments"), Some(Message::Replay(false))));
    } else {
        row.push(large("document-open-recent-symbolic", t("Keep the last moments").into(), None, Message::Replay(true)));
    }
    let mut column = widget::column::with_capacity(2).spacing(8).push(widget::flex_row(row).row_spacing(10).column_spacing(10).align_items(Alignment::Center));
    for live in &app.live {
        let crate::output::Target::Net(id, _) = &live.to else { continue };
        let name = app.project.targets.iter().find(|target| target.id == *id).map_or("", |target| t(target.service.name()));
        let state = match live.status() {
            Status::Starting => t("Connecting…").to_string(),
            Status::Running => format!("{} · {} kbit/s", clock(live.length().as_secs()), app.kbps()),
            Status::Again(number) => format!("{} ({number})", t("The connection was lost, trying again")),
            Status::Failed(err) => err,
        };
        let skipped = live.skipped.load(std::sync::atomic::Ordering::Relaxed);
        let mut line = format!("{name}: {state}");
        if skipped > 0 {
            line += &format!(" · {} {skipped}", t("Pictures left out:"));
        }
        column = column.push(text::caption(line));
    }
    let skipped = app.skipped();
    // a few at the beginning are nothing to worry about
    if skipped > 30 {
        let advice = t("The computer cannot keep up. A smaller picture or fewer pictures per second help.");
        column = column.push(text::caption(format!("{} {skipped}. {advice}", t("Pictures left out:"))));
    } else if app.live.is_empty() {
        // keeps the buttons where they are when a stream begins or ends
        column = column.push(text::caption(" "));
    }
    column.into()
}

// ---------------------------------------------------------------- sources and chat

fn side(app: &Studio) -> View<'_> {
    let tab = |name: &'static str, side: Side| {
        let label = widget::container(text::heading(name)).center_x(Length::Fill);
        wide(label, app.side == side, Message::Side(side))
    };
    let tabs = widget::row::with_children(vec![tab(t("Sources"), Side::Sources), tab(t("Chat"), Side::Chat)]).spacing(8);
    let body = match app.side {
        Side::Sources => sources(app),
        Side::Chat => chat(app),
    };
    let whole = widget::column::with_children(vec![tabs.into(), body]).spacing(12).height(Length::Fill);
    widget::container(card(whole)).width(330).into()
}

fn chat(app: &Studio) -> View<'_> {
    let settings = &app.project.settings;
    let channel = widget::text_input(t("Your Twitch channel"), settings.channel.clone())
        .on_input(|name| edit("channel", move |project| project.settings.channel = name.clone()));
    let mut lines = widget::column::with_capacity(app.lines.len()).spacing(6).padding([0, 10, 0, 0]);
    for line in &app.lines {
        // some names are dark blue or yellow, and have to be read on every theme
        let ground = if theme::active().cosmic().is_dark { 255.0 } else { 0.0 };
        let [r, g, b] = line.color.map(|part| (f32::from(part) * 0.6 + ground * 0.4) as u8);
        lines = lines.push(
            widget::column::with_children(vec![
                text::caption_heading(line.name.clone()).class(theme::Text::Color(Color::from_rgb8(r, g, b))).into(),
                text::body(line.text.clone()).into(),
            ])
            .spacing(1),
        );
    }
    let body: View = if app.lines.is_empty() {
        let hint = if settings.channel.is_empty() {
            t("Write the name of your channel here, and its chat appears. Nothing has to be signed in to.")
        } else {
            t("Nobody has written yet.")
        };
        widget::container(text::body(hint)).height(Length::Fill).into()
    } else {
        widget::scrollable(lines).anchor_bottom().height(Length::Fill).into()
    };
    let shown = app.project.scene().items.iter().any(|item| {
        app.project.source(item.source).is_some_and(|source| source.kind == Kind::Chat)
    });
    let mut column = widget::column::with_children(vec![channel.into(), body]).spacing(10).height(Length::Fill);
    if !shown {
        column = column.push(
            button::suggested(t("Show the chat in the picture")).on_press(Message::Add(Kind::Chat, [0.7, 0.05, 0.28, 0.9])),
        );
    }
    column.into()
}

fn sources(app: &Studio) -> View<'_> {
    let project = &app.project;
    let mut list = widget::column::with_capacity(8).spacing(6);
    // the one in front is the first
    for item in project.scene().items.iter().rev() {
        let Some(source) = project.source(item.source) else { continue };
        let id = item.source;
        let on_item = move |act: fn(&mut Item)| {
            edit("", move |project| {
                project.scene_mut().items.iter_mut().filter(|item| item.source == id).for_each(act);
            })
        };
        let name = if app.lost.contains_key(&id) { "dialog-warning-symbolic" } else { kind_icon(&source.kind) };
        let row = widget::row::with_children(vec![
            sign(name, 16),
            text::body(source_name(source)).width(Length::Fill).wrapping(cosmic::iced::widget::text::Wrapping::None).into(),
            small(
                if item.locked { "changes-prevent-symbolic" } else { "changes-allow-symbolic" },
                t("Fixed in its place"),
                Some(on_item(|item| item.locked ^= true)),
            ),
            small(
                if item.shown { "view-reveal-symbolic" } else { "view-conceal-symbolic" },
                t("Shown or hidden"),
                Some(on_item(|item| item.shown ^= true)),
            ),
        ])
        .spacing(8)
        .align_y(Alignment::Center);
        list = list.push(wide(row, app.selected == Some(id), Message::Select(Some(id))));
    }
    list = list.push(button::suggested(t("Add something")).on_press(Message::Drawer(Some(Drawer::Add))));
    let mut column = widget::column::with_children(vec![list.into()]).spacing(16).padding([0, 10, 0, 0]);
    let selected = app.selected.and_then(|id| {
        Some((project.source(id)?, project.scene().items.iter().find(|item| item.source == id)?))
    });
    column = column.push(match selected {
        Some((source, item)) => about(app, source, item),
        None if project.scene().items.is_empty() => text::body(t("This scene is still empty.")).into(),
        None => text::body(t("Click on something in the picture to move or change it.")).into(),
    });
    widget::scrollable(column).height(Length::Fill).into()
}

fn slide<'a>(
    name: &'static str,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    message: impl Fn(f32) -> Message + 'a,
) -> View<'a> {
    let step = (range.end() - range.start()) / 200.0;
    widget::row::with_children(vec![
        text::body(name).width(110).into(),
        widget::slider(range, value, message).step(step).on_release(Message::Settled).into(),
    ])
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

fn switch<'a>(name: &'static str, on: bool, message: impl Fn(bool) -> Message + 'a) -> View<'a> {
    widget::row::with_children(vec![
        text::body(name).width(Length::Fill).into(),
        widget::toggler(on).on_toggle(message).into(),
    ])
    .align_y(Alignment::Center)
    .into()
}

fn swatches<'a>(chosen: Option<[u8; 3]>, message: impl Fn([u8; 3]) -> Message + 'a) -> View<'a> {
    let dots = COLORS.into_iter().map(|color| {
        let on = chosen == Some(color);
        let style = move |theme: &Theme| {
            let accent = Color::from(theme.cosmic().accent_color());
            let [r, g, b] = color;
            widget::container::Style {
                background: Some(Color::from_rgb8(r, g, b).into()),
                border: Border {
                    radius: 12.0.into(),
                    width: if on { 3.0 } else { 1.0 },
                    color: if on { accent } else { Color { a: 0.4, ..Color::from_rgb8(128, 128, 128) } },
                },
                ..Default::default()
            }
        };
        let dot = widget::container(widget::space::horizontal().width(24)).height(24).class(theme::Container::custom(style));
        widget::mouse_area(dot).on_press(message(color)).into()
    });
    widget::flex_row(dots.collect()).row_spacing(6).column_spacing(6).into()
}

/// Everything about one source, only what fits its kind.
fn about<'a>(app: &'a Studio, source: &'a Source, item: &Item) -> View<'a> {
    let id = source.id;
    let with = move |name, act: std::sync::Arc<dyn Fn(&mut Source) + Send + Sync>| {
        edit(name, move |project| {
            if let Some(source) = project.source_mut(id) {
                act(source);
            }
        })
    };
    let effect = move |name, act: std::sync::Arc<dyn Fn(&mut Effects) + Send + Sync>| {
        with(name, std::sync::Arc::new(move |source: &mut Source| act(&mut source.effects)))
    };
    let mut column = widget::column::with_capacity(20).spacing(10);
    column = column.push(
        widget::text_input(source_name(&Source { name: String::new(), ..source.clone() }), source.name.clone())
            .on_input(move |name| with("name", std::sync::Arc::new(move |source: &mut Source| source.name = name.clone()))),
    );
    if let Some(err) = app.lost.get(&id) {
        column = column.push(text::caption(err.clone()));
        column = column.push(button::suggested(t("Try again")).on_press(Message::Again(id)));
    }
    match &source.kind {
        Kind::Screen { .. } => {
            column = column.push(button::standard(t("Choose another screen or window")).on_press(Message::Again(id)));
            column = column.push(hears(app));
        }
        Kind::Text { text: words, color, bold, .. } => {
            let kind = move |name, act: std::sync::Arc<dyn Fn(&mut String, &mut [u8; 3], &mut bool) + Send + Sync>| {
                with(name, std::sync::Arc::new(move |source: &mut Source| {
                    if let Kind::Text { text, color, bold, .. } = &mut source.kind {
                        act(text, color, bold);
                    }
                }))
            };
            column = column
                .push(widget::text_input(t("Text"), words.clone()).on_input(move |new| {
                    kind("words", std::sync::Arc::new(move |text: &mut String, _: &mut [u8; 3], _: &mut bool| *text = new.clone()))
                }))
                .push(swatches(Some(*color), move |new| {
                    kind("", std::sync::Arc::new(move |_: &mut String, color: &mut [u8; 3], _: &mut bool| *color = new))
                }))
                .push(switch(t("Bold"), *bold, move |new| {
                    kind("", std::sync::Arc::new(move |_: &mut String, _: &mut [u8; 3], bold: &mut bool| *bold = new))
                }));
        }
        Kind::Color { color } => {
            column = column.push(swatches(Some(*color), move |color| {
                with("", std::sync::Arc::new(move |source: &mut Source| source.kind = Kind::Color { color }))
            }));
        }
        Kind::Media { again, .. } => {
            column = column.push(switch(t("Again and again"), *again, move |new| {
                with("", std::sync::Arc::new(move |source: &mut Source| {
                    if let Kind::Media { again, .. } = &mut source.kind {
                        *again = new;
                    }
                }))
            }));
        }
        _ => {}
    }

    let fill = |whole: bool| edit("", move |project| {
        for item in project.scene_mut().items.iter_mut().filter(|item| item.source == id) {
            // the largest size with the same shape that is seen as a whole, or that leaves nothing free
            let (across, down) = (1.0 / item.w, 1.0 / item.h);
            let scale = if whole { across.min(down) } else { across.max(down) };
            (item.w, item.h) = (item.w * scale, item.h * scale);
            (item.x, item.y) = ((1.0 - item.w) / 2.0, (1.0 - item.h) / 2.0);
        }
    });
    let to = |x: f32, y: f32| edit("", move |project| {
        for item in project.scene_mut().items.iter_mut().filter(|item| item.source == id) {
            (item.x, item.y) = ((1.0 - item.w) * x, (1.0 - item.h) * y);
        }
    });
    let arrows = [["↖", "↑", "↗"], ["←", "•", "→"], ["↙", "↓", "↘"]];
    let grid = arrows.into_iter().zip([0.0, 0.5, 1.0]).map(|(line, y)| {
        let line = line.into_iter().zip([0.0, 0.5, 1.0]).map(|(arrow, x)| {
            let arrow = widget::container(text::body(arrow)).center_x(Length::Fill);
            View::from(button::custom(arrow).padding(4).width(44).class(theme::Button::Standard).on_press(to(x, y)))
        });
        View::from(widget::row::with_children(line.collect::<Vec<_>>()).spacing(4))
    });
    let grid = widget::column::with_children(grid.collect::<Vec<_>>()).spacing(4);
    let items = &app.project.scene().items;
    let index = items.iter().position(|item| item.source == id).unwrap_or(0);
    let swap = |to: usize| edit("", move |project| project.scene_mut().items.swap(index, to));
    let mut places = vec![
        small("go-up-symbolic", t("Forward"), (index + 1 < items.len()).then(|| swap(index + 1))),
        small("go-down-symbolic", t("Backward"), (index > 0).then(|| swap(index.wrapping_sub(1)))),
    ];
    if !matches!(source.kind, Kind::Text { .. }) {
        places.insert(0, button::standard(t("Large")).on_press(fill(true)).into());
        places.insert(1, button::standard(t("Fill the picture")).on_press(fill(false)).into());
    }
    column = column.push(text::heading(t("Place"))).push(grid);
    column = column.push(widget::flex_row(places).row_spacing(6).column_spacing(6));
    column = column.push(slide(t("Opacity"), 0.0..=1.0, item.alpha, move |alpha| {
        edit("alpha", move |project| {
            project.scene_mut().items.iter_mut().filter(|item| item.source == id).for_each(|item| item.alpha = alpha);
        })
    }));

    let effects = source.effects;
    macro_rules! knob {
        ($name:expr, $label:literal, $range:expr, $($field:tt)+) => {
            slide($name, $range, effects.$($field)+, move |new| {
                effect($label, std::sync::Arc::new(move |effects: &mut Effects| effects.$($field)+ = new))
            })
        };
    }
    if !matches!(source.kind, Kind::Text { .. } | Kind::Chat) {
        column = column
            .push(knob!(t("Round corners"), "round", 0.0..=1.0, round))
            .push(knob!(t("Frame"), "border", 0.0..=0.1, border));
        if effects.border > 0.0 {
            column = column.push(swatches(Some(effects.border_color), move |color| {
                effect("", std::sync::Arc::new(move |effects: &mut Effects| effects.border_color = color))
            }));
        }
    }
    if matches!(source.kind, Kind::Screen { .. } | Kind::Camera { .. } | Kind::Image { .. } | Kind::Media { .. }) {
        column = column
            .push(switch(t("Mirrored"), effects.mirror, move |on| {
                effect("", std::sync::Arc::new(move |effects: &mut Effects| effects.mirror = on))
            }))
            .push(text::heading(t("Cut off")))
            .push(knob!(t("Left"), "left", 0.0..=0.45, crop[0]))
            .push(knob!(t("Right"), "right", 0.0..=0.45, crop[2]))
            .push(knob!(t("Top"), "top", 0.0..=0.45, crop[1]))
            .push(knob!(t("Bottom"), "bottom", 0.0..=0.45, crop[3]))
            .push(text::heading(t("Colours")))
            .push(knob!(t("Brightness"), "brightness", -0.5..=0.5, brightness))
            .push(knob!(t("Contrast"), "contrast", 0.5..=1.8, contrast))
            .push(knob!(t("Saturation"), "saturation", 0.0..=2.0, saturation))
            .push(switch(t("Remove a background colour"), effects.key.is_some(), move |on| {
                let key = on.then_some([0, 177, 64]);
                effect("", std::sync::Arc::new(move |effects: &mut Effects| effects.key = key))
            }));
        if effects.key.is_some() {
            column = column
                .push(swatches(effects.key, move |color| {
                    effect("", std::sync::Arc::new(move |effects: &mut Effects| effects.key = Some(color)))
                }))
                .push(knob!(t("How much"), "key", 0.05..=1.0, key_range));
        }
    }
    column = column.push(
        widget::flex_row(vec![
            button::standard(t("As at first"))
                .on_press(effect("", std::sync::Arc::new(|effects: &mut Effects| *effects = Effects::default())))
                .into(),
            button::destructive(t("Take out")).on_press(take_out(id)).into(),
        ])
        .row_spacing(6)
        .column_spacing(6),
    );
    column.into()
}

// ---------------------------------------------------------------- drawers

pub fn drawer(app: &Studio, drawer: Drawer) -> (&'static str, View<'_>) {
    match drawer {
        Drawer::Add => (t("Add something"), add(app)),
        Drawer::Sounds => (t("Sounds"), all_sounds(app)),
        Drawer::Stream => (t("Streaming"), streaming(app)),
        Drawer::Settings => (t("Settings"), all_settings(app)),
    }
}

fn add(app: &Studio) -> View<'_> {
    let choice = |kind: Kind, message| {
        let row = widget::row::with_children(vec![sign(kind_icon(&kind), 24), text::heading(kind_name(&kind)).into()])
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        wide(row, false, message)
    };
    let simple = |kind: Kind, place| choice(kind.clone(), Message::Add(kind, place));
    let all = [0.0, 0.0, 1.0, 1.0];
    let words = Kind::Text { text: "Ween".into(), size: 90.0, color: [255; 3], bold: true };
    let mut column = widget::column::with_children(vec![
        simple(Kind::Screen { token: String::new() }, all),
        choice(Kind::Image { path: Default::default() }, Message::AddFile(false)),
        choice(Kind::Media { path: Default::default(), again: true }, Message::AddFile(true)),
        simple(words, [0.05, 0.75, 0.2, 0.1]),
        simple(Kind::Color { color: [30, 27, 75] }, all),
        simple(Kind::Chat, [0.7, 0.05, 0.28, 0.9]),
    ])
    .spacing(8);
    column = column.push(text::heading(t("Cameras")));
    if app.found.cameras.is_empty() {
        column = column.push(text::body(t("No camera is plugged in.")));
    }
    for (name, device) in &app.found.cameras {
        let kind = Kind::Camera { device: device.clone() };
        let row = widget::row::with_children(vec![sign("camera-web-symbolic", 24), text::body(name.clone()).into()])
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        column = column.push(wide(row, false, Message::Add(kind, [0.6, 0.55, 0.38, 0.4])));
    }
    column = column.push(text::heading(t("Sound of one program")));
    column = column.push(text::caption(t("A program is in the list while it plays something. When it is added, the sound of the whole computer is switched off in the recording, so nothing is heard twice.")));
    let programs = app.found.programs.iter().map(|name| (name.clone(), From::Program(name.clone())));
    for (name, from) in programs.filter(|(_, from)| !app.project.sounds.iter().any(|sound| sound.from == *from)) {
        column = column.push(listen(name, from));
    }
    // the same camera in two scenes is one camera, that travels when the scene changes
    let here = &app.project.scene().items;
    let elsewhere: Vec<_> =
        app.project.sources.iter().filter(|source| !here.iter().any(|item| item.source == source.id)).collect();
    if !elsewhere.is_empty() {
        column = column.push(text::heading(t("From the other scenes")));
    }
    for source in elsewhere {
        let id = source.id;
        let row = widget::row::with_children(vec![sign(kind_icon(&source.kind), 24), text::body(source_name(source)).into()])
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        let message = edit("", move |project| {
            let there = project.scenes.iter().flat_map(|scene| &scene.items).find(|item| item.source == id).copied();
            project.scene_mut().items.extend(there);
        });
        column = column.push(wide(row, false, message));
    }
    column.into()
}

/// What is heard besides the microphones, and what to know about it.
fn hears(app: &Studio) -> View<'_> {
    let now = app.project.hears();
    let mut all = vec![
        (Hears::Computer, t("The whole computer").to_string()),
        (Hears::Windows, t("Only the recorded window").to_string()),
    ];
    if app.project.sounds.iter().any(|sound| matches!(sound.from, From::Program(_))) {
        all.push((Hears::Programs, t("Only chosen programs").to_string()));
    }
    all.push((Hears::Nothing, t("Nothing").to_string()));
    let mut column = widget::column::with_capacity(3).spacing(6);
    column = column.push(text::heading(t("What shall be heard?")));
    column = column.push(choose(all, now, Project::hear));
    if now == Hears::Windows {
        let windows = app.windows();
        column = column.push(text::caption(if windows.is_empty() {
            t("Nothing is heard yet: a whole screen has no sound of its own. Choose one window as the picture.").into()
        } else {
            format!("{} {}", t("Heard with all of its windows:"), windows.join(", "))
        }));
    }
    column.into()
}

/// Adds a sound to the recording.
fn listen<'a>(name: String, from: From) -> View<'a> {
    let sign_name = match from {
        From::Desktop | From::Windows => "computer-symbolic",
        From::Microphone(_) => "audio-input-microphone-symbolic",
        From::Program(_) => "application-x-executable-symbolic",
    };
    let row = widget::row::with_children(vec![sign(sign_name, 20), text::body(name.clone()).into()])
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    let own_name = if matches!(&from, From::Microphone(device) if !device.is_empty()) { name } else { String::new() };
    let message = edit("", move |project| {
        if matches!(from, From::Program(_)) {
            project.sounds.iter_mut().filter(|sound| matches!(sound.from, From::Desktop | From::Windows)).for_each(|sound| sound.muted = true);
        }
        let clean = matches!(from, From::Microphone(_));
        let id = project.new_id();
        project.sounds.push(Sound { id, name: own_name.clone(), from: from.clone(), clean, ..Default::default() });
    });
    wide(row, false, message)
}

fn all_sounds(app: &Studio) -> View<'_> {
    let mut column = widget::column::with_capacity(8).spacing(16).push(hears(app));
    for sound in &app.project.sounds {
        let id = sound.id;
        let mut section = settings::section().title(sound_name(sound));
        if matches!(sound.from, From::Microphone(_)) {
            let clean = widget::toggler(sound.clean).on_toggle(move |on| {
                edit("", move |project| {
                    project.sounds.iter_mut().filter(|sound| sound.id == id).for_each(|sound| sound.clean = on);
                })
            });
            section = section.add(settings::item(t("Take out keyboards and fans"), clean));
        }
        let gone = button::destructive(t("Take out"))
            .on_press(edit("", move |project| project.sounds.retain(|sound| sound.id != id)));
        column = column.push(section.add(settings::item("", gone)));
    }
    let used = |from: &From| {
        // either of the two hears the whole or a part of the same
        let kind = |from: &From| if *from == From::Windows { From::Desktop } else { from.clone() };
        app.project.sounds.iter().any(|sound| kind(&sound.from) == *from)
    };
    let microphones = app.found.microphones.iter().map(|(name, device)| (name.clone(), From::Microphone(device.clone())));
    let programs = app.found.programs.iter().map(|name| (name.clone(), From::Program(name.clone())));
    let all = [
        (t("Sound of the computer").to_string(), From::Desktop),
        (t("The microphone chosen in the system").to_string(), From::Microphone(String::new())),
    ];
    column = column.push(text::heading(t("Add another one")));
    column = column.push(text::caption(t("A program is in the list while it plays something. When it is added, the sound of the whole computer is switched off in the recording, so nothing is heard twice.")));
    for (name, from) in all.into_iter().chain(microphones).chain(programs).filter(|(_, from)| !used(from)) {
        column = column.push(listen(name, from));
    }
    column.into()
}

/// A list to choose one from.
fn choose<'a, T: Copy + PartialEq + Send + Sync + 'static>(
    all: Vec<(T, String)>,
    now: T,
    set: fn(&mut Project, T),
) -> View<'a> {
    let (values, names): (Vec<T>, Vec<String>) = all.into_iter().unzip();
    let at = values.iter().position(|value| *value == now);
    widget::dropdown(Cow::Owned(names), at, move |index| {
        let value = values[index];
        edit("", move |project| set(project, value))
    })
    .into()
}

fn streaming(app: &Studio) -> View<'_> {
    let project = &app.project;
    let free = app.live.is_empty();
    let mut column = widget::column::with_capacity(8).spacing(16);
    if project.targets.is_empty() {
        column = column.push(text::body(t("Where do you want to stream? Choose a service, and paste the key that you get from it. Several at once work as well.")));
    }
    for target in &project.targets {
        let id = target.id;
        let with = move |act: std::sync::Arc<dyn Fn(&mut Target) + Send + Sync>| {
            edit("target", move |project| {
                project.targets.iter_mut().filter(|target| target.id == id).for_each(|target| act(target));
            })
        };
        let key = widget::secure_input(t("Stream key"), app.keys.get(&id).cloned().unwrap_or_default(), None, true)
            .on_input(move |key| Message::Key(id, key));
        let mut section = settings::section().title(t(target.service.name())).add(settings::item(
            t("Stream here"),
            widget::toggler(target.on)
                .on_toggle(move |on| with(std::sync::Arc::new(move |target: &mut Target| target.on = on))),
        ));
        if target.service == Service::Custom {
            section = section.add(
                widget::text_input("rtmp://", target.url.clone()).on_input(move |url| {
                    with(std::sync::Arc::new(move |target: &mut Target| target.url = url.clone()))
                }),
            );
        }
        section = section.add(key);
        let mut buttons = Vec::new();
        if let Some(page) = target.service.key_page() {
            buttons.push(button::link(t("Where is my key?")).on_press(Message::Web(page)).into());
        }
        buttons.push(widget::space::horizontal().into());
        buttons.push(
            button::destructive(t("Take out"))
                .on_press_maybe(free.then(|| edit("", move |project| project.targets.retain(|target| target.id != id))))
                .into(),
        );
        column = column.push(section.add(widget::row::with_children(buttons).align_y(Alignment::Center)));
    }
    let services = Service::ALL.into_iter().map(|service| {
        button::standard(t(service.name()))
            .on_press(edit("", move |project| {
                let id = project.new_id();
                project.targets.push(Target { id, service, url: service.url().into(), on: true });
            }))
            .into()
    });
    column = column.push(text::heading(t("Add a service")));
    column = column.push(widget::flex_row(services.collect()).row_spacing(8).column_spacing(8));
    column = column.push(text::caption(t("A stream key is like a password: whoever has it can stream in your name. It stays on this computer, in a file that only you can read.")));

    let settings_now = &project.settings;
    let mut section = settings::section().title(t("Picture of the stream"));
    if free {
        let rates = [2500, 4500, 6000, 8000, 12_000, 20_000].map(|kbps| (kbps, format!("{kbps} kbit/s"))).to_vec();
        let mut sizes = vec![(0, t("Like the recording").to_string())];
        sizes.extend([720, 1080, 1440].into_iter().filter(|h| *h < settings_now.height).map(|h| (h, format!("{h}p"))));
        section = section
            .add(settings::item(t("Data per second"), choose(rates, settings_now.stream_kbps, |project, kbps| project.settings.stream_kbps = kbps)))
            .add(settings::item(t("Size"), choose(sizes, settings_now.stream_height, |project, height| project.settings.stream_height = height)));
    }
    let record = widget::toggler(settings_now.record_with_stream)
        .on_toggle(|on| edit("", move |project| project.settings.record_with_stream = on));
    column = column.push(section.add(settings::item(t("Record every stream as well"), record)));
    column = column.push(text::caption(t("When the network is slow, the stream uses less by itself, and more again later.")));
    column.into()
}

fn all_settings(app: &Studio) -> View<'_> {
    let now = &app.project.settings;
    let mut column = widget::column::with_capacity(8).spacing(16);
    let toggle = |on: bool, set: fn(&mut Project, bool)| {
        widget::toggler(on).on_toggle(move |on| edit("", move |project| set(project, on)))
    };
    if app.busy() {
        column = column.push(card(text::body(t("The size and the quality can be changed when nothing is being recorded or streamed."))));
    } else {
        let sizes = [720, 1080, 1440, 2160].map(|height| (height, format!("{height}p"))).to_vec();
        let rates = [30, 60, 120, 144].map(|fps| (fps, fps.to_string())).to_vec();
        column = column.push(
            settings::section()
                .title(t("Picture"))
                .add(settings::item(t("Size"), choose(sizes, now.height, |project, height| project.settings.height = height)))
                .add(settings::item(t("Pictures per second"), choose(rates, now.fps, |project, fps| project.settings.fps = fps))),
        );
        let codecs = [(Codec::H264, "H.264"), (Codec::Hevc, "H.265"), (Codec::Av1, "AV1")];
        let codecs = codecs.into_iter().filter(|(codec, _)| app.encoders.get(codec) != Some(&None)).map(|(codec, name)| {
            let by = match app.encoders.get(&codec) {
                Some(Some(name)) if on_graphics_card(name) => t("graphics card"),
                Some(_) => t("processor"),
                None => "…",
            };
            (codec, format!("{name} ({by})"))
        });
        let qualities = vec![
            (Quality::Small, t("Small files").to_string()),
            (Quality::Good, t("Good").to_string()),
            (Quality::High, t("Very good").to_string()),
            (Quality::Best, t("The best").to_string()),
        ];
        let lengths = [15, 30, 60, 120, 300].map(|seconds| (seconds, format!("{seconds} s"))).to_vec();
        column = column.push(
            settings::section()
                .title(t("Recording"))
                .add(settings::item(t("Quality"), choose(qualities, now.quality, |project, quality| project.settings.quality = quality)))
                .add(settings::item(t("Format"), choose(codecs.collect(), now.codec, |project, codec| project.settings.codec = codec)))
                .add(settings::item(t("Files that open everywhere (mp4)"), toggle(now.mp4, |project, on| project.settings.mp4 = on)))
                .add(settings::item(t("Every sound on its own track, for editing"), toggle(now.tracks, |project, on| project.settings.tracks = on)))
                .add(settings::item(t("Also record upright, for phones"), toggle(now.upright, |project, on| project.settings.upright = on)))
                .add(settings::item(t("The last moments are this long"), choose(lengths, now.replay_seconds, |project, seconds| project.settings.replay_seconds = seconds))),
        );
    }
    let waits = [0, 3, 5, 10].map(|s| (s, if s == 0 { t("No").to_string() } else { format!("{s} s") })).to_vec();
    let changes = vec![
        (Change::Cut, t("At once").to_string()),
        (Change::Glide, t("Everything glides to its place").to_string()),
        (Change::Slide, t("Slides in from the side").to_string()),
        (Change::Dip, t("Through black").to_string()),
    ];
    let speeds = vec![(250, t("Fast").to_string()), (450, t("Normal").to_string()), (900, t("Slow").to_string())];
    let folder = widget::row::with_children(vec![
        text::caption(now.folder().display().to_string()).width(Length::Fill).into(),
        button::standard(t("Change")).on_press(Message::Folder).into(),
    ])
    .spacing(8)
    .align_y(Alignment::Center);
    column = column
        .push(settings::section().title(t("Folder")).add(folder))
        .push(
            settings::section()
                .title(t("Behaviour"))
                .add(settings::item(t("Count down before recording"), choose(waits, now.countdown, |project, seconds| project.settings.countdown = seconds)))
                .add(settings::item(t("From scene to scene"), choose(changes, now.change, |project, change| project.settings.change = change)))
                .add(settings::item(t("Speed"), choose(speeds, now.change_ms, |project, ms| project.settings.change_ms = ms))),
        )
        .push(
            settings::section()
                .title(t("From the keyboard, in games as well"))
                .add(settings::item(t("Record"), text::body("Super + Alt + R")))
                .add(settings::item(t("Save the last moments"), text::body("Super + Alt + C")))
                .add(settings::item(t("Microphone on or off"), text::body("Super + Alt + M"))),
        );
    column.into()
}
