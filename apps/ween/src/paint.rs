//! Small moving pictures: a desktop in each layout, a window in each animation.

use cosmic::{
    Renderer, Theme,
    iced::{Color, Point, Rectangle, Size, Vector, mouse, widget::canvas},
};
use canvas::{Fill, Frame, Geometry, Path, Program, Stroke, gradient::Linear};

use crate::{
    look::{Bar, Edge, Effect, Layout, Look, Opens, rgb},
};

pub fn color(hex: u32) -> Color {
    let c = rgb(hex);
    Color::from_rgb(c.red, c.green, c.blue)
}

fn faint(alpha: f32) -> Color {
    Color::from_rgba(1.0, 1.0, 1.0, alpha)
}

fn backdrop(frame: &mut Frame, look: &Look) {
    let size = frame.size();
    let shine = Linear::new(Point::ORIGIN, Point::new(size.width, size.height))
        .add_stop(0.0, color(look.tint))
        .add_stop(0.55, color(look.second))
        .add_stop(1.0, color(look.accent));
    frame.fill(&Path::rounded_rectangle(Point::ORIGIN, size, 12.0.into()), shine);
}

fn plate(frame: &mut Frame, at: Point, size: Size, radius: f32) {
    let shape = Path::rounded_rectangle(at, size, radius.into());
    frame.fill(&shape, faint(0.32));
    frame.stroke(&shape, Stroke::default().with_color(faint(0.6)).with_width(1.0));
}

pub struct Desk {
    pub layout: &'static Layout,
    pub look: &'static Look,
}

impl Desk {
    fn bar(frame: &mut Frame, bar: &Bar) {
        let all = frame.size();
        let thick = match bar.size {
            "XS" => 9.0,
            "S" => 12.0,
            "M" => 15.0,
            "L" => 18.0,
            _ => 24.0,
        };
        let count = bar.start.len() + bar.center.len() + bar.end.len();
        let gap = if bar.floating { 4.0 } else { 0.0 };
        let long = if bar.edge == Edge::Left { all.height } else { all.width };
        let length = if bar.wide { long - 2.0 * gap } else { (count as f32 + 3.0) * thick * 1.05 };
        let along = (long - length) / 2.0;
        // a bar that hides peeks in from its edge
        let hidden = if bar.hides { thick * 0.55 } else { 0.0 };
        let (at, size) = match bar.edge {
            Edge::Top => (Point::new(along, gap - hidden), Size::new(length, thick)),
            Edge::Bottom => (
                Point::new(along, all.height - thick - gap + hidden),
                Size::new(length, thick),
            ),
            Edge::Left => (Point::new(gap - hidden, along), Size::new(thick, length)),
        };
        plate(frame, at, size, if bar.floating { thick * 0.42 } else { 0.0 });
        let dot = thick * 0.52;
        let mut dots = |from: f32, how_many: usize| {
            for i in 0..how_many {
                let step = from + i as f32 * thick * 0.95;
                let side = (thick - dot) / 2.0;
                let place = match bar.edge {
                    Edge::Left => Point::new(at.x + side, at.y + step),
                    _ => Point::new(at.x + step, at.y + side),
                };
                let shape = Path::rounded_rectangle(place, Size::new(dot, dot), (dot * 0.35).into());
                frame.fill(&shape, faint(0.85));
            }
        };
        let row = |how_many: usize| how_many as f32 * thick * 0.95;
        let apps = |names: &[&str]| names.len() + 3 * names.contains(&"AppList") as usize;
        dots(thick * 0.5, apps(bar.start));
        dots((length - row(apps(bar.center))) / 2.0, apps(bar.center));
        dots(length - row(apps(bar.end)) - thick * 0.3, apps(bar.end));
    }
}

