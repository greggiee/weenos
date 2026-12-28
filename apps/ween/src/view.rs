//! The pages of the Center.

use std::sync::LazyLock;

use cosmic::{
    Element,
    iced::{
        Alignment, Background, Border, Color, ContentFit, Length, Radians, Shadow, Vector,
        gradient::Linear,
        widget::canvas::Canvas,
    },
    theme,
    widget::{self, button, icon, image, settings, text},
};

use crate::{
    Center, Job, Message, Page,
    install::{Engine, Kind},
    look::{self, Glass, Icons, KINDS, LAYOUTS, LOOKS, Look, Minimize, OPENS},
    paint::{Desk, Show, Stage, color},
    parts::{card, tile, tiles, title},
    system::{self, Maker, Saved},
    text::t,
    wallpaper::{Fit, Live, Rests, Sound},
};

type View<'a> = Element<'a, Message>;

static THUMBS: LazyLock<Vec<image::Handle>> =
    LazyLock::new(|| LOOKS.iter().map(|look| image::Handle::from_bytes(look.thumb)).collect());

pub fn page(app: &Center) -> View<'_> {
    let body = match app.page {
        _ if app.single => apps(app),
        Page::Home => home(app),
        Page::Looks => looks(app),
        Page::Wallpaper => wallpaper(app),
        Page::Layouts => layouts(app),
        Page::Widgets => widgets(app),
        Page::Calendar => calendar(app),
        Page::Glass => glass(app),
        Page::Motion => motion(app),
        Page::Cursor => cursor(app),
        Page::Games => games(app),
        Page::Apps => apps(app),
        Page::Drivers => drivers(app),
        Page::Updates => updates(app),
    };
    let mut column = widget::column::with_capacity(3).spacing(20).padding([8, 28, 28, 28]);
    if let Some((good, note)) = &app.note {
        let name = if *good { "emblem-ok-symbolic" } else { "dialog-warning-symbolic" };
        column = column.push(card(
            widget::row::with_children(vec![
                icon::from_name(name).size(20).into(),
                text::body(note.clone()).width(Length::Fill).into(),
                button::icon(icon::from_name("window-close-symbolic").size(16))
                    .on_press(Message::Dismiss)
                    .into(),
            ])
            .spacing(12)
            .align_y(Alignment::Center),
        ));
    }
    if app.job.is_some() {
        column = column.push(widget::indeterminate_linear().width(Length::Fill));
    }
    let column = column.push(body).max_width(1040);
    widget::scrollable(widget::container(column.width(Length::Fill)).center_x(Length::Fill)).into()
}

fn current_look(app: &Center) -> &'static Look {
    LOOKS.iter().find(|look| look.id == app.look).unwrap_or(&LOOKS[0])
}

// ---------------------------------------------------------------- home

fn home(app: &Center) -> View<'_> {
    let look = current_look(app);
    // only a live system has this file (livesys-ween)
    let installer = std::env::home_dir().unwrap_or_default().join(".local/share/applications/liveinst.desktop");
    let first = if installer.exists() {
        vec![
            button::suggested(t("Install Ween OS")).on_press(Message::Open(installer)).into(),
            button::standard(t("Choose a theme")).on_press(Message::Go(Page::Looks)).into(),
        ]
    } else {
        vec![
            button::suggested(t("Choose a theme")).on_press(Message::Go(Page::Looks)).into(),
            button::standard(t("Get games")).on_press(Message::Go(Page::Games)).into(),
        ]
    };
    let hero = widget::container(
        widget::column::with_children(vec![
            text::title1(t("Welcome to Ween OS")).size(38).into(),
            text::title4(t("Make it yours. Everything here can be changed later.")).into(),
            widget::row::with_children(first)
            .spacing(10)
            .into(),
        ])
        .spacing(16),
    )
    .padding(34)
    .width(Length::Fill)
    .class(theme::Container::custom(move |theme| {
        let shine = Linear::new(Radians(2.0))
            .add_stop(0.0, Color { a: 0.62, ..color(look.second) })
            .add_stop(1.0, Color { a: 0.42, ..color(look.accent) });
        widget::container::Style {
            background: Some(Background::from(shine)),
            text_color: Some(Color::WHITE),
            icon_color: Some(Color::WHITE),
            border: Border {
                radius: theme.cosmic().corner_radii.radius_l.into(),
                width: 1.0,
                color: Color { a: 0.35, ..Color::WHITE },
            },
            shadow: Shadow {
                color: Color { a: 0.35, ..color(look.second) },
                offset: Vector::new(0.0, 8.0),
                blur_radius: 30.0,
            },
            ..Default::default()
        }
    }));

    let place = |page: Page, about: &'static str| {
        tile(
            widget::column::with_children(vec![
                icon::from_name(page.icon()).size(28).into(),
                text::heading(page.title()).into(),
                text::caption(about).into(),
            ])
            .spacing(6)
            .width(212),
            false,
            Message::Go(page),
        )
    };
    let (used, total) = system::memory();
    let ready = app.eac_active && app.checks.iter().all(|(_, good)| *good);
    let avatar: View<'_> = match &app.photo {
        Some(handle) => widget::image(handle.clone()).width(72).height(72).content_fit(ContentFit::Cover)
            .border_radius([36.0; 4]).into(),
        None => icon::from_name("avatar-default-symbolic").size(64).into(),
    };
    let mut actions = widget::row::with_children(vec![
        button::standard(t("Choose a profile picture")).on_press_maybe(app.job.is_none().then_some(Message::ChoosePhoto)).into()
    ]).spacing(8);
    if app.photo.is_some() {
        actions = actions.push(button::standard(t("Remove picture")).on_press_maybe(app.job.is_none().then_some(Message::ClearPhoto)));
    }
    let profile = settings::section().title(t("Accounts and sign-in"))
        .add(widget::row::with_children(vec![
            avatar,
            widget::column::with_children(vec![
                actions.wrap().into(),
                text::caption(t("Shown at sign-in · PNG, JPEG or WebP up to 24 MiB")).into(),
            ]).spacing(6).into(),
        ]).spacing(18).align_y(Alignment::Center));
    let facts = vec![
        (t("Processor"), system::processor()),
        (t("Memory"), format!("{used:.1} / {total:.0} GiB")),
        (
            t("Fortnite"),
            if app.checks.is_empty() { "…".into() } else if ready { t("Local checks passed").into() } else { t("Something is missing").into() },
        ),
        (
            t("Updates"),
            if app.updates.is_empty() { t("Everything is up to date").into() } else { app.updates.len().to_string() },
        ),
    ];
    let mut about = settings::section().title(t("This computer"));
    for (name, value) in facts {
        about = about.add(settings::item(name, text::body(value)));
    }
    widget::column::with_children(vec![
        hero.into(),
        profile.into(),
        text::title4(t("Choose a layout")).into(),
        tiles(desks(app).into_iter().take(4).collect()),
        tiles(vec![
            place(Page::Glass, t("Refraction, light and blur")),
            place(Page::Motion, t("How windows come and go")),
            place(Page::Cursor, t("Shape and size")),
            place(Page::Apps, t("tar.gz, AppImage, deb, exe and more")),
            place(Page::Drivers, t("Graphics and firmware")),
            place(Page::Updates, t("New versions of everything")),
        ]),
        about.into(),
        widget::row::with_children(vec![
            button::standard(t("All settings"))
                .on_press(Message::Start("cosmic-settings", &[]))
                .into(),
            button::standard(t("Accounts and sign-in"))
                .on_press(Message::Start("cosmic-settings", &["users"]))
                .into(),
            button::standard(t("Language and region"))
                .on_press(Message::Start("cosmic-settings", &["region-language"]))
                .into(),
        ])
        .spacing(10)
        .into(),
    ])
    .spacing(22)
    .into()
}

