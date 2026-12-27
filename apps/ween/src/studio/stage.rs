//! What lies over the picture: frames to move and resize sources with, and small drawings.

use cosmic::{
    Renderer, Theme,
    iced::{
        Color, Event, Pixels, Point, Rectangle, Size, alignment, border, keyboard, mouse,
        widget::{Action, canvas},
    },
};

use canvas::{Fill, Frame, Geometry, Path, Program, Stroke, Text, gradient::Linear};

use crate::{
    Message, edit,
    project::{Item, Kind, Project, keep, snap},
};

const HANDLE: f32 = 7.0;
/// Things that are nearer than this many pixels stick to each other.
const REACH: f32 = 12.0;

pub struct Stage<'a> {
    pub project: &'a Project,
    pub selected: Option<u32>,
    /// Seconds until the recording begins
    pub count: Option<u64>,
}

#[derive(Clone, Copy)]
enum Grab {
    Move,
    /// Which sides follow the mouse: right, bottom
    Corner(bool, bool),
}

struct Held {
    grab: Grab,
    from: Point,
    item: Item,
    /// Only texts have one
    letters: Option<f32>,
}

#[derive(Default)]
pub struct Hand {
    held: Option<Held>,
    shift: bool,
    /// Where the mouse was when it last moved: `cursor` may be ahead of the events
    mouse: Option<Point>,
    /// The lines that something sticks to now
    lines: (Option<f32>, Option<f32>),
}

/// Where the 16:9 picture is in this place.
pub fn picture(bounds: Size) -> Rectangle {
    let width = bounds.width.min(bounds.height * 16.0 / 9.0);
    let size = Size::new(width, width * 9.0 / 16.0);
    Rectangle::new(Point::new((bounds.width - size.width) / 2.0, (bounds.height - size.height) / 2.0), size)
}

fn on_screen(item: &Item, all: Rectangle) -> Rectangle {
    Rectangle::new(
        Point::new(all.x + item.x * all.width, all.y + item.y * all.height),
        Size::new(item.w * all.width, item.h * all.height),
    )
}

fn corners(at: Rectangle) -> [(Point, bool, bool); 4] {
    let (right, bottom) = (at.x + at.width, at.y + at.height);
    [
        (at.position(), false, false),
        (Point::new(right, at.y), true, false),
        (Point::new(at.x, bottom), false, true),
        (Point::new(right, bottom), true, true),
    ]
}

type Lines = (Vec<f32>, Vec<f32>);

/// The new place of something whose corner is pulled by so much; the other corner stays. The pulled
/// one sticks to lines that are near and stops at the edge of the picture.
fn pull(
    old: Item,
    (right, bottom): (bool, bool),
    by: (f32, f32),
    free: bool,
    lines: &Lines,
    reach: (f32, f32),
) -> (Item, (Option<f32>, Option<f32>)) {
    let way = |far: bool| if far { 1.0 } else { -1.0 };
    let wish = |size: f32, by: f32, far: bool| (size + by * way(far)).max(0.02);
    let (mut w, mut h) = (wish(old.w, by.0, right), wish(old.h, by.1, bottom));
    if !free {
        let scale = (w / old.w).max(h / old.h);
        (w, h) = (old.w * scale, old.h * scale);
    }
    let anchor = (if right { old.x } else { old.x + old.w }, if bottom { old.y } else { old.y + old.h });
    // the length up to the nearest line, and how far that line is, 1 is just out of reach
    let near = |start: f32, size: f32, far: bool, lines: &[f32], reach: f32| {
        let tries = lines.iter().map(|line| (line, (line - start) * way(far)));
        let tries = tries.filter(|(_, long)| *long >= 0.02).map(|(line, long)| (*line, long, (long - size).abs() / reach));
        tries.filter(|(.., off)| *off < 1.0).min_by(|a, b| a.2.total_cmp(&b.2))
    };
    let across = near(anchor.0, w, right, &lines.0, reach.0);
    let down = near(anchor.1, h, bottom, &lines.1, reach.1);
    let room = |start: f32, far: bool| (if far { 1.0 - start } else { start }).max(0.02);
    let room = (room(anchor.0, right), room(anchor.1, bottom));
    if free {
        w = across.map_or(w, |(_, long, _)| long).min(room.0);
        h = down.map_or(h, |(_, long, _)| long).min(room.1);
    } else {
        // only one side can stick to its line, the other follows
        let scale = match (across, down) {
            (Some(x), Some(y)) if y.2 < x.2 => y.1 / old.h,
            (Some(x), _) => x.1 / old.w,
            (None, Some(y)) => y.1 / old.h,
            (None, None) => w / old.w,
        };
        let scale = scale.min(room.0 / old.w).min(room.1 / old.h);
        (w, h) = (old.w * scale, old.h * scale);
    }
    let x = if right { old.x } else { anchor.0 - w };
    let y = if bottom { old.y } else { anchor.1 - h };
    let end = (anchor.0 + w * way(right), anchor.1 + h * way(bottom));
    let met = |lines: &[f32], end: f32| lines.iter().copied().find(|line| (line - end).abs() < 0.0005);
    (Item { x, y, w, h, ..old }, (met(&lines.0, end.0), met(&lines.1, end.1)))
}

