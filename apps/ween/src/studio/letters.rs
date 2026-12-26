//! Paints texts, the chat and image files into pictures for the mixer.

use std::{path::Path, sync::{LazyLock, Mutex}};

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};

use super::chat::Line;

/// RGBA, width, height
pub type Picture = (Vec<u8>, u32, u32);

/// What is written in one go: text, colour, bold.
pub type Run<'a> = (&'a str, [u8; 3], bool);

/// Loading all fonts takes a moment, so it is done once.
static TOOLS: LazyLock<Mutex<(FontSystem, SwashCache)>> =
    LazyLock::new(|| Mutex::new((FontSystem::new(), SwashCache::new())));

/// The text on a transparent ground, with a shadow that keeps it readable on anything. Without a
/// width the picture is as wide as the text.
pub fn write(runs: &[Run], size: f32, width: Option<u32>) -> Picture {
    let mut tools = TOOLS.lock().unwrap();
    let (fonts, cache) = &mut *tools;
    let size = size.clamp(8.0, 400.0);
    let mut text = Buffer::new(fonts, Metrics::new(size, size * 1.3));
    let edge = (size * 0.2).ceil() as u32;
    text.set_size(width.map(|width| width.saturating_sub(2 * edge) as f32), None);
    let plain = Attrs::new().family(Family::Name("Inter"));
    let spans = runs.iter().map(|(text, [r, g, b], bold)| {
        let weight = if *bold { Weight::BOLD } else { Weight::MEDIUM };
        (*text, plain.clone().color(Color::rgb(*r, *g, *b)).weight(weight))
    });
    text.set_rich_text(spans, &plain, Shaping::Advanced, None);
    text.shape_until_scroll(fonts, false);
    let (mut wide, mut high) = (1.0f32, size * 1.3);
    for run in text.layout_runs() {
        wide = wide.max(run.line_w);
        high = high.max(run.line_top + run.line_height);
    }
    let width = width.unwrap_or(wide.ceil() as u32 + 2 * edge).clamp(2, 4096);
    let height = (high.ceil() as u32 + 2 * edge).clamp(2, 4096);
    let mut data = vec![0u8; (width * height * 4) as usize];
    let mut dot = |x: i32, y: i32, [r, g, b, a]: [u8; 4]| {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 || a == 0 {
            return;
        }
        let at = ((y as u32 * width + x as u32) * 4) as usize;
        let (over, under) = (a as f32 / 255.0, data[at + 3] as f32 / 255.0);
        let sum = over + under * (1.0 - over);
        for (i, new) in [r, g, b].into_iter().enumerate() {
            let mixed = new as f32 * over + data[at + i] as f32 * under * (1.0 - over);
            data[at + i] = (mixed / sum) as u8;
        }
        data[at + 3] = (sum * 255.0) as u8;
    };
    let edge = edge as i32;
    let low = (size / 22.0).ceil() as i32;
    for shadow in [true, false] {
        text.draw(fonts, cache, Color::rgb(255, 255, 255), |x, y, w, h, color| {
            for (x, y) in (0..h as i32).flat_map(|dy| (0..w as i32).map(move |dx| (x + dx + edge, y + dy + edge))) {
                let [r, g, b, a] = color.as_rgba();
                if shadow {
                    for (dx, dy, part) in [(0, low, 0.55), (low, low, 0.35), (-low, low, 0.35), (0, 2 * low, 0.25)] {
                        dot(x + dx, y + dy, [0, 0, 0, (a as f32 * part) as u8]);
                    }
                } else {
                    dot(x, y, [r, g, b, a]);
                }
            }
        });
    }
    (data, width, height)
}

/// The newest messages, the last one at the bottom, in a picture that always has the same shape.
pub fn chat(lines: &[Line]) -> Picture {
    const WIDTH: u32 = 520;
    const HEIGHT: u32 = 720;
    let mut whole = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let mut bottom = HEIGHT;
    for line in lines.iter().rev() {
        let name = format!("{}  ", line.name);
        let (data, _, height) = write(&[(&name, line.color, true), (&line.text, [255; 3], false)], 26.0, Some(WIDTH));
        let Some(top) = bottom.checked_sub(height) else { break };
        let row = (WIDTH * 4) as usize;
        whole[top as usize * row..bottom as usize * row].copy_from_slice(&data);
        bottom = top;
    }
    (whole, WIDTH, HEIGHT)
}

/// Large enough that round corners cut out of it are smooth
pub fn plain([r, g, b]: [u8; 3]) -> Picture {
    ([r, g, b, 255].repeat(640 * 640), 640, 640)
}

pub fn open(path: &Path) -> Result<Picture, String> {
    let picture = image::ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|err| err.to_string())?
        .decode()
        .map_err(|err| err.to_string())?;
    let picture = if picture.width().max(picture.height()) > 3840 {
        picture.resize(3840, 3840, image::imageops::FilterType::Triangle)
    } else {
        picture
    };
    let picture = picture.into_rgba8();
    let (width, height) = picture.dimensions();
    Ok((picture.into_raw(), width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_become_pictures() {
        let (data, width, height) = write(&[("Ween", [255, 0, 0], true)], 40.0, None);
        assert_eq!(data.len() as u32, width * height * 4);
        // a build machine may have no fonts at all
        if TOOLS.lock().unwrap().0.db().len() > 0 {
            assert!(data.chunks(4).any(|dot| dot[0] > 200 && dot[3] > 200));
        }
        let line = Line { name: "a".into(), color: [1, 2, 3], text: "long words ".repeat(30) };
        let (data, width, height) = chat(&vec![line; 40]);
        assert_eq!((data.len(), width, height), (520 * 720 * 4, 520, 720));
    }
}