// ---------------------------------------------------------------- looks and layouts

fn looks(app: &Center) -> View<'_> {
    let list = LOOKS
        .iter()
        .enumerate()
        .map(|(index, look)| {
            let dot = |hex: u32| -> View<'_> {
                widget::container(widget::space().width(12).height(12))
                    .class(theme::Container::custom(move |_| widget::container::Style {
                        background: Some(color(hex).into()),
                        border: Border { radius: 6.0.into(), ..Default::default() },
                        ..Default::default()
                    }))
                    .into()
            };
            tile(
                widget::column::with_children(vec![
                    widget::image(THUMBS[index].clone())
                        .width(224)
                        .height(126)
                        .content_fit(ContentFit::Cover)
                        .border_radius([12.0; 4])
                        .into(),
                    widget::row::with_children(vec![
                        text::heading(look.name).width(Length::Fill).into(),
                        dot(look.accent),
                        dot(look.second),
                        icon::from_name(if look.dark { "weather-clear-night-symbolic" } else { "weather-clear-symbolic" })
                            .size(14)
                            .into(),
                    ])
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
                ])
                .spacing(8)
                .width(224),
                app.look == look.id,
                Message::Look(index),
            )
        })
        .collect();
    widget::column::with_children(vec![
        title(t("Themes"), t("Colours, wallpaper and roundness in one step.")),
        settings::section()
            .add(settings::item::builder(t("Dark mode")).toggler(app.dark, Message::Dark))
            .into(),
        tiles(list),
        button::standard(t("Own colours, icons and fonts"))
            .on_press(Message::Start("cosmic-settings", &["appearance"]))
            .into(),
    ])
    .spacing(20)
    .into()
}

