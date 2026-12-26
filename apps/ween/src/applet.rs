//! What is playing, in the bar. Takes no room while nothing plays.

use cosmic::{
    Application, Core, Element,
    app::Task,
    iced::{core::text::Wrapping, Alignment, Color, Length, Rectangle, Subscription, widget::Canvas, widget::image, window},
    surface::action::{app_popup, destroy_popup},
    theme,
    widget::{self, button, icon, text},
};

use crate::{
    orbit::{Bars, short},
    player::{self, Track},
    text::t,
};

pub struct Playing {
    core: Core,
    popup: Option<window::Id>,
    track: Option<Track>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Track(Option<Track>),
    Player(&'static str),
    Closed(window::Id),
    Surface(cosmic::surface::Action<Message>),
    /// The progress bar moves on.
    Tick,
}

fn color(track: &Track) -> Color {
    let accent = theme::active().cosmic().accent_color().into();
    track.art.as_ref().map_or(accent, |art| art.color)
}

fn popup(app: &Playing) -> Element<'_, Message> {
    let Some(track) = &app.track else { return text::body(t("Nothing is playing")).into() };
    let picture: Element<'_, Message> = match &track.art {
        Some(art) => image(art.handle.clone()).width(320).height(320).border_radius([22.0; 4]).into(),
        None => icon::from_name("multimedia-audio-player-symbolic").size(128).icon().into(),
    };
    let sign = |name: &'static str, size: u16, does: &'static str| {
        button::custom(icon::from_name(name).size(size).icon())
            .padding(10)
            .class(theme::Button::Icon)
            .on_press(Message::Player(does))
    };
    let middle = if track.playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" };
    widget::column::with_children(vec![
        picture,
        text::title4(short(&track.title, 30)).into(),
        text::body(short(&track.artist, 36)).into(),
        widget::progress_bar::determinate_linear(track.progress()).width(320).into(),
        widget::row::with_children(vec![
            sign("media-skip-backward-symbolic", 20, "Previous").into(),
            sign(middle, 28, "PlayPause").into(),
            sign("media-skip-forward-symbolic", 20, "Next").into(),
        ])
        .spacing(12)
        .align_y(Alignment::Center)
        .into(),
    ])
    .spacing(8)
    .padding(20)
    .width(360)
    .align_x(Alignment::Center)
    .into()
}

impl Application for Playing {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "org.weenos.Playing";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, (): ()) -> (Self, Task<Message>) {
        (Self { core, popup: None, track: None }, Task::none())
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::Closed(id))
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut list = vec![player::watch().map(Message::Track)];
        if self.popup.is_some() {
            list.push(cosmic::iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(list)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Track(track) => {
                player::listen(track.as_ref().is_some_and(|track| track.playing));
                self.track = track;
            }
            Message::Player(what) => {
                if let Some(track) = &self.track {
                    let player = track.player.clone();
                    return cosmic::task::future(async move {
                        player::command(player, what).await;
                        Message::Tick
                    });
                }
            }
            Message::Closed(id) if self.popup == Some(id) => self.popup = None,
            Message::Surface(action) => return cosmic::task::message(cosmic::Action::Surface(action)),
            Message::Closed(_) | Message::Tick => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let Some(track) = &self.track else {
            return self.core.applet.autosize_window(widget::space().width(1).height(1)).into();
        };
        let tall = self.core.applet.suggested_size(true).1 as f32 + 4.0;
        let mut parts: Vec<Element<'_, Message>> = Vec::new();
        if let Some(art) = &track.art {
            parts.push(image(art.handle.clone()).width(tall).height(tall).border_radius([tall * 0.25; 4]).into());
        }
        if self.core.applet.is_horizontal() {
            parts.push(self.core.applet.text(short(&track.title, 24)).wrapping(Wrapping::None).into());
        }
        let bars = Bars { count: 5, on: track.playing, color: color(track) };
        parts.push(Canvas::new(bars).width(Length::Fixed(tall)).height(Length::Fixed(tall * 0.8)).into());
        let content: Element<'_, Message> = if self.core.applet.is_horizontal() {
            widget::row::with_children(parts).spacing(8).align_y(Alignment::Center).into()
        } else {
            widget::column::with_children(parts).spacing(6).align_x(Alignment::Center).into()
        };
        let open = self.popup;
        let applet = &self.core.applet;
        let (along, across) = applet.suggested_padding(true);
        let deep = f32::from(applet.suggested_size(true).1 + 2 * across);
        let (content, padding) = if applet.is_horizontal() {
            (widget::layer_container(content).center_y(Length::Fixed(deep)), [0, along])
        } else {
            (widget::layer_container(content).center_x(Length::Fixed(deep)), [along, 0])
        };
        // the button of the library is a square
        let button = button::custom(content).padding(padding).class(theme::Button::AppletIcon);
        let button = button.on_press_with_rectangle(move |offset, bounds| {
            if let Some(id) = open {
                return Message::Surface(destroy_popup(id));
            }
            Message::Surface(app_popup::<Self>(
                |_| Default::default(),
                move |app: &mut Self| {
                    let id = window::Id::unique();
                    app.popup = Some(id);
                    let main = app.core.main_window_id().unwrap();
                    let mut settings = app.core.applet.get_popup_settings(main, id, None, None, None);
                    settings.positioner.anchor_rect = Rectangle {
                        x: (bounds.x - offset.x) as i32,
                        y: (bounds.y - offset.y) as i32,
                        width: bounds.width as i32,
                        height: bounds.height as i32,
                    };
                    settings
                },
                Some(Box::new(|app: &Self| {
                    Element::from(app.core.applet.popup_container(popup(app))).map(cosmic::Action::App)
                })),
            ))
        });
        self.core.applet.autosize_window(button).into()
    }

    fn view_window(&self, _: window::Id) -> Element<'_, Message> {
        widget::space().into()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}
