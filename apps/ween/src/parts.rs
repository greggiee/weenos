//! What the Center and the Studio have in common: tiles, cards, and how programs are started.

use std::process::{Command, Stdio};

use cosmic::{
    Element, Theme,
    iced::{Border, Color, Length},
    theme,
    widget::{self, button, text},
};


/// How this program draws; the programs that it starts must not inherit that.
const DRAWING: [&str; 3] = ["ICED_BACKEND", "WGPU_BACKEND", "ICED_PRESENT_MODE"];

/// Small things are drawn by the processor: no graphics driver to load, a hundred megabytes less.
/// Large ones by the graphics card, but only through Vulkan: with OpenGL the toolkit shows just the
/// last of several drawings. Without real Vulkan it falls back to the processor by itself.
/// Nothing waits for the screen in there: the next picture is asked for when the last one was shown.
pub fn draw_with(processor: bool) {
    let wanted = if processor { ["tiny-skia", "", ""] } else { ["", "vulkan", "no_vsync"] };
    for (name, value) in DRAWING.into_iter().zip(wanted) {
        if !value.is_empty() && std::env::var_os(name).is_none() {
            // SAFETY: called first thing, nothing else runs yet
            unsafe { std::env::set_var(name, value) };
        }
    }
}

pub fn apart(command: &mut Command) -> &mut Command {
    DRAWING.into_iter().fold(command, |command, name| command.env_remove(name))
}

pub fn start(program: &str, arguments: &[&str]) {
    let child = apart(&mut Command::new(program))
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        std::thread::spawn(move || child.wait());
    }
}

/// The heading of a page.
pub fn title<'a, M: 'static>(name: &'a str, about: &'a str) -> Element<'a, M> {
    widget::column::with_children(vec![text::title2(name).into(), text::body(about).into()])
        .spacing(4)
        .into()
}

pub fn card<'a, M: 'static>(inside: impl Into<Element<'a, M>>) -> Element<'a, M> {
    widget::container(inside)
        .padding(18)
        .width(Length::Fill)
        .class(theme::Container::custom(|theme| {
            let cosmic = theme.cosmic();
            let ink = Color::from(cosmic.on_bg_color());
            widget::container::Style {
                background: Some(Color { a: 0.07, ..ink }.into()),
                border: Border {
                    radius: cosmic.corner_radii.radius_m.into(),
                    width: 1.0,
                    color: Color { a: 0.10, ..ink },
                },
                ..Default::default()
            }
        }))
        .into()
}

/// A tile to choose from; the chosen one glows.
pub fn tile<'a, M: Clone + 'static>(inside: impl Into<Element<'a, M>>, chosen: bool, message: M) -> Element<'a, M> {
    tile_of(Length::Shrink, inside, chosen, message)
}

/// The same, as wide as its place.
pub fn wide<'a, M: Clone + 'static>(inside: impl Into<Element<'a, M>>, chosen: bool, message: M) -> Element<'a, M> {
    tile_of(Length::Fill, inside, chosen, message)
}

fn tile_of<'a, M: Clone + 'static>(
    width: Length,
    inside: impl Into<Element<'a, M>>,
    chosen: bool,
    message: M,
) -> Element<'a, M> {
    let style = move |lift: f32| {
        move |_focused: bool, theme: &Theme| {
            let cosmic = theme.cosmic();
            let ink = Color::from(cosmic.on_bg_color());
            let accent = Color::from(cosmic.accent_color());
            let mut style = button::Style::new();
            style.background = Some(if chosen {
                Color { a: 0.22 + lift, ..accent }.into()
            } else {
                Color { a: 0.06 + lift, ..ink }.into()
            });
            style.border_radius = cosmic.corner_radii.radius_m.into();
            style.border_width = if chosen { 2.0 } else { 1.0 };
            style.border_color = if chosen { accent } else { Color { a: 0.12, ..ink } };
            style.text_color = Some(ink);
            style.icon_color = Some(ink);
            style
        }
    };
    button::custom(inside)
        .padding(10)
        .width(width)
        .class(theme::Button::Custom {
            active: Box::new(style(0.0)),
            disabled: Box::new(move |theme| style(0.0)(false, theme)),
            hovered: Box::new(style(0.08)),
            pressed: Box::new(style(0.14)),
        })
        .on_press(message)
        .into()
}

pub fn tiles<'a, M: Clone + 'static>(list: Vec<Element<'a, M>>) -> Element<'a, M> {
    widget::flex_row(list).row_spacing(14).column_spacing(14).into()
}