fn choice<'a, T: Copy + PartialEq + 'static>(now: T, all: &[(T, &'static str)], set: impl Fn(T) -> Message + 'a) -> View<'a> {
    let buttons = all.iter().map(|(value, name)| {
        let button = if now == *value { button::suggested(t(name)) } else { button::standard(t(name)) };
        button.on_press(set(*value)).into()
    });
    widget::row::with_children(buttons.collect::<Vec<_>>()).spacing(8).wrap().into()
}

fn wallpaper(app: &Center) -> View<'_> {
    let live = &app.live;
    let with = |change: fn(&mut Live)| {
        let mut new = live.clone();
        change(&mut new);
        Message::KeepLive(new)
    };
    let picture = |handle: image::Handle| {
        widget::image(handle).width(224).height(126).content_fit(ContentFit::Cover).border_radius([12.0; 4])
    };
    let here = |path: &str| app.wall.as_deref() == Some(path);
    let mut own: Vec<View<'_>> = Vec::new();
    for (index, (one, thumb)) in app.walls.iter().enumerate() {
        let mut name = widget::row::with_capacity(4).spacing(6).align_y(Alignment::Center);
        if one.film.is_some() {
            name = name.push(icon::from_name("media-playback-start-symbolic").size(14));
        }
        if one.sound {
            name = name.push(icon::from_name("audio-volume-high-symbolic").size(14));
        }
        let name = name.push(text::body(one.name.clone()).width(Length::Fill).wrapping(cosmic::iced::widget::text::Wrapping::None)).push(
            button::icon(icon::from_name("user-trash-symbolic").size(16)).on_press(Message::ForgetWall(index)),
        );
        let column = widget::column::with_children(vec![picture(thumb.clone()).into(), name.into()]).spacing(4).width(224);
        own.push(tile(column, one.still.to_str().is_some_and(here), Message::OwnWall(index)));
    }
    let ours = LOOKS.iter().enumerate().map(|(index, look)| {
        let path = format!("{}/{}.jpg", look::WALLPAPERS, look.id);
        tile(picture(THUMBS[index].clone()), here(&path), Message::Wall(path))
    });
    let busy = app.job.is_some();
    let mut column = vec![
        title(t("Wallpaper and sound"), t("Pictures, videos and GIFs. The graphics card plays them, and they stand still whenever nobody can see them.")),
        widget::row::with_children(vec![
            button::suggested(t("Choose a picture, video or GIF")).on_press_maybe((!busy).then_some(Message::ChooseWall)).into(),
            button::standard(t("A folder that takes turns")).on_press(Message::ChooseFolder).into(),
        ])
        .spacing(10)
        .into(),
    ];
    if app.job == Some(Job::Wallpaper) {
        column.push(text::body(t("The film is being prepared so that it costs as little as possible later…")).into());
    }
    if !own.is_empty() {
        column.extend([text::title4(t("Your own")).into(), tiles(own)]);
    }
    column.extend([text::title4("Ween OS").into(), tiles(ours.collect())]);

    let set = |change: fn(&mut Live, usize)| {
        let live = live.clone();
        move |value: usize| {
            let mut new = live.clone();
            change(&mut new, value);
            Message::KeepLive(new)
        }
    };
    let fits = [(Fit::Zoom, "Fill"), (Fit::Fit, "Whole"), (Fit::Stretch, "Stretch")];
    let now = live.clone();
    let mut pictures = settings::section().title(t("Picture")).add(
        settings::item::builder(t("Size on the screen")).control(choice(live.fit, &fits, move |fit| Message::KeepLive(Live { fit, ..now.clone() }))),
    );
    if app.wall.as_deref().is_some_and(|wall| std::path::Path::new(wall).is_dir()) {
        pictures = pictures.add(settings::item::builder(t("Next picture after")).control(choice(
            live.every as usize,
            &[(300, "5 minutes"), (1800, "30 minutes"), (3600, "1 hour"), (86400, "1 day")],
            set(|live, every| live.every = every as u64),
        )));
    }
    let now = live.clone();
    let rests = [(Rests::Covered, "Behind full windows"), (Rests::Window, "Behind any window")];
    pictures = pictures
        .add(
            settings::item::builder(t("Moving wallpapers rest"))
                .description(t("In games they always do, and they use nothing then."))
                .control(choice(live.rests, &rests, move |rests| Message::KeepLive(Live { rests, ..now.clone() }))),
        )
        .add(
            settings::item::builder(t("Pictures a second of new films"))
                .description(t("Less is cooler and quieter, more is smoother."))
                .control(choice(
                    live.rate as usize,
                    &[(24, "24"), (30, "30"), (60, "60")],
                    set(|live, rate| live.rate = rate as u32),
                )),
        )
        .add(settings::item::builder(t("Move on battery too")).toggler(live.battery, {
            let live = live.clone();
            move |battery| Message::KeepLive(Live { battery, ..live.clone() })
        }));
    column.push(pictures.into());

    let kinds = [(Sound::Off, "Silence"), (Sound::Film, "Sound of the film"), (Sound::Music, "My music")];
    let now = live.clone();
    let mut sound = settings::section().title(t("Sound of the desktop")).add(
        widget::column::with_children(vec![
            text::body(t("While you are on the desktop, play")).into(),
            choice(live.sound, &kinds, move |sound| {
                // music without a file would stay silent
                if sound == Sound::Music && now.music.is_empty() { Message::ChooseMusic } else { Message::KeepLive(Live { sound, ..now.clone() }) }
            }),
        ])
        .spacing(10),
    );
    if live.sound == Sound::Film && !app.walls.iter().any(|(one, _)| one.sound && one.film == live.film) {
        sound = sound.add(text::caption(t("This wallpaper has no sound of its own.")));
    }
    if live.sound == Sound::Music {
        let names: Vec<_> = live.music.iter().filter_map(|song| song.file_stem()).map(|name| name.to_string_lossy()).collect();
        sound = sound.add(
            settings::item::builder(t("Songs, over and over"))
                .description(names.join(" · "))
                .control(button::standard(t("Choose music")).on_press(Message::ChooseMusic)),
        );
    }
    if live.sound != Sound::Off {
        let (moving, done) = (live.clone(), with(|_| {}));
        sound = sound
            .add(
                settings::item::builder(t("Volume")).description(format!("{:.0}%", live.volume * 100.0)).control(
                    widget::slider(0.0..=1.0, live.volume, move |volume: f32| Message::Live(Live { volume, ..moving.clone() }))
                        .step(0.01_f32)
                        .on_release(done)
                        .width(280),
                ),
            )
            .add(
                settings::item::builder(t("Only on the empty desktop"))
                    .description(t("It fades out as soon as you use a window."))
                    .toggler(live.desktop_only, {
                        let live = live.clone();
                        move |desktop_only| Message::KeepLive(Live { desktop_only, ..live.clone() })
                    }),
            )
            .add(settings::item::builder(t("Silent while another player plays")).toggler(live.polite, {
                let live = live.clone();
                move |polite| Message::KeepLive(Live { polite, ..live.clone() })
            }));
    }
    column.push(sound.into());
    widget::column::with_children(column).spacing(20).into()
}

/// The desktops to choose from; the first four are the main ones.
fn desks(app: &Center) -> Vec<View<'_>> {
    let look = current_look(app);
    let desk = |(index, layout): (usize, &'static crate::look::Layout)| {
        tile(
            widget::column::with_children(vec![
                Canvas::new(Desk { layout, look }).width(300).height(172).into(),
                text::heading(layout.name).into(),
                text::caption(t(layout.about)).into(),
            ])
            .spacing(6)
            .width(300),
            app.layout == layout.id,
            Message::Layout(index),
        )
    };
    LAYOUTS.iter().enumerate().map(desk).collect()
}