impl Stage<'_> {
    fn item(&self, id: u32) -> Option<&Item> {
        self.project.scene().items.iter().find(|item| item.source == id && item.shown)
    }

    /// What the mouse would take hold of.
    fn under(&self, at: Point, all: Rectangle) -> Option<(Grab, Item)> {
        if let Some(item) = self.selected.and_then(|id| self.item(id)).filter(|item| !item.locked) {
            let near = |corner: &(Point, bool, bool)| corner.0.distance(at) < HANDLE * 2.0;
            if let Some((_, right, bottom)) = corners(on_screen(item, all)).into_iter().find(near) {
                return Some((Grab::Corner(right, bottom), *item));
            }
        }
        let inside = |item: &&Item| item.shown && !item.locked && on_screen(item, all).contains(at);
        let front = self.project.scene().items.iter().rev().find(inside)?;
        // what is chosen already can be moved even if something larger covers it
        let chosen = self.selected.and_then(|id| self.item(id)).filter(inside);
        let item = chosen.filter(|item| item.w * item.h <= front.w * front.h).unwrap_or(front);
        Some((Grab::Move, *item))
    }

    /// Every line that something may stick to.
    fn lines(&self, but: u32) -> Lines {
        let (mut across, mut down) = (vec![0.0, 0.5, 1.0], vec![0.0, 0.5, 1.0]);
        for item in self.project.scene().items.iter().filter(|item| item.shown && item.source != but) {
            across.extend([item.x, item.x + item.w]);
            down.extend([item.y, item.y + item.h]);
        }
        (across, down)
    }
}

