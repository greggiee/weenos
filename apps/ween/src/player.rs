//! What is playing right now, from every player that speaks MPRIS, and the sound itself as bars.

use std::{
    collections::HashMap,
    f32::consts::PI,
    io::Read,
    num::NonZeroUsize,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

use cosmic::iced::{Color, Subscription, futures::SinkExt, stream};
use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, OwnedVariant, fdo};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";

#[derive(Clone, Debug)]
pub struct Track {
    /// Name of the player on the bus.
    pub player: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub length: Duration,
    position: Duration,
    read: Instant,
    art_url: String,
    pub art: Option<Art>,
}

#[derive(Clone, Debug)]
pub struct Art {
    pub handle: cosmic::iced::widget::image::Handle,
    /// The most telling colour of the picture.
    pub color: Color,
}

impl Track {
    pub fn position(&self) -> Duration {
        let on = if self.playing { self.read.elapsed() } else { Duration::ZERO };
        if self.length.is_zero() { Duration::ZERO } else { (self.position + on).min(self.length) }
    }

    /// How much of it is over, 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.length.is_zero() {
            return 0.0;
        }
        self.position().as_secs_f32() / self.length.as_secs_f32()
    }
}

fn text(value: Option<&OwnedVariant>) -> String {
    let Some(value) = value else { return String::new() };
    if let Ok(one) = String::try_from(value.clone()) {
        return one;
    }
    Vec::<String>::try_from(value.clone()).map(|many| many.join(", ")).unwrap_or_default()
}

fn micros(value: Option<&OwnedVariant>) -> Duration {
    // the specification says signed, some players send unsigned
    let number = value.and_then(|value| {
        i64::try_from(value.clone()).ok().or_else(|| u64::try_from(value.clone()).ok().map(|v| v as i64))
    });
    Duration::from_micros(number.unwrap_or(0).max(0) as u64)
}

async fn read(bus: &Connection, player: &str) -> zbus::Result<Track> {
    let properties = fdo::PropertiesProxy::builder(bus)
        .destination(player.to_string())
        .path(PATH)
        .build()
        .await?;
    let all = properties.get_all(PLAYER.try_into()?).await?;
    let about = all
        .get("Metadata")
        .and_then(|value| HashMap::<String, OwnedVariant>::try_from(value.clone()).ok())
        .unwrap_or_default();
    Ok(Track {
        player: player.into(),
        title: text(about.get("xesam:title")),
        artist: text(about.get("xesam:artist")),
        playing: text(all.get("PlaybackStatus")) == "Playing",
        length: micros(about.get("mpris:length")),
        position: micros(all.get("Position")),
        read: Instant::now(),
        art_url: text(about.get("mpris:artUrl")),
        art: None,
    })
}

/// The one that plays, or else one that is only paused.
async fn current(bus: &Connection) -> zbus::Result<Option<Track>> {
    let mut paused = None;
    for name in fdo::DBusProxy::new(bus).await?.list_names().await? {
        if !name.starts_with(PREFIX) || name.ends_with(".playerctld") {
            continue;
        }
        let Ok(track) = read(bus, name.as_str()).await else { continue };
        if track.title.is_empty() {
            continue;
        }
        if track.playing {
            return Ok(Some(track));
        }
        paused = Some(track);
    }
    Ok(paused)
}

/// Fetches and shrinks a cover. The address comes from the player, so only pictures get through.
async fn art(url: &str) -> Option<Art> {
    let bytes = if let Some(path) = url.strip_prefix("file://") {
        tokio::fs::read(unescape(path)).await.ok()?
    } else if url.starts_with("https://") || url.starts_with("http://") {
        let answer = tokio::process::Command::new("curl")
            .args(["-fsSL", "--proto", "=http,https", "--max-time", "10", "--max-filesize", "8000000", "--url", url])
            .output()
            .await
            .ok()?;
        answer.stdout
    } else {
        return None;
    };
    tokio::task::spawn_blocking(move || {
        let small = image::load_from_memory(&bytes).ok()?.thumbnail_exact(256, 256).into_rgba8();
        let color = telling_color(&small);
        Some(Art {
            handle: cosmic::iced::widget::image::Handle::from_rgba(256, 256, small.into_raw()),
            color,
        })
    })
    .await
    .ok()?
}