fn layouts(app: &Center) -> View<'_> {
    let mut list = desks(app);
    let more = list.split_off(4);
    let icons = app.icons;
    let opens = widget::row::with_children(
        OPENS
            .iter()
            .map(|(opens, name)| {
                let chosen = app.shell.opens == *opens;
                let button = if chosen { button::suggested(t(name)) } else { button::standard(t(name)) };
                button.on_press(Message::Opens(*opens)).into()
            })
            .collect::<Vec<_>>(),
    )
    .spacing(8)
    .wrap();
    let habits = settings::section()
        .title(t("Mix your own"))
        .add(
            settings::item::builder(t("GNOME · Liquid Glass dock"))
                .description(t("Move the pointer to the bottom edge in the GNOME layout to reveal your apps."))
                .toggler(look::gnome_dock(), Message::GnomeDock),
        )
        .add(
            settings::item::builder(t("Minimised windows beside the apps"))
                .description(t("Off: they only wait behind the icon of their app, the dock stays short."))
                .toggler(look::minimised_apart(), Message::Minimised),
        )
        .add(
            widget::column::with_children(vec![
                text::body(t("The Super key and the Ween button open")).into(),
                opens.into(),
            ])
            .spacing(10),
        )
        .add(
            settings::item::builder(t("Living drop"))
                .description(t("Time, music and your favourite apps in one drop at the bottom. The wheel sets the volume."))
                .toggler(app.shell.drop, Message::Drop),
        )
        .add(
            settings::item::builder(t("Active corner"))
                .description(t("Push the pointer into the top left corner to open the same."))
                .toggler(app.shell.corner, Message::Corner),
        )
        .add(
            settings::item::builder(t("Icons on the desktop")).toggler(icons.show_content, move |show_content| {
                Message::Icons(Icons { show_content, ..icons })
            }),
        )
        .add(settings::item::builder(t("Trash on the desktop")).toggler(icons.show_trash, move |show_trash| {
            Message::Icons(Icons { show_trash, ..icons })
        }))
        .add(settings::item::builder(t("Drives on the desktop")).toggler(
            icons.show_mounted_drives,
            move |show_mounted_drives| Message::Icons(Icons { show_mounted_drives, ..icons }),
        ))
        .add(
            settings::item::builder(t("Size of the icons")).description(format!("{}%", icons.icon_size)).control(
                widget::slider(50..=300, icons.icon_size, move |icon_size| {
                    Message::Icons(Icons { icon_size, ..icons })
                })
                .step(10u16)
                .width(280),
            ),
        );
    widget::column::with_children(vec![
        title(t("Desktop"), t("Like the system you come from, or like nothing else. Pick one, then change anything.")),
        tiles(list),
        habits.into(),
        text::title4(t("More layouts")).into(),
        tiles(more),
        widget::row::with_children(vec![
            button::standard(t("Edit the bar"))
                .on_press(Message::Start("cosmic-settings", &["panel"]))
                .into(),
            button::standard(t("Edit the dock"))
                .on_press(Message::Start("cosmic-settings", &["dock"]))
                .into(),
        ])
        .spacing(10)
        .into(),
    ])
    .spacing(20)
    .into()
}

fn widgets(app: &Center) -> View<'_> {
    let picture = |kind: look::Kind| match kind {
        look::Kind::Clock => "preferences-system-time-symbolic",
        look::Kind::Dial => "alarm-symbolic",
        look::Kind::Calendar => "x-office-calendar-symbolic",
        look::Kind::Music => "multimedia-audio-player-symbolic",
        look::Kind::Sound => "multimedia-equalizer-symbolic",
        look::Kind::System => "utilities-system-monitor-symbolic",
        look::Kind::Weather => "weather-few-clouds-symbolic",
        look::Kind::Agenda => "x-office-calendar-symbolic",
        look::Kind::Notes => "accessories-text-editor-symbolic",
    };
    let list = KINDS
        .iter()
        .map(|(kind, name)| {
            tile(
                widget::column::with_children(vec![
                    icon::from_name(picture(*kind)).size(40).icon().into(),
                    text::body(t(name)).into(),
                ])
                .spacing(10)
                .align_x(Alignment::Center)
                .width(150),
                false,
                Message::Widget(*kind),
            )
        })
        .collect();
    let mut column = vec![
        title(t("Widgets"), t("Press one to put it on the desktop, then drag it where you like.")),
        tiles(list),
    ];
    if !app.shell.widgets.is_empty() {
        let mut placed = settings::section().title(t("On the desktop"));
        for (index, one) in app.shell.widgets.iter().enumerate() {
            let name = KINDS.iter().find(|(kind, _)| *kind == one.kind).map_or("", |(_, name)| name);
            placed = placed.add(
                widget::row::with_children(vec![
                    icon::from_name(picture(one.kind)).size(20).icon().into(),
                    text::body(t(name)).width(Length::Fill).into(),
                    text::body(t("Large")).into(),
                    widget::toggler(one.large).on_toggle(move |large| Message::WidgetSize(index, large)).into(),
                    button::destructive(t("Remove")).on_press(Message::WidgetGone(index)).into(),
                ])
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        column.push(placed.into());
    }
    if app.shell.widgets.iter().any(|one| one.kind == look::Kind::Weather) {
        column.push(
            settings::section()
                .add(
                    settings::item::builder(t("Town for the weather"))
                        .description(t("Only this name is sent, to open-meteo.com"))
                        .control(
                            widget::text_input("", app.shell.city.clone())
                                .on_input(Message::City)
                                .width(260),
                        ),
                )
                .into(),
        );
    }
    widget::column::with_children(column).spacing(20).into()
}

fn calendar(app: &Center) -> View<'_> {
    let free = app.job.is_none();
    let web = |name: &'static str, address: &'static str| button::link(t(name)).on_press(Message::Web(address));
    let steps = widget::column::with_children(vec![
        text::body(t("1. Open the settings of Google Calendar and choose your calendar on the left.")).into(),
        web("Settings of Google Calendar", "https://calendar.google.com/calendar/u/0/r/settings").into(),
        text::body(t("2. Copy the “Secret address in iCal format” at the bottom of the page.")).into(),
        text::body(t("3. Paste it here. You sign in only at Google, Ween never sees your password.")).into(),
        widget::row::with_children(vec![
            widget::text_input("https://calendar.google.com/calendar/ical/…/basic.ics", app.address.clone())
                .password()
                .on_input(Message::Address)
                .on_submit(|_| Message::Connect)
                .width(Length::Fill)
                .into(),
            button::suggested(t("Connect")).on_press_maybe((free && !app.address.is_empty()).then_some(Message::Connect)).into(),
        ])
        .spacing(10)
        .into(),
        text::caption(t("Addresses of Outlook, iCloud and Nextcloud work as well. Whoever knows the address can read the calendar, so keep it to yourself.")).into(),
    ])
    .spacing(10);
    let mut column = vec![
        title(t("Calendar"), t("Your events on the desktop, with a reminder before they begin.")),
        settings::section().title("Google").add(steps).into(),
    ];
    if !app.calendars.is_empty() {
        let mut list = settings::section().title(t("Connected"));
        for (index, address) in app.calendars.iter().enumerate() {
            let name = app.calendar_names.get(index).filter(|name| !name.is_empty());
            // the address itself is a secret
            let place = address.split('/').nth(2).unwrap_or_default().to_string();
            list = list.add(
                widget::row::with_children(vec![
                    icon::from_name("x-office-calendar-symbolic").size(20).icon().into(),
                    text::body(name.cloned().unwrap_or(place)).width(Length::Fill).into(),
                    button::destructive(t("Remove")).on_press(Message::Disconnect(index)).into(),
                ])
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        let shown = app.shell.widgets.iter().any(|one| one.kind == look::Kind::Agenda);
        let times = [(0, "Never"), (5, "5 minutes"), (10, "10 minutes"), (30, "30 minutes"), (60, "1 hour")];
        list = list.add(settings::item::builder(t("Remind me before an event")).control(choice(app.shell.remind, &times, Message::Remind)));
        if !shown {
            list = list.add(
                settings::item::builder(t("Next events on the desktop"))
                    .control(button::standard(t("Put it there")).on_press(Message::Widget(look::Kind::Agenda))),
            );
        }
        column.push(list.into());
        let mut next = settings::section().title(t("Next events"));
        for entry in app.agenda.iter().take(12) {
            let day = format!("{} {}.  {}", t(crate::widgets::MONTHS[entry.start.month() as usize - 1]), entry.start.day(), crate::agenda::time(entry));
            next = next.add(settings::item::builder(entry.title.clone()).description(entry.place.clone()).control(text::body(day.trim().to_string())));
        }
        if app.agenda.is_empty() {
            next = next.add(text::body(t(if free { "Nothing in the next weeks" } else { "Looking into it…" })));
        }
        column.extend([
            next.into(),
            web("New event in Google Calendar", "https://calendar.google.com/calendar/u/0/r/eventedit").into(),
        ]);
    }
    widget::column::with_children(column).spacing(20).into()
}

// ---------------------------------------------------------------- glass and motion

fn percent<'a>(
    name: &'static str,
    value: f32,
    most: f32,
    set: impl Fn(f32) -> Glass + 'a,
) -> View<'a> {
    settings::item::builder(t(name))
        .description(format!("{:.0}%", value / most * 100.0))
        .control(
            widget::slider(0.0..=100.0, value / most * 100.0, move |new: f32| {
                Message::Glass(set(new / 100.0 * most))
            })
            .on_release(Message::GlassTheme)
            .width(280),
        )
        .into()
}

