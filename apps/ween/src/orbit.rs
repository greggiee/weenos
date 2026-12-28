//! The round parts of the Ween mode: the Orbit with every app, and the drop.

use std::{
    f32::consts::{FRAC_PI_2, TAU},
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use cosmic::{
    Renderer, Theme,
    iced::{
        Color, Event, Pixels, Point, Radians, Rectangle, Size, Vector,
        alignment::Vertical,
        core::text::Alignment,
        keyboard::{self, Key, key::Named},
        mouse,
        widget::{Action, canvas},
        window,
    },
};
use canvas::{Frame, Geometry, Path, Program, Stroke, Text, path::arc::Elliptical, path::Arc, stroke};

use crate::{
    finder::{App, Hit, Picture},
    player::{self, BANDS, Track},
};

pub const DISC: f32 = 740.0;
const OUTER: f32 = 292.0;
const INNER: f32 = 182.0;
const HUB: f32 = 108.0;
/// Apps on the outer ring at once.
const SEATS: usize = 14;
const FRAME: Duration = Duration::from_millis(15);

/// Asks for a frame on a beat that all pictures share. If they woke up at different moments, the
/// event loop of iced would never sleep: it keeps an old moment as long as a later one is wanted.
fn beat<M>(now: Instant, frames: u32) -> Action<M> {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    let step = FRAME * frames;
    let passed = now.saturating_duration_since(*START).as_nanos() / step.as_nanos();
    Action::request_redraw_at(*START + step * (passed as u32 + 1))
}

/// A game is running: the desktop holds still and leaves the computer to it.
pub static RESTING: AtomicBool = AtomicBool::new(false);

/// The next frame of something that follows the sound, lazier while it is quiet or drawn by the
/// processor.
fn dance<M>(now: Instant) -> Action<M> {
    static STEP: LazyLock<u32> =
        LazyLock::new(|| if std::env::var_os("ICED_BACKEND").is_some_and(|name| name == "tiny-skia") { 3 } else { 2 });
    let sound = player::sound().iter().any(|level| *level > 0.005);
    beat(now, if RESTING.load(Relaxed) { 64 } else if sound { *STEP } else { 16 })
}

/// A spring that may swing past its goal, exact for steps of any length.
#[derive(Default, Clone, Copy, Debug)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// `pull` is how fast it goes, 1/s, `drag` below 1 lets it swing.
    fn step(&mut self, goal: f32, time: f32, pull: f32, drag: f32) {
        let drag = drag.min(0.99) * pull;
        let swing = (pull * pull - drag * drag).sqrt();
        let left = (-drag * time).exp();
        let (sin, cos) = (swing * time).sin_cos();
        let (x, v) = (self.at - goal, self.speed);
        self.at = goal + left * (x * cos + (v + drag * x) * sin / swing);
        self.speed = left * (v * cos - (drag * v + pull * pull * x) * sin / swing);
        // a hair away it is there, or it would never rest
        if (self.at - goal).abs() < 0.001 && self.speed.abs() < 0.01 {
            *self = Self { at: goal, speed: 0.0 };
        }
    }

    fn rests(&self, goal: f32) -> bool {
        self.at == goal
    }
}

#[derive(Clone, Debug)]
pub enum Touch {
    App(usize),
    Hit(u32),
    Type(String),
    First,
    Hub,
    Close,
}

pub struct Orbit<'a> {
    pub apps: &'a [App],
    /// Open windows, or what was found.
    pub hits: &'a [Hit],
    pub query: &'a str,
    pub track: Option<&'a Track>,
    pub time: String,
    pub date: String,
    pub hint: &'static str,
    /// How fast it moves, 1 is normal.
    pub pace: f32,
    /// Something to draw behind, for themes without glass.
    pub ground: Color,
    pub ink: Color,
    pub accent: Color,
}