impl<Message> Program<Message, Theme, Renderer> for Desk {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        backdrop(&mut frame, self.look);
        let size = bounds.size();
        if !self.layout.drop {
            plate(
                &mut frame,
                Point::new(size.width * 0.24, size.height * 0.24),
                Size::new(size.width * 0.52, size.height * 0.46),
                7.0,
            );
        }
        Self::bar(&mut frame, &self.layout.panel);
        if let Some(dock) = &self.layout.dock {
            Self::bar(&mut frame, dock);
        }
        if self.layout.icons && self.layout.opens == Opens::Start {
            for i in 0..4 {
                let at = Point::new(8.0, 10.0 + i as f32 * 22.0);
                frame.fill(&Path::rounded_rectangle(at, Size::new(13.0, 13.0), 4.0.into()), faint(0.8));
            }
        }
        if self.layout.drop {
            // the Orbit in the middle, its drop below
            let middle = Point::new(size.width / 2.0, size.height * 0.47);
            for (radius, alpha) in [(52.0, 0.3), (15.0, 0.55)] {
                frame.fill(&Path::circle(middle, radius), faint(alpha));
            }
            for i in 0..11 {
                let angle = i as f32 / 11.0 * std::f32::consts::TAU;
                let at = Point::new(middle.x + angle.cos() * 38.0, middle.y + angle.sin() * 38.0);
                frame.fill(&Path::circle(at, 6.5), faint(0.9));
            }
            let drop = Path::circle(Point::new(size.width / 2.0, size.height - 14.0), 10.0);
            frame.fill(&drop, faint(0.5));
            frame.stroke(&drop, Stroke::default().with_color(color(self.look.accent)).with_width(2.0));
        }
        vec![frame.into_geometry()]
    }
}

pub enum Show {
    Window(Effect),
    Genie,
    Zoom,
    Drain,
}

pub struct Stage {
    pub show: Show,
    pub look: &'static Look,
    /// Seconds, runs on while the page is open.
    pub time: f32,
}

fn spring(t: f32) -> f32 {
    1.0 - (-5.2 * t).exp() * (6.4 * t).cos() * (1.0 - t).max(0.0).powf(0.35)
}