fn glass(app: &Center) -> View<'_> {
    let now = app.glass;
    let presets = look::GLASSES
        .iter()
        .map(|(name, preset)| {
            let new = now.with_glass_of(*preset);
            let look = current_look(app);
            // a pane of this very glass, roughly
            let pane = widget::container(widget::space().width(120).height(64)).class(
                theme::Container::custom(move |_| {
                    let clear = Color { a: 0.75 - preset.clear * 0.7, ..Color::WHITE };
                    widget::container::Style {
                        background: Some(Background::from(
                            Linear::new(Radians(2.4))
                                .add_stop(0.0, clear)
                                .add_stop(0.5, Color { a: 0.35, ..color(look.accent) })
                                .add_stop(1.0, Color { a: 0.55, ..color(look.second) }),
                        )),
                        border: Border {
                            radius: 18.0.into(),
                            width: 1.0 + preset.highlight,
                            color: Color { a: 0.25 + 0.6 * preset.highlight, ..Color::WHITE },
                        },
                        ..Default::default()
                    }
                }),
            );
            tile(
                widget::column::with_children(vec![pane.into(), text::heading(t(name)).into()])
                    .spacing(8)
                    .width(120),
                now == new,
                Message::GlassPreset(new),
            )
        })
        .collect();
    let sliders = settings::section()
        .title(t("By hand"))
        .add(percent("Refraction at the edges", now.refraction, 80.0, move |v| Glass { refraction: v, ..now }))
        .add(percent("Width of the edge", now.rim, 60.0, move |v| Glass { rim: v, ..now }))
        .add(percent("Rainbow edge", now.dispersion, 1.0, move |v| Glass { dispersion: v, ..now }))
        .add(percent("Light on the edge", now.highlight, 1.0, move |v| Glass { highlight: v, ..now }))
        .add(percent("Light that follows the pointer", now.light, 1.0, move |v| Glass { light: v, ..now }))
        .add(percent("Waves at a touch", now.waves, 1.0, move |v| Glass { waves: v, ..now }))
        .add(percent("Colours behind the glass", now.saturation, 2.0, move |v| Glass { saturation: v, ..now }))
        .add(percent("Grain", now.grain, 0.1, move |v| Glass { grain: v, ..now }))
        .add(percent("Blur", now.blur as f32, 13.0, move |v| Glass { blur: v.round() as u8, ..now }))
        .add(percent("Clearness", now.clear, 0.85, move |v| Glass { clear: v, ..now }));
    widget::column::with_children(vec![
        title(t("Glass and surfaces"), t("Liquid glass, frosted, clear or plain solid: this window shows what you pick.")),
        tiles(presets),
        sliders.into(),
    ])
    .spacing(20)
    .into()
}