#[derive(Default)]
pub struct Motion {
    born: Option<Instant>,
    searching: bool,
    /// Which app sits on top of the ring, and where it wants to be.
    turn: Spring,
    goal: f32,
    seen: Option<Instant>,
    hover: Option<Seat>,
    /// The arrow keys chose last, not the pointer.
    keys: bool,
    /// The drop of light that runs from bubble to bubble, and how bright it is.
    bead: [Spring; 2],
    lit: Spring,
    /// The pointer as the bubbles feel it, they swell around it.
    feel: [Spring; 2],
    near: Spring,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seat {
    App(usize),
    Hit(usize),
    Hub,
}

fn spring(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (-5.2 * t).exp() * (6.4 * t).cos() * (1.0 - t).powf(0.35)
}

fn on_ring(middle: Point, radius: f32, angle: f32) -> Point {
    middle + Vector::new(angle.cos(), angle.sin()) * radius
}

struct Bubble {
    seat: Seat,
    at: Point,
    size: f32,
    /// 0 at the seam where the ring begins and ends.
    seen: f32,
}

impl Orbit<'_> {
    fn searching(&self) -> bool {
        !self.query.is_empty()
    }

    fn bubbles(&self, motion: &Motion, size: Size) -> Vec<Bubble> {
        let middle = Point::new(size.width / 2.0, size.height / 2.0);
        let age = motion.born.map_or(1.0, |born| born.elapsed().as_secs_f32());
        // one after the other they fly out of the middle
        let out = |order: usize| spring((age * self.pace - order as f32 * 0.012) / 0.56);
        let mut list = Vec::new();
        if self.searching() {
            let count = self.hits.len().min(SEATS);
            for i in 0..count {
                let go = out(i);
                let angle = -FRAC_PI_2 + i as f32 / SEATS as f32 * TAU - (1.0 - go) * 0.7;
                let at = on_ring(middle, OUTER * (0.6 + 0.4 * go), angle);
                list.push(Bubble { seat: Seat::Hit(i), at, size: 66.0, seen: go.clamp(0.0, 1.0) });
            }
            return list;
        }
        let windows = self.hits.len().min(8);
        for i in 0..windows {
            let angle = -FRAC_PI_2 + (i as f32 - (windows - 1) as f32 / 2.0) * 0.62;
            let go = out(i);
            list.push(Bubble {
                seat: Seat::Hit(i),
                at: on_ring(middle, INNER * go, angle - (1.0 - go) * 1.2),
                size: 52.0,
                seen: go.clamp(0.0, 1.0),
            });
        }
        let ring = self.apps.len().max(SEATS) as f32;
        for i in 0..self.apps.len() {
            // the shortest way around from the app on top
            let mut away = (i as f32 - motion.turn.at).rem_euclid(ring);
            if away > ring / 2.0 {
                away -= ring;
            }
            let seam = SEATS as f32 / 2.0 - away.abs();
            let seen = if ring as usize == SEATS { 1.0 } else { seam.clamp(0.0, 1.0) };
            if seen <= 0.0 {
                continue;
            }
            let go = out((away + SEATS as f32 / 2.0).max(0.0) as usize);
            let angle = -FRAC_PI_2 + away / SEATS as f32 * TAU;
            list.push(Bubble {
                seat: Seat::App(i),
                at: on_ring(middle, OUTER * go, angle + (1.0 - go) * 1.6),
                size: 66.0 * (0.5 + 0.5 * seen),
                seen: seen * go.clamp(0.0, 1.0),
            });
        }
        list
    }