impl<Message> Program<Message, Theme, Renderer> for Stage {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        backdrop(&mut frame, self.look);
        let size = bounds.size();
        let turn = self.time % 2.6;
        // comes, stays, goes, rests
        let gone = match turn {
            t if t < 0.6 => 1.0 - spring(t / 0.6),
            t if t < 1.7 => 0.0,
            t if t < 2.2 => ((t - 1.7) / 0.5).powi(2),
            _ => 1.0,
        };
        let left = 1.0 - gone.clamp(0.0, 1.0);
        let full = Size::new(size.width * 0.56, size.height * 0.56);
        let middle = Point::new(size.width * 0.5, size.height * 0.45);
        let mut scale = 1.0;
        let mut shift = 0.0;
        let mut lean = 0.0;
        let mut narrow = 1.0;
        let mut turned = 0.0;
        let mut ripple = 0.0;
        match self.show {
            Show::Window(Effect::Pop) => scale = 1.0 - 0.3 * gone,
            Show::Window(Effect::Drop) => scale = 1.0 - 0.75 * gone,
            Show::Window(Effect::Glide) => shift = gone * size.height * 0.3,
            Show::Window(Effect::Tilt) => lean = gone * 0.5,
            Show::Window(Effect::Flip) => narrow = (gone * 1.5).cos().max(0.02),
            Show::Window(Effect::Swirl) => (scale, turned) = (1.0 - 0.6 * gone, gone * 2.4),
            Show::Window(Effect::Ripple) => ripple = gone * 9.0,
            Show::Drain => {
                scale = 1.0 - 0.94 * gone;
                shift = gone * gone * size.height * 0.48;
                turned = gone * 4.0;
            }
            Show::Zoom => {
                scale = 1.0 - 0.9 * gone;
                shift = gone * size.height * 0.45;
            }
            _ => {}
        }
        let alpha = match self.show {
            Show::Window(Effect::None) => (gone < 0.5) as u8 as f32,
            Show::Genie | Show::Drain => (left * 6.0).min(1.0),
            _ => left,
        };
        if matches!(self.show, Show::Window(Effect::Liquid)) {
            // it pours in from above, with a wavy front
            let corner = Point::new(middle.x - full.width / 2.0, middle.y - full.height / 2.0);
            const WAVES: usize = 28;
            let front = |i: usize| {
                let x = i as f32 / WAVES as f32;
                let wave = (x * 9.0 + self.time * 7.0).sin() * 0.6 + (x * 21.0 - self.time * 9.0).sin() * 0.3;
                let y = (left * 1.25 - 0.12) * full.height + wave * 7.0 * (0.2 + gone.clamp(0.0, 1.0));
                Point::new(corner.x + x * full.width, corner.y + y.clamp(0.0, full.height))
            };
            let pane = Path::new(|path| {
                path.move_to(corner);
                path.line_to(Point::new(corner.x + full.width, corner.y));
                (0..=WAVES).rev().for_each(|i| path.line_to(front(i)));
                path.close();
            });
            frame.fill(&pane, faint(0.6));
            if left < 0.98 && left > 0.02 {
                let edge = Path::new(|path| {
                    path.move_to(front(0));
                    (1..=WAVES).for_each(|i| path.line_to(front(i)));
                });
                frame.stroke(&edge, Stroke::default().with_color(faint(0.95)).with_width(1.6));
            }
            return vec![frame.into_geometry()];
        }
        let half = Size::new(full.width * scale * narrow / 2.0, full.height * scale / 2.0);
        let floor = size.height * 0.95;
        // the outline goes round in strips, so that every effect can bend it
        const STRIPS: usize = 14;
        for i in 0..STRIPS {
            let edge = |i: usize| {
                let v = i as f32 / STRIPS as f32;
                let mut y = middle.y + shift + (v * 2.0 - 1.0) * half.height;
                let mut wide = half.width * (1.0 + lean * (v - 0.5));
                if matches!(self.show, Show::Genie) {
                    let pull = (gone * 1.6 - (1.0 - v) * 0.6).clamp(0.0, 1.0);
                    let pull = pull * pull * (3.0 - 2.0 * pull);
                    y += (floor - y) * pull;
                    wide *= 1.0 - 0.9 * pull;
                }
                (y, wide)
            };
            let ((y0, w0), (y1, w1)) = (edge(i), edge(i + 1));
            if y1 - y0 < 0.05 {
                continue;
            }
            let burnt = matches!(self.show, Show::Window(Effect::Embers))
                && (i as f32 / STRIPS as f32) > left;
            let centre = Point::new(middle.x, middle.y + shift);
            let place = |x: f32, y: f32| {
                let away = Vector::new(x + ripple * (y * 0.16 + self.time * 12.0).sin(), y - centre.y);
                let (sin, cos) = turned.sin_cos();
                centre + Vector::new(away.x * cos - away.y * sin, away.x * sin + away.y * cos)
            };
            let strip = Path::new(|path| {
                path.move_to(place(-w0, y0));
                path.line_to(place(w0, y0));
                path.line_to(place(w1, y1));
                path.line_to(place(-w1, y1));
                path.close();
            });
            let light = if i < 3 { 0.85 } else { 0.55 };
            if burnt {
                let spark = Path::circle(
                    Point::new(middle.x + w0 * ((i * 37 % 20) as f32 / 10.0 - 1.0), y0 - gone * 18.0),
                    1.8,
                );
                frame.fill(&spark, Fill::from(Color { a: left, ..color(self.look.accent) }));
            } else {
                let alpha = if matches!(self.show, Show::Window(Effect::Embers)) { 1.0 } else { alpha };
                frame.fill(&strip, faint(light * alpha));
            }
        }
        vec![frame.into_geometry()]
    }
}