fn motion(app: &Center) -> View<'_> {
    let look = current_look(app);
    let time = (app.now - app.started).as_secs_f32();
    let now = app.glass;
    let stage = move |name: &'static str, show: Show, chosen: bool, new: Glass| {
        tile(
            widget::column::with_children(vec![
                Canvas::new(Stage { show, look, time }).width(150).height(94).into(),
                text::body(t(name)).into(),
            ])
            .spacing(6)
            .width(150),
            chosen,
            Message::Glass(new),
        )
    };
    let pick = |chosen: look::Effect, set: fn(Glass, look::Effect) -> Glass| {
        tiles(
            look::EFFECTS
                .iter()
                .map(|(effect, name)| stage(name, Show::Window(*effect), chosen == *effect, set(now, *effect)))
                .collect(),
        )
    };
    let speeds = settings::section()
        .add(
            settings::item::builder(t("Speed"))
                .description(format!("{:.1}×", now.speed))
                .control(
                    widget::slider(0.25..=3.0, now.speed, move |speed| Message::Glass(Glass { speed, ..now }))
                        .step(0.05f32)
                        .width(280),
                ),
        )
        .add(
            settings::item::builder(t("Menus and panels spring open"))
                .toggler(now.popups, move |popups| Message::Glass(Glass { popups, ..now })),
        )
        .add(
            settings::item::builder(t("Liquid menus"))
                .description(t("How much menus and the drop stretch, swing and melt together"))
                .control(
                    widget::slider(0.0..=1.0, now.flow, move |flow| Message::Glass(Glass { flow, ..now }))
                        .step(0.05f32)
                        .width(280),
                ),
        )
        .add(
            settings::item::builder(t("Wobbly windows"))
                .description(t("Dragged windows swing like jelly"))
                .toggler(now.wobble > 0.0, move |on| {
                    Message::Glass(Glass { wobble: if on { 0.6 } else { 0.0 }, ..now })
                }),
        );
    let speeds = if now.wobble > 0.0 {
        speeds.add(
            settings::item::builder(t("Softness")).description(format!("{:.0}%", now.wobble * 100.0)).control(
                widget::slider(0.1..=1.0, now.wobble, move |wobble| Message::Glass(Glass { wobble, ..now }))
                    .step(0.05f32)
                    .width(280),
            ),
        )
    } else {
        speeds
    };
    widget::column::with_children(vec![
        title(t("Animations"), t("How windows come and go")),
        settings::section().add(
            settings::item::builder(t("Reduced effects"))
                .description(t("Pause blur, wobble and opening effects. Your settings are saved."))
                .control(button::standard(if app.can_restore { t("Restore effects") } else { t("Reduce effects") })
                    .on_press_maybe(app.job.is_none().then_some(Message::ReduceEffects(!app.can_restore)))),
        ).into(),
        widget::row::with_children(
            look::MOODS
                .iter()
                .enumerate()
                .map(|(index, mood)| {
                    let new = now.in_mood(index);
                    let button = if new == now { button::suggested(t(mood.0)) } else { button::standard(t(mood.0)) };
                    button.on_press(Message::Glass(new)).into()
                })
                .collect::<Vec<_>>(),
        )
        .spacing(8)
        .wrap()
        .into(),
        speeds.into(),
        text::title4(t("Opening")).into(),
        pick(now.open, |glass, open| Glass { open, ..glass }),
        text::title4(t("Closing")).into(),
        pick(now.close, |glass, close| Glass { close, ..glass }),
        text::title4(t("Minimising")).into(),
        tiles(vec![
            stage("Genie", Show::Genie, now.minimize == Minimize::Genie, Glass { minimize: Minimize::Genie, ..now }),
            stage("Drain", Show::Drain, now.minimize == Minimize::Drain, Glass { minimize: Minimize::Drain, ..now }),
            stage("Zoom", Show::Zoom, now.minimize == Minimize::Zoom, Glass { minimize: Minimize::Zoom, ..now }),
        ]),
    ])
    .spacing(18)
    .into()
}

fn cursor(app: &Center) -> View<'_> {
    let (name, size) = &app.cursor;
    let size = *size;
    let list = look::CURSORS
        .iter()
        .map(|(id, label)| {
            let picture: View<'_> = icon::icon(icon::from_path(
                format!("/usr/share/ween/cursors/{id}.svg").into(),
            ))
            .size(72)
            .into();
            tile(
                widget::column::with_children(vec![
                    widget::container(picture).center_x(150).center_y(96).into(),
                    text::heading(*label).into(),
                ])
                .spacing(6)
                .align_x(Alignment::Center)
                .width(150),
                name == id,
                Message::Cursor((*id).into(), size),
            )
        })
        .collect();
    let chosen = name.clone();
    widget::column::with_children(vec![
        title(t("Pointer"), t("Shape and size")),
        tiles(list),
        settings::section()
            .add(
                settings::item::builder(t("Size")).description(format!("{size} px")).control(
                    widget::slider(16..=96, size, move |size| Message::Cursor(chosen.clone(), size))
                        .step(2u32)
                        .width(280),
                ),
            )
            .into(),
    ])
    .spacing(20)
    .into()
}

// ---------------------------------------------------------------- games