    fn under(&self, motion: &Motion, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Seat> {
        let at = cursor.position_in(bounds)?;
        let middle = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        if at.distance(middle) < HUB {
            return Some(Seat::Hub);
        }
        self.bubbles(motion, bounds.size())
            .into_iter()
            .find(|bubble| bubble.seen > 0.5 && bubble.at.distance(at) < bubble.size * 0.72)
            .map(|bubble| bubble.seat)
    }

    /// What Enter opens, and where the drop of light lies.
    fn chosen(&self, motion: &Motion) -> Option<Seat> {
        if self.searching() && motion.hover.is_none() {
            return (!self.hits.is_empty()).then_some(Seat::Hit(0));
        }
        if !motion.keys {
            return motion.hover;
        }
        let top = motion.goal.round().rem_euclid(self.apps.len().max(SEATS) as f32) as usize;
        (top < self.apps.len()).then_some(Seat::App(top))
    }

    fn named(&self, seat: Option<Seat>) -> Option<(&str, &str)> {
        match seat? {
            Seat::App(i) => Some((&self.apps.get(i)?.name, "")),
            Seat::Hit(i) => self.hits.get(i).map(|hit| (hit.name.as_str(), hit.about.as_str())),
            Seat::Hub => None,
        }
    }
}

fn write(frame: &mut Frame, what: &str, at: Point, size: f32, wide: f32, color: Color) {
    frame.fill_text(Text {
        content: what.into(),
        position: at,
        max_width: wide,
        color,
        size: Pixels(size),
        align_x: Alignment::Center,
        align_y: Vertical::Center,
        ..Default::default()
    });
}

/// Cuts a name to what fits below a bubble.
pub fn short(name: &str, most: usize) -> String {
    if name.chars().count() <= most {
        return name.into();
    }
    let cut: String = name.chars().take(most - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Bars around a circle that dance to the sound.
fn rays(frame: &mut Frame, middle: Point, radius: f32, long: f32, color: Color) {
    let sound = player::sound();
    let count = BANDS * 2;
    for i in 0..count {
        // low notes below, mirrored on both sides
        let band = if i < BANDS { i } else { count - 1 - i };
        let angle = FRAC_PI_2 + (i as f32 + 0.5) / count as f32 * TAU;
        let level = sound[band];
        let from = on_ring(middle, radius, angle);
        let to = on_ring(middle, radius + 2.0 + level * long, angle);
        frame.stroke(
            &Path::line(from, to),
            Stroke {
                width: radius * 0.045,
                line_cap: stroke::LineCap::Round,
                ..Stroke::default().with_color(color.scale_alpha(0.35 + 0.65 * level))
            },
        );
    }
}

fn part_of_circle(frame: &mut Frame, middle: Point, radius: f32, share: f32, width: f32, color: Color) {
    let path = Path::new(|path| {
        path.arc(Arc {
            center: middle,
            radius,
            start_angle: Radians(-FRAC_PI_2),
            end_angle: Radians(-FRAC_PI_2 + TAU * share.clamp(0.0, 1.0)),
        });
    });
    let stroke = Stroke { width, line_cap: stroke::LineCap::Round, ..Stroke::default().with_color(color) };
    frame.stroke(&path, stroke);
}

fn cover(frame: &mut Frame, track: &Track, middle: Point, radius: f32, opacity: f32) {
    let Some(art) = &track.art else { return };
    let corner = Point::new(middle.x - radius, middle.y - radius);
    let place = Rectangle::new(corner, Size::new(radius * 2.0, radius * 2.0));
    let picture = cosmic::iced::core::image::Image {
        border_radius: radius.into(),
        ..cosmic::iced::core::image::Image::new(art.handle.clone()).opacity(opacity)
    };
    frame.draw_image(place, picture);
}

impl Program<Touch, Theme, Renderer> for Orbit<'_> {
    type State = Motion;

    fn update(
        &self,
        motion: &mut Motion,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Touch>> {
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if motion.born.is_none() || motion.searching != self.searching() {
                    motion.born = Some(*now);
                    motion.searching = self.searching();
                }
                let time = motion.seen.map_or(0.0, |seen| (*now - seen).as_secs_f32().min(0.05)) * self.pace;
                motion.seen = Some(*now);
                // a dial with weight: it swings into its place
                motion.turn.step(motion.goal, time, 11.5, 0.72);
                if !motion.keys {
                    motion.hover = self.under(motion, bounds, cursor);
                }
                let mut rests = motion.turn.rests(motion.goal);

                let chosen = self.chosen(motion).filter(|seat| *seat != Seat::Hub);
                let bubbles = self.bubbles(motion, bounds.size());
                if let Some(bubble) = bubbles.iter().find(|bubble| Some(bubble.seat) == chosen) {
                    let goal = [bubble.at.x, bubble.at.y];
                    for (spring, goal) in motion.bead.iter_mut().zip(goal) {
                        if motion.lit.at < 0.02 {
                            *spring = Spring { at: goal, speed: 0.0 };
                        }
                        spring.step(goal, time, 21.0, 0.62);
                        rests &= spring.rests(goal);
                    }
                }
                let goal = if chosen.is_some() { 1.0 } else { 0.0 };
                motion.lit.step(goal, time, 18.0, 0.95);
                rests &= motion.lit.rests(goal);

                let middle = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let pointer = cursor
                    .position_in(bounds)
                    .filter(|at| !motion.keys && at.distance(middle) < DISC / 2.0);
                if let Some(at) = pointer {
                    for (spring, goal) in motion.feel.iter_mut().zip([at.x, at.y]) {
                        if motion.near.at < 0.02 {
                            *spring = Spring { at: goal, speed: 0.0 };
                        }
                        spring.step(goal, time, 34.0, 0.9);
                        rests &= spring.rests(goal);
                    }
                }
                let goal = if pointer.is_some() { 1.0 } else { 0.0 };
                motion.near.step(goal, time, 14.0, 0.95);
                rests &= motion.near.rests(goal);

                let young = motion.born.is_some_and(|born| born.elapsed().as_secs_f32() * self.pace < 0.85);
                if young || !rests {
                    // as fast as the screen
                    return Some(Action::request_redraw());
                }
                motion.seen = None;
                self.track.is_some_and(|track| track.playing).then(|| dance(*now))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                motion.keys = false;
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                motion.goal -= steps;
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let touch = match self.under(motion, bounds, cursor) {
                    Some(Seat::App(i)) => Touch::App(i),
                    Some(Seat::Hit(i)) => Touch::Hit(self.hits.get(i)?.id),
                    Some(Seat::Hub) => Touch::Hub,
                    None => {
                        // the corners around the disc are outside of it
                        let at = cursor.position_in(bounds)?;
                        let middle = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                        return (at.distance(middle) > DISC / 2.0).then(|| Action::publish(Touch::Close));
                    }
                };
                Some(Action::publish(touch).and_capture())
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, text, .. }) => {
                let action = match key {
                    Key::Named(Named::Escape) if self.searching() => Action::publish(Touch::Type(String::new())),
                    Key::Named(Named::Escape) => Action::publish(Touch::Close),
                    Key::Named(Named::Enter) => match self.chosen(motion) {
                        Some(Seat::App(i)) => Action::publish(Touch::App(i)),
                        Some(Seat::Hit(i)) => Action::publish(Touch::Hit(self.hits.get(i)?.id)),
                        // something was typed that the search has not found yet
                        _ if self.searching() => Action::publish(Touch::First),
                        // without a pointer the app on top of the ring is meant
                        _ if !self.apps.is_empty() => Action::publish(Touch::App(
                            motion.goal.round().rem_euclid(self.apps.len().max(SEATS) as f32) as usize,
                        )),
                        _ => return None,
                    },
                    Key::Named(Named::ArrowRight | Named::ArrowDown | Named::Tab) => {
                        motion.goal += 1.0;
                        motion.keys = true;
                        motion.hover = None;
                        Action::request_redraw()
                    }
                    Key::Named(Named::ArrowLeft | Named::ArrowUp) => {
                        motion.goal -= 1.0;
                        motion.keys = true;
                        motion.hover = None;
                        Action::request_redraw()
                    }
                    Key::Named(Named::Backspace) => {
                        let mut query = self.query.to_string();
                        query.pop()?;
                        Action::publish(Touch::Type(query))
                    }
                    _ => {
                        let text = text.as_ref().filter(|text| !text.chars().any(char::is_control))?;
                        Action::publish(Touch::Type(format!("{}{text}", self.query)))
                    }
                };
                Some(action.and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        motion: &Motion,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let middle = frame.center();
        frame.fill(&Path::circle(middle, DISC / 2.0), self.ground);
        for radius in [OUTER, INNER] {
            let thin = Stroke::default().with_color(self.ink.scale_alpha(0.07)).with_width(1.0);
            frame.stroke(&Path::circle(middle, radius), thin);
        }

        // the middle: time, music, or what is being typed
        frame.fill(&Path::circle(middle, HUB), self.ink.scale_alpha(0.07));
        let faint = self.ink.scale_alpha(0.7);
        let below = |y: f32| Point::new(middle.x, middle.y + y);
        if let Some(track) = self.track {
            let color = track.art.as_ref().map_or(self.accent, |art| art.color);
            rays(&mut frame, middle, HUB + 6.0, 30.0, color);
            part_of_circle(&mut frame, middle, HUB, track.progress(), 4.0, color);
            cover(&mut frame, track, middle, HUB - 5.0, 0.35);
        } else {
            frame.stroke(
                &Path::circle(middle, HUB),
                Stroke::default().with_color(self.accent.scale_alpha(0.8)).with_width(2.0),
            );
        }
        if self.searching() {
            write(&mut frame, &short(self.query, 16), below(-8.0), 28.0, HUB * 1.9, self.ink);
            let first = self.hits.first().map_or("", |hit| hit.name.as_str());
            write(&mut frame, &short(first, 24), below(26.0), 14.0, HUB * 1.8, faint);
        } else if let Some((name, about)) = self.named(self.chosen(motion).filter(|_| motion.keys).or(motion.hover)) {
            write(&mut frame, &short(name, 32), below(-6.0), 21.0, HUB * 1.8, self.ink);
            write(&mut frame, &short(about, 28), below(38.0), 12.0, HUB * 1.7, faint);
        } else if let Some(track) = self.track {
            write(&mut frame, &self.time, below(-44.0), 20.0, HUB * 1.8, faint);
            write(&mut frame, &short(&track.title, 34), below(-6.0), 19.0, HUB * 1.8, self.ink);
            write(&mut frame, &short(&track.artist, 24), below(34.0), 13.0, HUB * 1.7, faint);
            let sign = if track.playing { "⏸" } else { "▶" };
            write(&mut frame, sign, below(66.0), 20.0, HUB, self.ink);
        } else {
            write(&mut frame, &self.time, below(-10.0), 54.0, HUB * 2.0, self.ink);
            write(&mut frame, &self.date, below(32.0), 14.0, HUB * 1.8, faint);
            write(&mut frame, self.hint, below(60.0), 11.0, HUB * 1.4, self.ink.scale_alpha(0.45));
        }

        if motion.lit.at > 0.02 {
            // it is a drop: the faster it runs, the longer it gets
            let [x, y] = motion.bead;
            let long = (x.speed.hypot(y.speed) / 2400.0).min(0.42);
            let radius = 66.0 * 0.72 * (0.9 + 0.46 * motion.lit.at);
            let bead = Path::new(|path| {
                path.ellipse(Elliptical {
                    center: Point::new(x.at, y.at),
                    radii: Vector::new(radius * (1.0 + long), radius * (1.0 - long * 0.55)),
                    rotation: Radians(y.speed.atan2(x.speed)),
                    start_angle: Radians(0.0),
                    end_angle: Radians(TAU),
                });
            });
            frame.fill(&bead, self.accent.scale_alpha(0.26 * motion.lit.at.min(1.0)));
            let rim = Stroke::default().with_color(self.accent.scale_alpha(motion.lit.at.min(1.0))).with_width(1.6);
            frame.stroke(&bead, rim);
        }
        for bubble in self.bubbles(motion, bounds.size()) {
            // they swell around the pointer, the nearest most
            let away = bubble.at.distance(Point::new(motion.feel[0].at, motion.feel[1].at));
            let swell = 0.34 * motion.near.at * (-(away / 78.0).powi(2)).exp();
            let size = bubble.size * (1.0 + swell);
            let ball = Path::circle(bubble.at, size * 0.72);
            frame.fill(&ball, self.ink.scale_alpha((0.08 + swell * 0.2) * bubble.seen));
            let rim = self.ink.scale_alpha((0.22 + swell * 0.5) * bubble.seen);
            frame.stroke(&ball, Stroke::default().with_color(rim).with_width(1.3));
            let (picture, name): (&Picture, &str) = match bubble.seat {
                Seat::App(i) => (&self.apps[i].picture, &self.apps[i].name),
                Seat::Hit(i) => (&self.hits[i].picture, &self.hits[i].name),
                Seat::Hub => continue,
            };
            let corner = Point::new(bubble.at.x - size * 0.42, bubble.at.y - size * 0.42);
            picture.draw(&mut frame, Rectangle::new(corner, Size::new(size * 0.84, size * 0.84)), bubble.seen);
            let below = Point::new(bubble.at.x, bubble.at.y + size * 0.72 + 9.0);
            write(&mut frame, &short(name, 15), below, 11.0, 120.0, self.ink.scale_alpha(0.85 * bubble.seen));
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, motion: &Motion, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match motion.hover {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

// ---------------------------------------------------------------- the drop

/// The round face of the drop: the time, or the cover of what is playing with its sound around it.
pub struct Face<'a> {
    pub track: Option<&'a Track>,
    pub hours: String,
    pub minutes: String,
    /// Share of the ring that is lit: the song, or the minute of the hour.
    pub share: f32,
    pub ink: Color,
    pub accent: Color,
}

impl<M> Program<M, Theme, Renderer> for Face<'_> {
    type State = ();

    fn update(&self, _: &mut (), event: &Event, _: Rectangle, _: mouse::Cursor) -> Option<Action<M>> {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return None };
        self.track.is_some_and(|track| track.playing).then(|| dance(*now))
    }

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let middle = frame.center();
        let full = bounds.width.min(bounds.height) / 2.0;
        match self.track {
            Some(track) => {
                let color = track.art.as_ref().map_or(self.accent, |art| art.color);
                let radius = full * 0.68;
                if track.playing {
                    rays(&mut frame, middle, radius, full * 0.28, color);
                }
                cover(&mut frame, track, middle, radius - 2.0, 1.0);
                if track.art.is_none() {
                    write(&mut frame, "♪", middle, full * 0.8, full * 2.0, self.ink);
                }
                part_of_circle(&mut frame, middle, radius, track.progress(), 2.5, color);
            }
            None => {
                let radius = full * 0.84;
                let quiet = Stroke::default().with_color(self.ink.scale_alpha(0.12)).with_width(3.0);
                frame.stroke(&Path::circle(middle, radius), quiet);
                part_of_circle(&mut frame, middle, radius, self.share, 3.0, self.accent);
                let up = |y: f32| Point::new(middle.x, middle.y + y * full);
                write(&mut frame, &self.hours, up(-0.26), full * 0.62, full * 2.0, self.ink);
                write(&mut frame, &self.minutes, up(0.3), full * 0.62, full * 2.0, self.accent);
            }
        }
        vec![frame.into_geometry()]
    }
}

/// The sound as upright bars.
pub struct Bars {
    pub count: usize,
    pub on: bool,
    pub color: Color,
}

impl<M> Program<M, Theme, Renderer> for Bars {
    type State = ();

    fn update(&self, _: &mut (), event: &Event, _: Rectangle, _: mouse::Cursor) -> Option<Action<M>> {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return None };
        self.on.then(|| dance(*now))
    }

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let sound = player::sound();
        let step = bounds.width / self.count as f32;
        for i in 0..self.count {
            let level = if self.on { sound[i * BANDS / self.count] } else { 0.0 };
            let wide = step * 0.6;
            let tall = (level * bounds.height).max(wide);
            let at = Point::new(i as f32 * step + (step - wide) / 2.0, bounds.height - tall);
            let shape = Path::rounded_rectangle(at, Size::new(wide, tall), (wide / 2.0).into());
            frame.fill(&shape, self.color.scale_alpha(0.45 + 0.55 * level));
        }
        vec![frame.into_geometry()]
    }
}

/// Two hands on a round face.
pub struct Dial {
    pub time: jiff::civil::Time,
    pub ink: Color,
    pub accent: Color,
}

impl<M> Program<M, Theme, Renderer> for Dial {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let middle = frame.center();
        let radius = bounds.width.min(bounds.height) / 2.0;
        for i in 0..60 {
            let angle = i as f32 / 60.0 * TAU;
            let (from, width, alpha) = if i % 5 == 0 { (0.8, 3.0, 0.8) } else { (0.86, 1.0, 0.35) };
            let mark = Path::line(on_ring(middle, radius * from, angle), on_ring(middle, radius * 0.9, angle));
            frame.stroke(&mark, Stroke::default().with_color(self.ink.scale_alpha(alpha)).with_width(width));
        }
        let seconds = self.time.second() as f32;
        let minutes = self.time.minute() as f32 + seconds / 60.0;
        let hours = self.time.hour() as f32 % 12.0 + minutes / 60.0;
        let mut hand = |share: f32, long: f32, width: f32, color: Color| {
            let angle = share * TAU - FRAC_PI_2;
            let path = Path::line(on_ring(middle, -radius * 0.08, angle), on_ring(middle, radius * long, angle));
            let stroke = Stroke { width, line_cap: stroke::LineCap::Round, ..Stroke::default().with_color(color) };
            frame.stroke(&path, stroke);
        };
        hand(hours / 12.0, 0.48, 6.0, self.ink);
        hand(minutes / 60.0, 0.7, 4.0, self.ink);
        hand(seconds / 60.0, 0.76, 1.6, self.accent);
        frame.fill(&Path::circle(middle, 4.5), self.accent);
        vec![frame.into_geometry()]
    }
}