impl Program<Message, Theme, Renderer> for Stage<'_> {
    type State = Hand;

    fn update(
        &self,
        hand: &mut Hand,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let all = picture(bounds.size());
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                hand.shift = modifiers.shift();
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                cursor.position_over(bounds)?;
                let at = hand.mouse.or(cursor.position())? - (bounds.position() - Point::ORIGIN);
                let Some((grab, item)) = self.under(at, all) else {
                    return Some(Action::publish(Message::Select(None)).and_capture());
                };
                let letters = self.project.source(item.source).and_then(|source| match source.kind {
                    Kind::Text { size, .. } => Some(size),
                    _ => None,
                });
                hand.held = Some(Held { grab, from: at, item, letters });
                Some(Action::publish(Message::Select(Some(item.source))).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                hand.mouse = Some(*position);
                let held = hand.held.as_ref()?;
                let at = cursor.position_from(bounds.position())?;
                let by = ((at.x - held.from.x) / all.width, (at.y - held.from.y) / all.height);
                let mut item = held.item;
                match held.grab {
                    Grab::Move => {
                        (item.x, item.y) = (item.x + by.0, item.y + by.1);
                        hand.lines = (None, None);
                        if !hand.shift {
                            let (across, down) = self.lines(item.source);
                            (item.x, hand.lines.0) = snap(keep(item.x, item.w), item.w, &across, REACH / all.width);
                            (item.y, hand.lines.1) = snap(keep(item.y, item.h), item.h, &down, REACH / all.height);
                        }
                    }
                    Grab::Corner(right, bottom) => {
                        let free = hand.shift && held.letters.is_none();
                        let reach = (REACH / all.width, REACH / all.height);
                        (item, hand.lines) = pull(item, (right, bottom), by, free, &self.lines(item.source), reach);
                    }
                }
                // a text is written larger instead of being stretched
                let letters = held.letters.map(|size| (size * item.h / held.item.h).clamp(8.0, 400.0));
                Some(Action::publish(edit("place", move |project| {
                    let items = &mut project.scene_mut().items;
                    if let Some(old) = items.iter_mut().find(|old| old.source == item.source) {
                        *old = item;
                    }
                    if let (Some(new), Some(source)) = (letters, project.source_mut(item.source))
                        && let Kind::Text { size, .. } = &mut source.kind
                    {
                        *size = new;
                    }
                })))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                hand.held.take()?;
                hand.lines = (None, None);
                Some(Action::publish(Message::Settled))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        hand: &Hand,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let all = picture(bounds.size());
        let accent = Color::from(theme.cosmic().accent_color());
        let outline = |frame: &mut Frame, at: Rectangle, color: Color, width: f32| {
            frame.stroke_rectangle(at.position(), at.size(), Stroke::default().with_color(color).with_width(width));
        };
        let hovered = cursor.position_in(bounds).and_then(|at| self.under(at, all)).map(|(_, item)| item);
        if let Some(item) = hovered.filter(|item| hand.held.is_none() && Some(item.source) != self.selected) {
            outline(&mut frame, on_screen(&item, all), Color { a: 0.6, ..Color::WHITE }, 1.5);
        }
        if let Some(item) = self.selected.and_then(|id| self.item(id)) {
            let at = on_screen(item, all);
            outline(&mut frame, at, accent, 2.0);
            if !item.locked {
                for (corner, ..) in corners(at) {
                    frame.fill(&Path::circle(corner, HANDLE), Color::WHITE);
                    frame.stroke(&Path::circle(corner, HANDLE), Stroke::default().with_color(accent).with_width(3.0));
                }
            }
        }
        let guide = Stroke::default().with_color(accent).with_width(1.0);
        if let Some(x) = hand.lines.0.map(|x| all.x + x * all.width) {
            frame.stroke(&Path::line(Point::new(x, all.y), Point::new(x, all.y + all.height)), guide);
        }
        if let Some(y) = hand.lines.1.map(|y| all.y + y * all.height) {
            frame.stroke(&Path::line(Point::new(all.x, y), Point::new(all.x + all.width, y)), guide);
        }
        if let Some(count) = self.count {
            frame.fill_rectangle(all.position(), all.size(), Color { a: 0.45, ..Color::BLACK });
            frame.fill_text(Text {
                content: count.to_string(),
                position: all.center(),
                color: Color::WHITE,
                size: Pixels(all.height * 0.4),
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Default::default()
            });
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, hand: &Hand, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        let grab = match &hand.held {
            Some(held) => Some(held.grab),
            None => cursor.position_in(bounds).and_then(|at| self.under(at, picture(bounds.size()))).map(|(grab, _)| grab),
        };
        match grab {
            Some(Grab::Move) if hand.held.is_some() => mouse::Interaction::Grabbing,
            Some(Grab::Move) => mouse::Interaction::Grab,
            Some(Grab::Corner(right, bottom)) if right == bottom => mouse::Interaction::ResizingDiagonallyDown,
            Some(Grab::Corner(..)) => mouse::Interaction::ResizingDiagonallyUp,
            None => mouse::Interaction::default(),
        }
    }
}

/// The plan of a scene, small.
pub struct Plan<'a> {
    pub project: &'a Project,
    pub index: usize,
}