fn games(app: &Center) -> View<'_> {
    let row = |name: &'static str, about: &'static str, control: View<'static>| {
        settings::item::builder(name).description(about).control(control)
    };
    let epic: View<'static> = match system::epic_entry() {
        Some(entry) => button::suggested(t("Open")).on_press(Message::Open(entry)).into(),
        None => button::suggested(t("Install"))
            .on_press_maybe(app.job.is_none().then_some(Message::Epic))
            .into(),
    };
    let stores = settings::section()
        .title(t("Game stores"))
        .add(row(
            "Steam",
            t("Windows games run through Proton"),
            button::suggested(t("Open")).on_press(Message::Start("steam", &[])).into(),
        ))
        .add(row("Epic Games", t("Open the Epic Games Launcher"), epic))
        .add(row(
            "Ween Store",
            t("Heroic, Lutris, Minecraft and thousands more"),
            button::standard(t("Open")).on_press(Message::Start("cosmic-store", &[])).into(),
        ))
        .add(row(
            ".exe",
            t("Open an EXE or MSI with Wine or Proton"),
            button::standard(t("Choose a file")).on_press_maybe(app.job.is_none().then_some(Message::Choose)).into(),
        ));
    let now = app.glass;
    let speed = settings::section()
        .title(t("Speed"))
        .add(
            settings::item::builder(t("Everything for the game"))
                .description(t("While a game fills the screen, the processor runs at full speed and the desktop rests."))
                .toggler(now.games, move |games| Message::Glass(Glass { games, ..now })),
        )
        .add(row(
            t("Display"),
            t("Refresh rate, variable refresh and scaling"),
            button::standard(t("Open")).on_press(Message::Start("cosmic-settings", &["displays"])).into(),
        ))
        .add(row(
            "Ween Studio",
            t("Record and stream. In games, Super+Alt+R records and Super+Alt+C saves the last moments."),
            button::standard(t("Open")).on_press(Message::Start("ween-studio", &[])).into(),
        ));
    let checks = &app.checks;
    let ready = checks.iter().all(|(_, good)| *good);
    let mut list = settings::section().title(t("What Fortnite's anti-cheat asks for"));
    for &(name, good) in checks {
        let mark = if good { "emblem-ok-symbolic" } else { "dialog-warning-symbolic" };
        list = list.add(settings::item(t(name), icon::from_name(mark).size(18)));
    }
    let mut column = vec![
        title(t("Games"), t("Steam, Epic and Windows programs, ready to play.")),
        stores.into(),
        speed.into(),
        list.add(settings::item(t("Easy Anti-Cheat · Linux"), icon::from_name(
            if app.eac_active { "emblem-ok-symbolic" } else { "dialog-warning-symbolic" }).size(18)))
            .add(text::body(t("Error 209? Close Epic first. With your permission, Epic’s installer downloads and installs the Linux service as administrator.")))
            .add(widget::row::with_children(vec![
                button::suggested(t("Install or repair Easy Anti-Cheat"))
                    .on_press_maybe(app.job.is_none().then_some(Message::Root(Job::Eac, "eac-install"))).into(),
                button::standard("easy.ac").on_press(Message::Start("xdg-open", &["https://www.easy.ac/support/articles#linux-setup"])).into(),
            ]).spacing(8).wrap()).into(),
    ];
    if !ready {
        column.push(
            text::caption(t("Secure Boot, the TPM and memory protection are switched on in the computer's own setup (BIOS), usually with Del or F2 right after power on."))
                .into(),
        );
    }
    widget::column::with_children(column).spacing(20).into()
}

// ---------------------------------------------------------------- files that can be installed

fn kind_text(kind: Kind) -> &'static str {
    match kind {
        Kind::AppImage | Kind::App => t("This is an app. It gets its own icon among the others."),
        Kind::Program => t("This is a program that runs from where it is. After the first time a double click starts it at once."),
        Kind::Rpm => t("This is a system package. Your password is needed."),
        Kind::Flatpak => t("This is a Flatpak app."),
        Kind::Windows => t("Windows program"),
        Kind::Fonts => t("These are fonts."),
        Kind::Icons => t("This is an icon or pointer theme."),
        Kind::Source => t("This is source code, not a finished app. It can only be unpacked."),
        Kind::Files => t("There is nothing to install in it. It can be unpacked."),
    }
}