/// How much of something is in use.
pub struct Ring {
    pub share: f32,
    pub label: String,
    pub ink: Color,
    pub accent: Color,
}

impl<M> Program<M, Theme, Renderer> for Ring {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let middle = frame.center();
        let radius = bounds.width.min(bounds.height) / 2.0 - 5.0;
        let quiet = Stroke::default().with_color(self.ink.scale_alpha(0.12)).with_width(6.0);
        frame.stroke(&Path::circle(middle, radius), quiet);
        part_of_circle(&mut frame, middle, radius, self.share, 6.0, self.accent);
        write(&mut frame, &self.label, middle, radius * 0.52, radius * 2.0, self.ink);
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn many(count: usize) -> Vec<App> {
        (0..count)
            .map(|i| App {
                id: i.to_string(),
                name: i.to_string(),
                path: Default::default(),
                picture: Picture(cosmic::iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4])),
            })
            .collect()
    }

    #[test]
    fn a_spring_rests_at_any_frame_rate() {
        for steps in [20, 100, 600] {
            let mut spring = Spring::default();
            for _ in 0..steps {
                spring.step(1.0, 1.2 / steps as f32, 21.0, 0.62);
            }
            assert!(spring.rests(1.0), "{steps}: {spring:?}");
        }
    }

    #[test]
    fn every_app_gets_its_turn_on_the_ring() {
        let size = Size::new(DISC, DISC);
        for count in [0, 3, 14, 15, 80] {
            let apps = many(count);
            let orbit = Orbit {
                apps: &apps,
                hits: &[],
                query: "",
                track: None,
                time: String::new(),
                date: String::new(),
                hint: "",
                pace: 1.0,
                ground: Color::BLACK,
                ink: Color::WHITE,
                accent: Color::WHITE,
            };
            let mut met = std::collections::HashSet::new();
            for turn in 0..count {
                let motion = Motion { turn: Spring { at: turn as f32, speed: 0.0 }, ..Default::default() };
                let list = orbit.bubbles(&motion, size);
                assert!(list.len() <= SEATS + 1);
                for bubble in list {
                    let gap = bubble.at.distance(Point::new(DISC / 2.0, DISC / 2.0));
                    assert!(gap + bubble.size * 0.72 + 14.0 < DISC / 2.0 + 20.0);
                    let Seat::App(i) = bubble.seat else { panic!() };
                    met.insert(i);
                }
            }
            assert_eq!(met.len(), count);
        }
        assert_eq!(short("Árvíztűrő", 5), "Árví…");
        assert_eq!(short("Óra", 5), "Óra");
    }
}