impl Program<Message, Theme, Renderer> for Plan<'_> {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let all = Rectangle::with_size(bounds.size());
        frame.fill(&Path::rounded_rectangle(Point::ORIGIN, all.size(), border::radius(6.0)), Color::BLACK);
        for item in self.project.scenes[self.index].items.iter().filter(|item| item.shown) {
            let Some(source) = self.project.source(item.source) else { continue };
            let color = match source.kind {
                Kind::Color { color: [r, g, b] } => Color::from_rgb8(r, g, b),
                Kind::Screen { .. } => Color::from_rgb8(70, 110, 220),
                Kind::Camera { .. } => Color::from_rgb8(236, 104, 152),
                Kind::Image { .. } => Color::from_rgb8(74, 176, 120),
                Kind::Media { .. } => Color::from_rgb8(150, 100, 230),
                Kind::Text { .. } => Color::from_rgb8(240, 180, 70),
                Kind::Chat => Color::from_rgb8(90, 190, 210),
            };
            let Some(at) = on_screen(item, all).intersection(&all) else { continue };
            let round = (at.width.min(at.height) / 2.0 * source.effects.round).max(3.0);
            let path = Path::rounded_rectangle(at.position(), at.size(), border::radius(round));
            let shine = Linear::new(at.position(), Point::new(at.x + at.width, at.y + at.height))
                .add_stop(0.0, Color { a: 0.95 * item.alpha, ..color })
                .add_stop(1.0, Color { a: 0.55 * item.alpha, ..color });
            frame.fill(&path, Fill::from(shine));
        }
        vec![frame.into_geometry()]
    }
}

/// How loud something is.
pub struct Meter {
    pub level: f32,
    pub muted: bool,
}

impl Program<Message, Theme, Renderer> for Meter {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let ink = Color::from(theme.cosmic().on_bg_color());
        let round = border::radius(bounds.height / 2.0);
        let bar = |width: f32| Path::rounded_rectangle(Point::ORIGIN, Size::new(width, bounds.height), round);
        frame.fill(&bar(bounds.width), Color { a: 0.12, ..ink });
        let width = bounds.width * if self.muted { 0.0 } else { self.level };
        if width > bounds.height {
            // the colours belong to the loudness, not to the length of the bar
            let shine = Linear::new(Point::ORIGIN, Point::new(bounds.width, 0.0))
                .add_stop(0.0, Color::from_rgb8(52, 199, 130))
                .add_stop(0.72, Color::from_rgb8(130, 210, 90))
                .add_stop(0.88, Color::from_rgb8(245, 190, 60))
                .add_stop(1.0, Color::from_rgb8(240, 70, 70));
            frame.fill(&bar(width), Fill::from(shine));
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_pulled() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0001, "{a} {b}");
        let old = Item { x: 0.2, y: 0.2, w: 0.4, h: 0.2, ..Default::default() };
        let pull = |old, corner, by, free| super::pull(old, corner, by, free, &Lines::default(), (0.01, 0.01)).0;
        let new = pull(old, (true, true), (0.2, 0.0), false);
        near(new.w, 0.6);
        near(new.h, 0.3);
        near(new.x, 0.2);
        // the upper left corner moves, the lower right one stays
        let new = pull(old, (false, false), (-0.1, -0.1), true);
        near(new.x, 0.1);
        near(new.x + new.w, 0.6);
        near(new.y + new.h, 0.4);
        assert!(pull(old, (true, true), (-9.0, -9.0), true).w > 0.0);
        // it keeps its shape and does not leave the picture
        let new = pull(old, (true, true), (5.0, 0.0), false);
        near(new.x + new.w, 1.0);
        near(new.w / new.h, 2.0);
        // a corner that comes near to a line sticks to it
        let lines = (vec![0.0, 0.5, 1.0], vec![0.0, 0.5, 1.0]);
        let (new, met) = super::pull(old, (true, true), (0.205, 0.0), false, &(vec![0.8], vec![]), (0.01, 0.01));
        near(new.x + new.w, 0.8);
        assert_eq!(met, (Some(0.8), None));
        let (new, met) = super::pull(old, (false, false), (-0.195, -0.193), true, &lines, (0.01, 0.01));
        assert_eq!((new.x, new.y, met), (0.0, 0.0, (Some(0.0), Some(0.0))));
    }

    #[test]
    fn the_picture_is_in_the_middle() {
        let all = picture(Size::new(1000.0, 900.0));
        assert_eq!((all.width, all.height, all.x, all.y), (1000.0, 562.5, 0.0, 168.75));
    }
}