fn apps(app: &Center) -> View<'_> {
    let free = app.job.is_none();
    let main: View<'_> = if let Some(found) = &app.found {
        let picture = match &found.icon {
            Some(path) => icon::icon(icon::from_path(path.clone())).size(72),
            None => icon::from_name("application-x-executable").size(72).icon(),
        };
        let unpacks = matches!(found.kind, Kind::Source | Kind::Files);
        let mut actions = widget::row::with_capacity(2).spacing(10);
        if found.direct_exe() {
            actions = actions.push(button::suggested(t("Run now")).on_press_maybe(free.then_some(Message::RunOnce)));
        }
        let program = found.kind == Kind::Program;
        if program {
            actions = actions
                .push(button::suggested(t("Run now")).on_press_maybe(free.then_some(Message::RunProgram(false))))
                .push(button::standard(t("Run in a terminal")).on_press_maybe(free.then_some(Message::RunProgram(true))));
        }
        let label = t(if unpacks { "Unpack" } else if program { "Add to menu" } else { "Install" });
        let install = if found.direct_exe() || program { button::standard(label) } else { button::suggested(label) };
        let mut column = widget::column::with_children(vec![
            picture.into(),
            text::title2(found.name.clone()).into(),
            text::caption(format!(
                "{} · {:.1} MB",
                found.file.file_name().unwrap_or_default().to_string_lossy(),
                found.size as f64 / 1e6
            ))
            .into(),
        ])
        .spacing(12)
        .align_x(Alignment::Center)
        .width(Length::Fill);
        if found.kind == Kind::Windows {
            let engine = |choice, label| {
                let button = if app.engine == choice { button::suggested(label) } else { button::standard(label) };
                button.on_press_maybe(free.then_some(Message::Engine(choice)))
            };
            column = column
                .push(widget::row::with_capacity(2).spacing(8)
                    .push(engine(Engine::Wine, "Wine"))
                    .push(engine(Engine::Proton, "Proton")))
                .push(text::caption(if app.engine == Engine::Proton {
                    t("For games. The first launch needs an internet connection.")
                } else {
                    t("For Windows apps and installers. Some programs may not work.")
                }));
        } else {
            column = column.push(text::body(kind_text(found.kind)));
        }
        column = column
            .push(text::caption(t("Only install what you trust: an app can reach your files.")))
            .push(actions.push(install.on_press_maybe(free.then_some(Message::Install))));
        if program {
            column = column.push(text::caption(t("The shortcut points to this file. Keep the folder in place.")));
        }
        if found.direct_exe() {
            column = column
                .push(button::standard(t("Add to menu")).on_press_maybe(free.then_some(Message::PinWindows)))
                .push(text::caption(t("The shortcut points to this file. Keep the folder in place.")));
        }
        if !app.single {
            column = column.push(button::standard(t("Another file")).on_press_maybe(free.then_some(Message::Choose)));
        }
        column.into()
    } else if let Some(done) = &app.done {
        let mut column = vec![
            icon::from_name("emblem-ok-symbolic").size(64).into(),
            text::title2(done.name.clone()).into(),
            text::body(t("It is ready.")).into(),
        ];
        if let Some(path) = &done.opens {
            column.push(button::suggested(t("Open")).on_press(Message::Open(path.clone())).into());
        }
        widget::column::with_children(column)
            .spacing(12)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into()
    } else {
        let about = if free { t("Whatever you downloaded, open it here or double-click it.") } else { t("Looking into it…") };
        widget::column::with_children(vec![
            icon::from_name("folder-download-symbolic").size(56).into(),
            text::title3(about).into(),
            text::caption("tar.gz · tar.xz · zip · 7z · AppImage · deb · rpm · flatpakref · exe · msi").into(),
            button::suggested(t("Choose a file"))
                .on_press_maybe(free.then_some(Message::Choose))
                .into(),
        ])
        .spacing(12)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    };
    let mut column = vec![card(widget::container(main).padding(20).width(Length::Fill))];
    if !app.single && !app.installed.is_empty() {
        let mut list = settings::section().title(t("Installed from files"));
        for (index, entry) in app.installed.iter().enumerate() {
            let picture = match &entry.icon {
                Some(path) => icon::icon(icon::from_path(path.clone())).size(32),
                None => icon::from_name("application-x-executable").size(32).icon(),
            };
            list = list.add(
                widget::row::with_children(vec![
                    picture.into(),
                    text::body(entry.name.clone()).width(Length::Fill).into(),
                    button::standard(t("Open")).on_press(Message::Open(entry.entry.clone())).into(),
                    button::destructive(t("Remove")).on_press(Message::Remove(index)).into(),
                ])
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        column.push(list.into());
    }
    widget::column::with_children(column).spacing(20).into()
}

// ---------------------------------------------------------------- drivers and updates

fn drivers(app: &Center) -> View<'_> {
    let mut list = settings::section().title(t("Graphics"));
    let mut nvidia = false;
    for card in &app.cards {
        let name = match card.maker {
            Maker::Amd => "AMD Radeon",
            Maker::Intel => "Intel",
            Maker::Nvidia => "NVIDIA",
            Maker::Other => "GPU",
        };
        nvidia |= card.maker == Maker::Nvidia && card.driver != "nvidia";
        let about = match (card.maker, card.driver.as_str()) {
            (Maker::Nvidia, "nvidia") => t("NVIDIA's own driver is in use"),
            (Maker::Nvidia, _) => t("The open driver is in use, games run faster with NVIDIA's own"),
            _ => t("Its driver is part of the system"),
        };
        list = list.add(
            settings::item::builder(name).description(about).control(text::body(card.driver.clone())),
        );
    }
    let free = app.job.is_none();
    let mut column = vec![
        title(t("Drivers"), t("AMD, Intel and most other hardware needs nothing. NVIDIA's own driver is one click.")),
        list.into(),
    ];
    if nvidia {
        column.push(card(
            widget::column::with_children(vec![
                text::heading(t("NVIDIA's own driver")).into(),
                text::body(t("With Secure Boot on, the next start shows a blue screen once: choose Enroll MOK, Continue, Yes, and type the password: ween")).into(),
                button::suggested(t("Install"))
                    .on_press_maybe(free.then_some(Message::Root(Job::Nvidia, "nvidia")))
                    .into(),
            ])
            .spacing(10),
        ));
    }
    let fast = std::path::Path::new("/etc/ween/usb-fast").exists();
    let usb_action = if fast { t("Restore standard USB startup") } else { t("Try faster USB startup") };
    column.push(
        settings::section().title(t("USB"))
            .add(text::body(t("Only for slow USB detection at boot. Skips the alternate detection method until login. Some keyboards or drives may need standard mode. Applies after a restart.")))
            .add(button::standard(usb_action).on_press_maybe(free.then_some(Message::Root(Job::UsbBoot, "usb-boot"))))
            .into(),
    );
    column.push(
        settings::section()
            .title(t("Firmware"))
            .add(
                settings::item::builder(t("Mainboard, SSD and device firmware"))
                    .description(t("From the makers themselves, through LVFS"))
                    .control(
                        button::standard(t("Update"))
                            .on_press_maybe(free.then_some(Message::Root(Job::Firmware, "firmware"))),
                    ),
            )
            .into(),
    );
    widget::column::with_children(column).spacing(20).into()
}

fn updates(app: &Center) -> View<'_> {
    let free = app.job.is_none();
    let head = if app.updates.is_empty() {
        t("Everything is up to date")
    } else if app.updates[0].ween {
        t("A new version of Ween OS is here")
    } else {
        t("Updates are waiting")
    };
    let mut buttons = vec![
        button::standard(t("Look for updates"))
            .on_press_maybe(free.then_some(Message::Root(Job::Check, "check-updates")))
            .into(),
    ];
    if !app.updates.is_empty() {
        buttons.insert(
            0,
            button::suggested(t("Update everything"))
                .on_press_maybe(free.then_some(Message::Root(Job::Update, "update")))
                .into(),
        );
    }
    let mut column = vec![
        title(head, t("The system looks for new versions by itself and tells you.")),
        widget::row::with_children(buttons).spacing(10).into(),
    ];
    if !app.updates.is_empty() {
        let mut list = settings::section();
        for update in app.updates.iter().take(200) {
            let name = if update.ween { format!("★ {}", update.name) } else { update.name.clone() };
            list = list.add(settings::item(name, text::body(update.version.clone())));
        }
        column.push(list.into());
    }
    if let Some(saved) = system::saved() {
        let (name, answer) = match saved {
            Saved::From(date) => (format!("{} {date}", t("Saved state:")), t("Go back to it")),
            Saved::Running => (t("The saved state is running").into(), t("Keep it")),
        };
        let button = button::standard(answer).on_press_maybe(free.then_some(Message::Root(Job::Undo, "undo")));
        let about = t("Before every update the system saves itself, and the start menu offers it too. Your own files are never touched.");
        column.push(
            settings::section()
                .title(t("If an update went wrong"))
                .add(settings::item::builder(name).description(about).control(button))
                .into(),
        );
    }
    widget::column::with_children(column).spacing(20).into()
}