fn unescape(path: &str) -> PathBuf {
    let bytes = path.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| path.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        plain.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    PathBuf::from(String::from_utf8_lossy(&plain).into_owned())
}

/// Colourful pixels weigh more than grey ones, so a red logo on white gives red.
fn telling_color(picture: &image::RgbaImage) -> Color {
    let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
    for pixel in picture.pixels().step_by(7) {
        let [r, g, b, _] = pixel.0.map(|v| v as f32 / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let heavy = (most - least).powi(2) + 0.002;
        for (part, value) in sum.iter_mut().zip([r, g, b]) {
            *part += value * heavy;
        }
        weight += heavy;
    }
    let [r, g, b] = sum.map(|part| part / weight.max(1e-6));
    // bright enough to be read on dark glass
    let lift = (0.75 / r.max(g).max(b).max(0.05)).clamp(1.0, 3.0);
    Color::from_rgb((r * lift).min(1.0), (g * lift).min(1.0), (b * lift).min(1.0))
}

/// Tells about every change of what is playing.
pub fn watch() -> Subscription<Option<Track>> {
    Subscription::run(|| {
        stream::channel(4, async |mut out: cosmic::iced::futures::channel::mpsc::Sender<Option<Track>>| {
            loop {
                if let Err(err) = follow(&mut out).await {
                    eprintln!("players: {err}");
                }
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        })
    })
}

async fn follow(out: &mut cosmic::iced::futures::channel::mpsc::Sender<Option<Track>>) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let changes = MatchRule::builder().msg_type(zbus::message::Type::Signal).path(PATH).build()?;
    let names = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus")
        .member("NameOwnerChanged")
        .arg0ns(PREFIX.trim_end_matches('.'))
        .build()?;
    let mut changes = MessageStream::for_match_rule(changes, &bus, NonZeroUsize::new(16)).await?;
    let mut names = MessageStream::for_match_rule(names, &bus, NonZeroUsize::new(16)).await?;
    let mut cover: (String, Option<Art>) = Default::default();
    loop {
        let mut track = current(&bus).await?;
        if let Some(track) = &mut track {
            if cover.0 != track.art_url {
                // the text must not wait for the picture
                let _ = out.send(Some(track.clone())).await;
                cover = (track.art_url.clone(), art(&track.art_url).await);
            }
            track.art = cover.1.clone();
        }
        if out.send(track).await.is_err() {
            return Ok(());
        }
        let gone = tokio::select! {
            change = changes.next() => change.is_none(),
            name = names.next() => name.is_none(),
        };
        if gone {
            return Ok(());
        }
        // players announce title, cover and state one by one
        tokio::time::sleep(Duration::from_millis(120)).await;
        while tokio::time::timeout(Duration::from_millis(5), changes.next()).await.is_ok_and(|next| next.is_some()) {}
    }
}

/// `PlayPause`, `Next` or `Previous`.
pub async fn command(player: String, what: &'static str) {
    let Ok(bus) = Connection::session().await else { return };
    if let Err(err) = bus.call_method(Some(player.as_str()), PATH, Some(PLAYER), what, &()).await {
        eprintln!("{player}: {err}");
    }
}

/// Forward or, below zero, back in whatever plays.
pub async fn seek(seconds: i64) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    if let Some(track) = current(&bus).await? {
        bus.call_method(Some(track.player.as_str()), PATH, Some(PLAYER), "Seek", &(seconds * 1_000_000)).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the sound

pub const BANDS: usize = 24;
const WINDOW: usize = 1024;
const RATE: f32 = 22050.0;

static SOUND: Mutex<[f32; BANDS]> = Mutex::new([0.0; BANDS]);
static EAR: Mutex<Option<Child>> = Mutex::new(None);

/// Loudness of the bands right now, low to high, 0 to 1.
pub fn sound() -> [f32; BANDS] {
    *SOUND.lock().unwrap()
}

/// Starts or stops listening to what the speakers play.
pub fn listen(on: bool) {
    let mut ear = EAR.lock().unwrap();
    if !on {
        if let Some(mut child) = ear.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        return;
    }
    if ear.is_some() {
        return;
    }
    let child = Command::new("pw-record")
        .args(["-P", "{ stream.capture.sink = true, node.name = ween-bars }"])
        .args(["--rate", "22050", "--channels", "1", "--format", "s16", "--latency", "25ms", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return };
    let mut pipe = child.stdout.take().unwrap();
    *ear = Some(child);
    std::thread::spawn(move || {
        let mut window = [0.0f32; WINDOW];
        let mut raw = [0u8; 1024];
        while pipe.read_exact(&mut raw).is_ok() {
            let fresh = raw.len() / 2;
            window.copy_within(fresh.., 0);
            for (slot, pair) in window[WINDOW - fresh..].iter_mut().zip(raw.chunks_exact(2)) {
                *slot = i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0;
            }
            let now = bands(&window);
            let mut shown = SOUND.lock().unwrap();
            for (old, new) in shown.iter_mut().zip(now) {
                // up at once, down slowly
                *old = if new > *old { *old + (new - *old) * 0.7 } else { *old + (new - *old) * 0.18 };
            }
        }
        *SOUND.lock().unwrap() = [0.0; BANDS];
    });
}

fn bands(samples: &[f32; WINDOW]) -> [f32; BANDS] {
    let mut re = [0.0f32; WINDOW];
    let mut im = [0.0f32; WINDOW];
    for (i, sample) in samples.iter().enumerate() {
        let hann = 0.5 - 0.5 * (2.0 * PI * i as f32 / WINDOW as f32).cos();
        re[(i as u32).reverse_bits() as usize >> (32 - WINDOW.trailing_zeros())] = sample * hann;
    }
    let mut size = 2;
    while size <= WINDOW {
        let step = -2.0 * PI / size as f32;
        for start in (0..WINDOW).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + size / 2);
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
    let edge = |band: usize| {
        let hertz = 45.0 * (9000.0f32 / 45.0).powf(band as f32 / BANDS as f32);
        hertz / RATE * WINDOW as f32
    };
    std::array::from_fn(|band| {
        let from = edge(band).floor().max(1.0) as usize;
        let to = (edge(band + 1).ceil() as usize).clamp(from + 1, WINDOW / 2);
        let loud = (from..to).map(|i| re[i].hypot(im[i])).fold(0.0, f32::max) / (WINDOW as f32 / 4.0);
        // quiet high notes count as much as loud low ones
        let level = 20.0 * loud.max(1e-6).log10() + band as f32 * 0.7;
        ((level + 56.0) / 50.0).clamp(0.0, 1.0).powf(1.7)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_lights_up_its_own_bar() {
        for wanted in [3, 10, 20] {
            let hertz = 45.0 * 200.0f32.powf((wanted as f32 + 0.5) / BANDS as f32);
            let samples = std::array::from_fn(|i| (2.0 * PI * hertz * i as f32 / RATE).sin() * 0.3);
            let heard = bands(&samples);
            let loudest = (0..BANDS).max_by(|a, b| heard[*a].total_cmp(&heard[*b])).unwrap();
            assert!(loudest.abs_diff(wanted) <= 1, "{hertz} Hz: {loudest}, not {wanted}");
        }
        assert_eq!(bands(&[0.0; WINDOW]), [0.0; BANDS]);
    }

    #[test]
    fn covers_and_paths() {
        assert_eq!(unescape("/a%20b/%C3%A1.png"), PathBuf::from("/a b/á.png"));
        assert_eq!(unescape("/100%"), PathBuf::from("/100%"));
        let mut picture = image::RgbaImage::from_pixel(64, 64, image::Rgba([240, 240, 240, 255]));
        for x in 0..64 {
            for y in 0..12 {
                picture.put_pixel(x, y, image::Rgba([220, 20, 30, 255]));
            }
        }
        let color = telling_color(&picture);
        assert!(color.r > 0.7 && color.r > color.g * 1.5, "{color:?}");
    }
}
