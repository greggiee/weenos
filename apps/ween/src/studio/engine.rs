//! The machine room. One GStreamer pipeline mixes every source on the graphics card and all sounds,
//! and never stops; recordings and streams take what it encodes, each in a pipeline of its own, so
//! that a full disk or a lost connection cannot disturb anything else.

use std::{
    collections::HashMap,
    os::fd::{AsRawFd, OwnedFd},
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use cosmic::iced::futures::{Stream, channel::mpsc};
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;

use super::{
    output::{Output, Piece},
    project::{Change, Codec, Effects, From, Kind, Placed, Project, Scene, Settings, Sound, moment, placed, wide},
};

pub const VIEW: (u32, u32) = (1280, 720);

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug)]
pub enum Event {
    /// A new picture waits in `Engine::view`.
    Picture,
    /// Loudness in decibels, by the number of the sound; 0 is the mix
    Loud(u32, f64),
    /// The source is gone: a camera was pulled out, a window was closed.
    Lost(u32, String),
    /// Something that is not just one source
    Broken(String),
}

pub type View = Arc<Mutex<Option<Vec<u8>>>>;

/// Something in the pipeline that can go away again.
struct Branch {
    bin: gst::Bin,
    /// On the mixer
    pad: gst::Pad,
    /// Where it was made from; a change of this makes it anew
    made: String,
}

pub struct Engine {
    pipeline: gst::Pipeline,
    mixer: gst::Element,
    sum: gst::Element,
    pictures: gst::Element,
    sounds: gst::Element,
    seen: HashMap<u32, Branch>,
    heard: HashMap<u32, Branch>,
    /// How single programs are heard
    ears: HashMap<u32, Ear>,
    pads: Arc<Mutex<HashMap<u32, gst::Pad>>>,
    /// Screens that the portal has opened: file, node and the program of a window
    screens: HashMap<u32, (OwnedFd, u32, String)>,
    encoders: HashMap<Use, Encoder>,
    /// Take screens as plain memory: slower, but it works everywhere
    pub plain: bool,
    settings: Settings,
    /// Counts scene changes, so that a new one stops the one before
    change: Arc<AtomicU64>,
    pub view: View,
    /// Pictures that a busy computer has left out
    pub skipped: Arc<AtomicU64>,
}

/// Streams and recordings have different wishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use {
    Stream,
    File,
    Upright,
}

struct Encoder {
    /// The pictures, the mix, and the single sounds with their numbers
    parts: Vec<(gst::Bin, Option<u32>)>,
    video: gst::Element,
    takers: Takers,
    kbps: u32,
}

pub type Takers = Arc<Mutex<Vec<Arc<Output>>>>;

fn wrong(err: impl std::fmt::Display) -> String {
    err.to_string()
}

fn make(name: &str) -> Result<gst::Element> {
    gst::ElementFactory::make(name).build().map_err(|_| format!("GStreamer: {name}"))
}

/// Sets what this version of an element knows, and skips the rest.
fn set(element: &gst::Element, values: &[(&str, &str)]) {
    for (name, value) in values {
        if element.find_property(name).is_some() {
            element.set_property_from_str(name, value);
        }
    }
}

/// Lets a copy of what flows through the tee go into the part, wherever the two are.
fn branch_off(tee: &gst::Element, part: &gst::Bin) -> Result<()> {
    tee.link_pads(Some("src_%u"), part, Some("sink")).map_err(wrong)
}

/// The opposite of `branch_off`, with everything that was made on the way.
fn cut_off(part: &gst::Bin) {
    let entry = part.static_pad("sink");
    let mut at = entry.as_ref().and_then(|entry| entry.peer());
    if let (Some(from), Some(entry)) = (&at, &entry) {
        let _ = from.unlink(entry);
    }
    while let Some(pad) = at {
        let Some(owner) = pad.parent().and_downcast::<gst::Element>() else { return };
        match pad.downcast_ref::<gst::GhostPad>() {
            Some(door) => {
                at = door.target();
                let _ = owner.remove_pad(&pad);
            }
            None => {
                owner.release_request_pad(&pad);
                return;
            }
        }
    }
}

fn bin(description: &str) -> Result<gst::Bin> {
    gst::parse::bin_from_description(description, true).map_err(|err| format!("{err}: {description}"))
}

/// Crop, colours, green screen, round corners and border, all in one go. An untouched source costs
/// next to nothing.
const EFFECTS: &str = "
#ifdef GL_ES
precision highp float;
#endif
varying vec2 v_texcoord;
uniform sampler2D tex;
uniform float left, top, right, bottom, aspect, soft, corner, line, mirrored, bright, contrast, colourful;
uniform float line_r, line_g, line_b, key_r, key_g, key_b, range;

vec2 hue(vec3 c) {
    return vec2(dot(c, vec3(-0.169, -0.331, 0.5)), dot(c, vec3(0.5, -0.419, -0.081)));
}

void main() {
    vec2 at = v_texcoord;
    vec2 from = at;
    if (mirrored > 0.5) from.x = 1.0 - from.x;
    vec4 c = texture2D(tex, vec2(mix(left, 1.0 - right, from.x), mix(top, 1.0 - bottom, from.y)));
    if (range > 0.0) {
        float far = distance(hue(c.rgb), hue(vec3(key_r, key_g, key_b)));
        float seen = smoothstep(range * 0.45, range * 0.45 + 0.08, far);
        // light that the wall throws on the edges of a person
        float grey = dot(c.rgb, vec3(0.299, 0.587, 0.114));
        c.rgb = mix(vec3(grey), c.rgb, smoothstep(range * 0.45, range * 0.45 + 0.22, far));
        c.a *= seen;
    }
    float grey = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    c.rgb = clamp((mix(vec3(grey), c.rgb, colourful) - 0.5) * contrast + 0.5 + bright, 0.0, 1.0);
    if (corner > 0.0 || line > 0.0) {
        vec2 size = vec2(aspect, 1.0) / min(aspect, 1.0);
        float r = corner * 0.5;
        vec2 q = abs(at - 0.5) * size - size * 0.5 + r;
        float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
        c = mix(c, vec4(line_r, line_g, line_b, 1.0), line > 0.0 ? smoothstep(-line - soft, -line, edge) : 0.0);
        c.a *= 1.0 - smoothstep(-soft, 0.0, edge);
    }
    gl_FragColor = c;
}";

/// `width` and `height` are the pixels that the source covers in the picture.
fn uniforms(effects: &Effects, width: f32, height: f32) -> gst::Structure {
    let part = |value: u8| value as f32 / 255.0;
    let [left, top, right, bottom] = effects.crop.map(|part| part.clamp(0.0, 0.95));
    let line = effects.border_color.map(part);
    let key = effects.key.unwrap_or_default().map(part);
    gst::Structure::builder("uniforms")
        .field("left", left)
        .field("top", top)
        .field("right", right.min(0.98 - left))
        .field("bottom", bottom.min(0.98 - top))
        .field("aspect", width / height)
        .field("soft", 1.5 / width.min(height))
        .field("corner", effects.round)
        .field("line", effects.border)
        .field("mirrored", effects.mirror as u8 as f32)
        .field("bright", effects.brightness)
        .field("contrast", effects.contrast)
        .field("colourful", effects.saturation)
        .field("line_r", line[0])
        .field("line_g", line[1])
        .field("line_b", line[2])
        .field("key_r", key[0])
        .field("key_g", key[1])
        .field("key_b", key[2])
        .field("range", if effects.key.is_some() { effects.key_range.max(0.02) } else { 0.0 })
        .build()
}

impl Engine {
    pub fn new(settings: &Settings) -> Result<(Self, impl Stream<Item = Event> + Send + use<>)> {
        gst::init().map_err(wrong)?;
        let (width, height) = settings.size();
        let fps = settings.fps;
        let (view_width, view_height) = VIEW;
        let pipeline = gst::parse::launch(&format!(
            "glvideomixer name=mixer background=black force-live=true latency=30000000 \
             ! video/x-raw(memory:GLMemory),format=RGBA,width={width},height={height},framerate={fps}/1 \
             ! tee name=pictures allow-not-linked=true \
             pictures. ! queue leaky=downstream max-size-buffers=2 \
             ! videorate name=pace drop-only=true max-rate=30 ! glcolorscale \
             ! video/x-raw(memory:GLMemory),width={view_width},height={view_height},pixel-aspect-ratio=1/1 \
             ! gldownload ! video/x-raw,format=RGBA ! appsink name=view sync=false async=false max-buffers=1 drop=true \
             gltestsrc is-live=true pattern=black ! video/x-raw(memory:GLMemory),width=16,height=16,framerate={fps}/1 \
             ! mixer.sink_0 \
             audiomixer name=sum force-live=true latency=30000000 \
             ! audio/x-raw,format=F32LE,rate=48000,channels=2,layout=interleaved \
             ! level name=level-0 interval=60000000 ! tee name=sounds allow-not-linked=true \
             audiotestsrc is-live=true wave=silence ! audio/x-raw,rate=48000,channels=2 ! sum.sink_0"
        ))
        .map_err(wrong)?
        .downcast::<gst::Pipeline>()
        .map_err(|_| "pipeline")?;
        // the clock of a sound card may stop when it is pulled out
        pipeline.use_clock(Some(&gst::SystemClock::obtain()));
        let part = |name: &str| pipeline.by_name(name).ok_or_else(|| name.to_string());
        let (mixer, sum) = (part("mixer")?, part("sum")?);
        let (pictures, sounds) = (part("pictures")?, part("sounds")?);
        let base = mixer.static_pad("sink_0").ok_or("sink_0")?;
        base.set_properties(&[("width", &(width as i32)), ("height", &(height as i32)), ("zorder", &0u32)]);

        let (send, events) = mpsc::unbounded();
        let view = View::default();
        let screen = part("view")?.downcast::<gst_app::AppSink>().map_err(|_| "appsink")?;
        let (slot, ring) = (view.clone(), send.clone());
        let new_picture = move |sink: &gst_app::AppSink| {
            let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
            let data = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
            // nobody has taken the last one yet: no need to ring again
            if slot.lock().unwrap().replace(data.to_vec()).is_none() {
                let _ = ring.unbounded_send(Event::Picture);
            }
            Ok(gst::FlowSuccess::Ok)
        };
        screen.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(new_picture).build());

        let bus = pipeline.bus().ok_or("bus")?;
        std::thread::spawn(move || {
            for message in bus.iter_timed(gst::ClockTime::NONE) {
                // the engine is gone
                if message.type_() == gst::MessageType::Application {
                    break;
                }
                if let gst::MessageView::StateChanged(change) = message.view()
                    && change.current() == gst::State::Null
                {
                    continue;
                }
                if let Some(event) = understand(&message)
                    && send.unbounded_send(event).is_err()
                {
                    break;
                }
            }
        });
        let engine = Self {
            pipeline,
            mixer,
            sum,
            pictures,
            sounds,
            seen: HashMap::new(),
            heard: HashMap::new(),
            ears: HashMap::new(),
            pads: Arc::default(),
            screens: HashMap::new(),
            encoders: HashMap::new(),
            plain: false,
            settings: settings.clone(),
            change: Arc::default(),
            view,
            skipped: Arc::default(),
        };
        keep_up(&engine.mixer, fps, engine.skipped.clone());
        engine.pipeline.set_state(gst::State::Playing).map_err(|_| "The graphics card does not play along")?;
        Ok((engine, events))
    }

    /// The portal has opened a screen or a window for this source.
    pub fn open_screen(&mut self, id: u32, file: OwnedFd, node: u32, program: String) {
        self.drop_source(id);
        self.screens.insert(id, (file, node, program));
    }

    pub fn has_screen(&self, id: u32) -> bool {
        self.screens.contains_key(&id)
    }

    /// Makes a source anew, for one that was lost.
    pub fn forget(&mut self, id: u32) {
        self.drop_source(id);
        self.screens.remove(&id);
        self.drop_sound(id);
    }

    /// The programs whose windows are recorded.
    /// shortcut: of all scenes, not only the one that is shown; when somebody needs them apart
    pub fn windows(&self) -> Vec<String> {
        let mut all: Vec<String> = self.screens.values().map(|(.., program)| program.clone()).collect();
        all.retain(|program| !program.is_empty());
        all.sort();
        all.dedup();
        all
    }

    fn drop_sound(&mut self, id: u32) {
        self.ears.remove(&id);
        if let Some(branch) = self.heard.remove(&id) {
            // its track goes on in silence, and hears it again when it comes back
            for encoder in self.encoders.values() {
                for (track, _) in encoder.parts.iter().filter(|(_, sound)| *sound == Some(id)) {
                    cut_off(track);
                }
            }
            self.remove(branch, &self.sum.clone());
        }
    }

    /// A sound that joins while something with tracks is being recorded
    fn join_tracks(&self, id: u32) {
        let Some(copy) = self.heard.get(&id).and_then(|branch| branch.bin.by_name("copy")) else { return };
        for encoder in self.encoders.values() {
            for (track, _) in encoder.parts.iter().filter(|(_, sound)| *sound == Some(id)) {
                let _ = branch_off(&copy, track);
            }
        }
    }

    fn drop_source(&mut self, id: u32) {
        self.pads.lock().unwrap().remove(&id);
        if let Some(branch) = self.seen.remove(&id) {
            self.remove(branch, &self.mixer.clone());
        }
    }

    fn remove(&self, branch: Branch, mixer: &gst::Element) {
        let bin = branch.bin.clone();
        if let Some(from) = branch.pad.peer() {
            let _ = from.unlink(&branch.pad);
        }
        mixer.release_request_pad(&branch.pad);
        let _ = bin.set_state(gst::State::Null);
        let _ = self.pipeline.remove(&bin);
    }

    /// Brings the pipeline in line with the project, all but the places of the sources and the size
    /// of the whole picture. Gives what could not be started.
    pub fn follow(&mut self, project: &Project) -> Vec<(u32, String)> {
        let (height, fps) = (self.settings.height, self.settings.fps);
        self.settings = Settings { height, fps, ..project.settings.clone() };
        let mut troubles = Vec::new();
        let gone: Vec<u32> = self.seen.keys().filter(|id| project.source(**id).is_none()).copied().collect();
        for id in gone {
            self.drop_source(id);
            self.screens.remove(&id);
        }
        for source in &project.sources {
            let made = match &source.kind {
                // these are painted by `paint`
                Kind::Text { .. } | Kind::Chat | Kind::Image { .. } | Kind::Color { .. } => "painted".into(),
                Kind::Screen { .. } => "screen".into(),
                other => format!("{other:?}"),
            };
            if self.seen.get(&source.id).is_some_and(|branch| branch.made == made) {
                continue;
            }
            self.drop_source(source.id);
            if matches!(source.kind, Kind::Screen { .. }) && !self.has_screen(source.id) {
                continue;
            }
            if let Err(err) = self.add_source(source.id, &source.kind, made) {
                troubles.push((source.id, err));
            }
        }
        for source in &project.sources {
            let item = project.scene().items.iter().find(|item| item.source == source.id);
            self.set_effects(source.id, &source.effects, item.map_or((1.0, 1.0), |item| (item.w, item.h)));
        }

        let mut wanted: Vec<Sound> = project.sounds.clone();
        for source in &project.sources {
            if let Kind::Media { .. } = source.kind {
                wanted.push(Sound { id: source.id, volume: source.volume, muted: source.muted, ..Default::default() });
            }
        }
        let gone: Vec<u32> =
            self.heard.keys().filter(|id| !wanted.iter().any(|sound| sound.id == **id)).copied().collect();
        for id in gone {
            self.drop_sound(id);
        }
        for sound in &wanted {
            let is_media = project.source(sound.id).is_some();
            let windows = if sound.from == From::Windows { self.windows() } else { vec![] };
            let made = format!("{:?} {} {windows:?}", sound.from, sound.clean);
            if !is_media && self.heard.get(&sound.id).is_none_or(|branch| branch.made != made) {
                self.drop_sound(sound.id);
                if let Err(err) = self.add_sound(sound, made) {
                    troubles.push((sound.id, err));
                }
            }
            self.set_volume(sound.id, sound.volume, sound.muted);
        }
        troubles
    }

    /// Puts something that makes pictures behind the effects and into the mixer.
    fn join(&mut self, id: u32, bin: gst::Bin, made: String) -> Result<()> {
        bin.set_property("name", format!("part-{id}"));
        self.pipeline.add(&bin).map_err(wrong)?;
        let pad = self.mixer.request_pad_simple("sink_%u").ok_or("sink_%u")?;
        pad.set_property("alpha", 0.0f64);
        let from = bin.static_pad("src").ok_or("src")?;
        let linked = from.link(&pad).map_err(wrong);
        self.pads.lock().unwrap().insert(id, pad.clone());
        self.seen.insert(id, Branch { bin: bin.clone(), pad, made });
        linked?;
        bin.sync_state_with_parent().map_err(wrong)
    }

    fn add_source(&mut self, id: u32, kind: &Kind, made: String) -> Result<()> {
        let end = "glupload ! glcolorconvert ! video/x-raw(memory:GLMemory),format=RGBA ! glshader name=effects";
        let queue = "queue leaky=downstream max-size-buffers=3 max-size-time=0 max-size-bytes=0";
        let head = match kind {
            Kind::Screen { .. } => {
                let form = if self.plain { " ! video/x-raw" } else { "" };
                format!("pipewiresrc name=from do-timestamp=true keepalive-time=500{form}")
            }
            // the first of these that the camera can do is taken
            Kind::Camera { .. } => "v4l2src name=from do-timestamp=true ! capsfilter caps=\
                \"image/jpeg,width=1920,height=1080,framerate=(fraction)[30/1,60/1];\
                image/jpeg,width=1280,height=720,framerate=(fraction)[30/1,60/1];\
                video/x-raw,width=1280,height=720,framerate=(fraction)[24/1,60/1];image/jpeg;video/x-raw\" \
                ! decodebin ! videoconvert"
                .to_string(),
            Kind::Media { .. } => return self.add_media(id, kind, made),
            _ => "appsrc name=from is-live=true format=time do-timestamp=true max-buffers=1 leaky-type=downstream".into(),
        };
        let bin = bin(&format!("{head} ! {queue} ! {end}"))?;
        let from = bin.by_name("from").ok_or("from")?;
        match kind {
            Kind::Screen { .. } => {
                let (file, node, _) = self.screens.get(&id).ok_or("screen")?;
                from.set_property("fd", file.as_raw_fd());
                from.set_property("path", node.to_string());
            }
            Kind::Camera { device } => from.set_property("device", device),
            _ => {}
        }
        bin.by_name("effects").ok_or("effects")?.set_property("fragment", EFFECTS);
        self.join(id, bin, made)
    }

    /// A film brings pictures and perhaps sound.
    fn add_media(&mut self, id: u32, kind: &Kind, made: String) -> Result<()> {
        let Kind::Media { path, again } = kind else { return Err("media".into()) };
        let address = gst::glib::filename_to_uri(path, None).map_err(wrong)?;
        let sees = bin(
            "queue name=in max-size-time=1000000000 max-size-buffers=0 max-size-bytes=0 ! videoconvert \
             ! identity sync=true ! glupload ! glcolorconvert \
             ! video/x-raw(memory:GLMemory),format=RGBA ! glshader name=effects",
        )?;
        sees.by_name("effects").ok_or("effects")?.set_property("fragment", EFFECTS);
        let film = gst::ElementFactory::make("uridecodebin3")
            .property("uri", address.as_str())
            .property("instant-uri", true)
            .build()
            .map_err(wrong)?;
        if *again {
            // asking for the same film again while it ends makes a loop without a gap
            film.connect("about-to-finish", false, move |values| {
                let film = values[0].get::<gst::Element>().ok()?;
                film.set_property("uri", film.property::<String>("uri"));
                None
            });
        }
        sees.add(&film).map_err(wrong)?;
        let entry = sees.static_pad("sink").ok_or("sink")?;
        let inside = sees.by_name("in").and_then(|queue| queue.static_pad("sink")).ok_or("sink")?;
        // the entry was for the outside, but the film is inside
        sees.remove_pad(&entry).map_err(wrong)?;
        let hears = self.sound_end(id)?;
        hears.set_property("name", format!("part-{id}-sound"));
        sees.add(&hears).map_err(wrong)?;
        let way_out = gst::GhostPad::with_target(&hears.static_pad("src").ok_or("src")?).map_err(wrong)?;
        way_out.set_property("name", "sound");
        way_out.set_active(true).map_err(wrong)?;
        sees.add_pad(&way_out).map_err(wrong)?;
        let sum = self.sum.request_pad_simple("sink_%u").ok_or("sink_%u")?;
        let ear = hears.static_pad("sink").ok_or("sink")?;
        film.connect_pad_added(move |_, pad| {
            let to = if pad.name().starts_with("video") { &inside } else { &ear };
            if !to.is_linked() {
                let _ = pad.link(to);
            }
        });
        self.join(id, sees.clone(), made)?;
        way_out.link(&sum).map_err(wrong)?;
        self.heard.insert(id, Branch { bin: hears, pad: sum, made: String::new() });
        self.join_tracks(id);
        Ok(())
    }

    fn sound_end(&self, id: u32) -> Result<gst::Bin> {
        bin(&format!(
            "queue name=in ! audioconvert ! audioresample \
             ! audio/x-raw,format=F32LE,rate=48000,channels=2,layout=interleaved \
             ! volume name=volume ! level name=level-{id} interval=60000000 ! tee name=copy allow-not-linked=true"
        ))
        .and_then(|bin| {
            // the way out is one of the copies, others are for tracks of their own
            let copy = bin.by_name("copy").ok_or("copy")?;
            let out = copy.request_pad_simple("src_%u").ok_or("src_%u")?;
            let out = gst::GhostPad::with_target(&out).map_err(wrong)?;
            out.set_property("name", "src");
            bin.add_pad(&out).map_err(wrong)?;
            Ok(bin)
        })
    }

    fn add_sound(&mut self, sound: &Sound, made: String) -> Result<()> {
        let from = make("pulsesrc")?;
        set(&from, &[("provide-clock", "false"), ("do-timestamp", "true"), ("client-name", "Ween Studio")]);
        match &sound.from {
            From::Desktop => from.set_property("device", "@DEFAULT_MONITOR@"),
            From::Microphone(name) if name.is_empty() => from.set_property("device", "@DEFAULT_SOURCE@"),
            From::Microphone(name) => from.set_property("device", name),
            From::Program(_) | From::Windows => {
                let whose = match &sound.from {
                    From::Program(name) => Whose::Program(name.clone()),
                    _ => Whose::Windows(self.windows()),
                };
                self.ears.remove(&sound.id);
                self.ears.insert(sound.id, Ear::new(whose, sound.id)?);
                from.set_property("device", format!("{}.monitor", ear(sound.id)));
            }
        }
        let end = self.sound_end(sound.id)?;
        let whole = gst::Bin::with_name(&format!("part-{}", sound.id));
        whole.add_many([&from]).map_err(wrong)?;
        whole.add(&end).map_err(wrong)?;
        if sound.clean {
            let clean = bin(
                "audioconvert ! audioresample ! audio/x-raw,format=S16LE,rate=48000,channels=1 \
                 ! webrtcdsp echo-cancel=false noise-suppression=true noise-suppression-level=high \
                   gain-control=true high-pass-filter=true",
            )?;
            whole.add(&clean).map_err(wrong)?;
            gst::Element::link_many([&from, clean.upcast_ref(), end.upcast_ref()]).map_err(wrong)?;
        } else {
            from.link(&end).map_err(wrong)?;
        }
        let out = gst::GhostPad::with_target(&end.static_pad("src").ok_or("src")?).map_err(wrong)?;
        whole.add_pad(&out).map_err(wrong)?;
        self.pipeline.add(&whole).map_err(wrong)?;
        let pad = self.sum.request_pad_simple("sink_%u").ok_or("sink_%u")?;
        self.heard.insert(sound.id, Branch { bin: whole.clone(), pad: pad.clone(), made });
        out.link(&pad).map_err(wrong)?;
        self.join_tracks(sound.id);
        whole.sync_state_with_parent().map_err(wrong)
    }

    fn set_volume(&self, id: u32, volume: f64, muted: bool) {
        if let Some(knob) = self.heard.get(&id).and_then(|branch| branch.bin.by_name("volume")) {
            knob.set_properties(&[("volume", &volume.clamp(0.0, 4.0)), ("mute", &muted)]);
        }
    }

    /// `size` is the part of the picture that the source covers.
    pub fn set_effects(&self, id: u32, effects: &Effects, size: (f32, f32)) {
        let (width, height) = self.settings.size();
        let (width, height) = ((size.0 * width as f32).max(1.0), (size.1 * height as f32).max(1.0));
        if let Some(shader) = self.seen.get(&id).and_then(|branch| branch.bin.by_name("effects")) {
            shader.set_property("uniforms", uniforms(effects, width, height));
        }
    }

    /// Gives a painted source its picture: RGBA, width and height.
    pub fn paint(&self, id: u32, data: Vec<u8>, width: u32, height: u32) {
        let from = self.seen.get(&id).and_then(|branch| branch.bin.by_name("from"));
        let Some(from) = from.and_then(|from| from.downcast::<gst_app::AppSrc>().ok()) else { return };
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "RGBA")
            .field("width", width as i32)
            .field("height", height as i32)
            .field("framerate", gst::Fraction::new(0, 1))
            .build();
        let sample = gst::Sample::builder().buffer(&gst::Buffer::from_slice(data)).caps(&caps).build();
        let _ = from.push_sample(&sample);
    }

    /// The size of the pictures that a source delivers, once it does.
    pub fn size_of(&self, id: u32) -> Option<(i32, i32)> {
        let shader = self.seen.get(&id)?.bin.by_name("effects")?;
        let caps = shader.static_pad("sink")?.current_caps()?;
        let shape = caps.structure(0)?;
        Some((shape.get("width").ok()?, shape.get("height").ok()?))
    }

    /// Something is being moved with the mouse: the picture on the screen has to keep up with it.
    pub fn hurry(&self, on: bool) {
        if let Some(pace) = self.pipeline.by_name("pace") {
            pace.set_property("max-rate", if on { 60 } else { 30 });
        }
    }

    pub fn place(&self, scene: &Scene) {
        self.change.fetch_add(1, Relaxed);
        put(&self.pads, &placed(scene), self.settings.size());
    }

    /// Moves from one scene to the next.
    pub fn change(&self, from: Scene, to: Scene, change: Change, time: Duration) {
        let mine = self.change.fetch_add(1, Relaxed) + 1;
        let (count, pads) = (self.change.clone(), self.pads.clone());
        let (size, frame) = (self.settings.size(), Duration::from_secs(1) / self.settings.fps);
        std::thread::spawn(move || {
            let start = Instant::now();
            while count.load(Relaxed) == mine {
                let t = start.elapsed().as_secs_f32() / time.as_secs_f32();
                put(&pads, &moment(change, &from, &to, t), size);
                if t >= 1.0 {
                    break;
                }
                std::thread::sleep(frame);
            }
        });
    }

    // ------------------------------------------------------------ encoding

    /// Lets an output have the encoded pictures and sounds of this use, and starts encoding if
    /// nobody has asked for it before.
    pub fn attach(&mut self, purpose: Use, output: Arc<Output>) -> Result<()> {
        if !self.encoders.contains_key(&purpose) {
            let encoder = self.encoder(purpose)?;
            self.encoders.insert(purpose, encoder);
        }
        let encoder = &self.encoders[&purpose];
        encoder.takers.lock().unwrap().push(output);
        self.key_picture(purpose);
        Ok(())
    }

    /// Every output begins with a whole picture, so ask for one instead of waiting for it.
    pub fn key_picture(&self, purpose: Use) {
        if let Some(encoder) = self.encoders.get(&purpose) {
            let wish = gst::Structure::builder("GstForceKeyUnit").field("all-headers", true).build();
            if let Some(pad) = encoder.video.static_pad("src") {
                pad.send_event(gst::event::CustomUpstream::new(wish));
            }
        }
    }

    /// Takes an output away again; the last one switches the encoder off.
    pub fn detach(&mut self, purpose: Use, output: &Arc<Output>) {
        let Some(encoder) = self.encoders.get(&purpose) else { return };
        let mut takers = encoder.takers.lock().unwrap();
        takers.retain(|taker| !Arc::ptr_eq(taker, output));
        let idle = takers.is_empty();
        drop(takers);
        if idle && let Some(encoder) = self.encoders.remove(&purpose) {
            for (part, _) in encoder.parts {
                cut_off(&part);
                let _ = part.set_state(gst::State::Null);
                let _ = self.pipeline.remove(&part);
            }
        }
    }

    /// How many sounds come after the picture: the mix, and those with a track of their own.
    pub fn tracks(&self, purpose: Use) -> usize {
        match self.encoders.get(&purpose) {
            Some(encoder) => encoder.parts.len() - 1,
            None if purpose == Use::Stream || !self.settings.tracks => 1,
            None => self.heard.len() + 1,
        }
    }

    pub fn codec(&self, purpose: Use) -> Codec {
        if purpose == Use::File { self.settings.codec } else { Codec::H264 }
    }

    /// Slow networks get a smaller stream, and more again when they recover.
    pub fn set_kbps(&mut self, kbps: u32) {
        if let Some(encoder) = self.encoders.get_mut(&Use::Stream)
            && encoder.kbps != kbps
        {
            encoder.kbps = kbps;
            let unit = if encoder.video.type_().name().contains("OpenH264") { 1000 } else { 1 };
            set(&encoder.video, &[("bitrate", &(kbps * unit).to_string())]);
        }
    }

    pub fn kbps(&self) -> u32 {
        self.encoders.get(&Use::Stream).map_or(0, |encoder| encoder.kbps)
    }

    fn encoder(&self, purpose: Use) -> Result<Encoder> {
        let settings = &self.settings;
        let codec = self.codec(purpose);
        let name = encoder_for(codec).ok_or("There is no encoder for this format")?;
        let kbps = settings.stream_kbps;
        let (width, height) = match purpose {
            Use::Stream if settings.stream_height != 0 && settings.stream_height < settings.height => {
                (wide(settings.stream_height), settings.stream_height)
            }
            // the middle of the picture, 9:16
            Use::Upright => ((settings.height * 9 / 16).next_multiple_of(2), settings.height),
            _ => settings.size(),
        };
        let shape = if purpose == Use::Upright {
            let side = 0.5 - width as f32 / wide(settings.height) as f32 / 2.0;
            format!("gltransformation name=upright scale-x={} ! ", 1.0 / (1.0 - 2.0 * side))
        } else {
            String::new()
        };
        let (parser, form) = match codec {
            Codec::H264 => ("h264parse config-interval=-1", "video/x-h264,stream-format=avc,alignment=au"),
            Codec::Hevc => ("h265parse config-interval=-1", "video/x-h265,stream-format=hvc1,alignment=au"),
            Codec::Av1 => ("av1parse", "video/x-av1,stream-format=obu-stream,alignment=tu"),
        };
        let input = if name == "x264enc" || name == "x265enc" || name.starts_with("svt") || name == "openh264enc" {
            "I420"
        } else {
            "NV12"
        };
        let pictures = bin(&format!(
            "queue max-size-buffers=8 max-size-time=0 max-size-bytes=0 ! {shape}glcolorscale \
             ! video/x-raw(memory:GLMemory),width={width},height={height},pixel-aspect-ratio=1/1 \
             ! glcolorconvert ! video/x-raw(memory:GLMemory),format={input} ! gldownload ! video/x-raw,format={input} \
             ! queue max-size-buffers=4 max-size-time=0 max-size-bytes=0 ! {name} name=encoder ! {parser} ! {form} \
             ! appsink name=out sync=false async=false"
        ))?;
        let video = pictures.by_name("encoder").ok_or("encoder")?;
        tune(&video, name, purpose, settings);
        let takers = Takers::default();
        let mut parts = vec![(pictures, None, Some(self.pictures.clone()))];
        parts.push((self.sound_encoder(purpose, false)?, None, Some(self.sounds.clone())));
        if self.tracks(purpose) > 1 {
            let mut each: Vec<_> = self.heard.iter().collect();
            each.sort_by_key(|(id, _)| **id);
            for (id, branch) in each {
                parts.push((self.sound_encoder(purpose, true)?, Some(*id), branch.bin.by_name("copy")));
            }
        }
        let mut done = Vec::new();
        for (track, (part, sound, tee)) in parts.into_iter().enumerate() {
            let out = part.by_name("out").and_downcast::<gst_app::AppSink>().ok_or("out")?;
            let takers = takers.clone();
            let give = move |sink: &gst_app::AppSink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(piece) = Piece::new(track, &sample) {
                    for taker in takers.lock().unwrap().iter() {
                        taker.take(&piece);
                    }
                }
                Ok(gst::FlowSuccess::Ok)
            };
            out.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(give).build());
            self.pipeline.add(&part).map_err(wrong)?;
            part.sync_state_with_parent().map_err(wrong)?;
            branch_off(&tee.ok_or("tee")?, &part)?;
            done.push((part, sound));
        }
        Ok(Encoder { parts: done, video, takers, kbps })
    }

    /// A track of its own must never dry up, a file would wait for it.
    fn sound_encoder(&self, purpose: Use, steady: bool) -> Result<gst::Bin> {
        let rate = if purpose == Use::Stream { 160_000 } else { 256_000 };
        let name = if gst::ElementFactory::find("fdkaacenc").is_some() { "fdkaacenc" } else { "avenc_aac" };
        let keep = if steady {
            "! audiomixer name=keep force-live=true latency=30000000 ! audio/x-raw,rate=48000,channels=2"
        } else {
            ""
        };
        let silence = if steady {
            "audiotestsrc is-live=true wave=silence ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! keep."
        } else {
            ""
        };
        bin(&format!(
            "queue max-size-time=2000000000 max-size-buffers=0 max-size-bytes=0 {keep} ! audioconvert ! audioresample \
             ! {name} bitrate={rate} ! aacparse ! audio/mpeg,mpegversion=4,stream-format=raw \
             ! appsink name=out sync=false async=false {silence}"
        ))
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.change.fetch_add(1, Relaxed);
        let _ = self.pipeline.set_state(gst::State::Null);
        if let Some(bus) = self.pipeline.bus() {
            let _ = bus.post(gst::message::Application::new(gst::Structure::new_empty("end")));
        }
    }
}

/// Without this, the pictures of an overloaded computer would come later and later, and end before
/// the sound does. The mixer leaves some out as soon as it hears that they are late.
fn keep_up(mixer: &gst::Element, fps: u32, skipped: Arc<AtomicU64>) {
    let last = AtomicU64::new(0);
    let Some(way_out) = mixer.static_pad("src") else { return };
    let mixer = mixer.downgrade();
    way_out.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
        let time = info.buffer().and_then(|buffer| buffer.pts());
        let now = mixer.upgrade().and_then(|mixer| mixer.current_running_time());
        if let (Some(time), Some(now)) = (time, now) {
            let before = last.swap(time.nseconds(), Relaxed);
            let missing = (time.nseconds().saturating_sub(before) * u64::from(fps) + 500_000_000) / 1_000_000_000;
            if before > 0 && missing > 1 {
                skipped.fetch_add(missing - 1, Relaxed);
            }
            let late = now.saturating_sub(time);
            if late > gst::ClockTime::from_mseconds(250) {
                let late = late.nseconds() as i64;
                pad.send_event(gst::event::Qos::new(gst::QOSType::Underflow, 2.0, late, time));
            }
        }
        gst::PadProbeReturn::Ok
    });
}

fn put(pads: &Mutex<HashMap<u32, gst::Pad>>, places: &[Placed], (width, height): (u32, u32)) {
    let (width, height) = (width as f32, height as f32);
    for (id, pad) in pads.lock().unwrap().iter() {
        let Some(at) = places.iter().position(|place| place.source == *id) else {
            pad.set_property("alpha", 0.0f64);
            continue;
        };
        let place = &places[at];
        // the ends are rounded, not the lengths: otherwise a line of one pixel may stay free at the edge
        let pixels = |part: f32, all: f32| (part * all).round() as i32;
        let (x, y) = (pixels(place.x, width), pixels(place.y, height));
        pad.set_properties(&[
            ("xpos", &x),
            ("ypos", &y),
            ("width", &(pixels(place.x + place.w, width) - x).max(1)),
            ("height", &(pixels(place.y + place.h, height) - y).max(1)),
            ("zorder", &(at as u32 + 1)),
            ("alpha", &(place.alpha.clamp(0.0, 1.0) as f64)),
        ]);
    }
}

/// The number of the source that a message is about.
fn whose(element: Option<&gst::Object>) -> Option<u32> {
    let mut at = element.cloned();
    while let Some(object) = at {
        if let Some(rest) = object.name().strip_prefix("part-") {
            return rest.split('-').next()?.parse().ok();
        }
        at = object.parent();
    }
    None
}

fn understand(message: &gst::Message) -> Option<Event> {
    match message.view() {
        gst::MessageView::Element(element) => {
            let level = element.structure().filter(|level| level.name() == "level")?;
            let id = message.src()?.name().strip_prefix("level-")?.parse().ok()?;
            let peaks = level.get::<gst::glib::ValueArray>("peak").ok()?;
            let loudest = peaks.iter().filter_map(|peak| peak.get::<f64>().ok()).fold(-90.0, f64::max);
            Some(Event::Loud(id, loudest))
        }
        gst::MessageView::Error(error) => {
            let text = error.error().message().to_string();
            eprintln!("{text} {}", error.debug().unwrap_or_default());
            Some(match whose(message.src()) {
                Some(id) => Event::Lost(id, text),
                None => Event::Broken(text),
            })
        }
        _ => None,
    }
}

/// The encoders that can make a format, the best first: graphics cards, then the processor.
fn candidates(codec: Codec) -> &'static [&'static str] {
    match codec {
        Codec::H264 => &["nvautogpuh264enc", "nvh264enc", "vah264enc", "vah264lpenc", "x264enc", "openh264enc"],
        Codec::Hevc => &["nvautogpuh265enc", "nvh265enc", "vah265enc", "vah265lpenc", "x265enc"],
        Codec::Av1 => &["nvautogpuav1enc", "nvav1enc", "vaav1enc", "vaav1lpenc", "svtav1enc"],
    }
}

/// The best encoder that really works here. Trying takes a moment, so the answer is kept.
pub fn encoder_for(codec: Codec) -> Option<&'static str> {
    static KNOWN: LazyLock<Mutex<HashMap<Codec, Option<&'static str>>>> = LazyLock::new(Default::default);
    let mut known = KNOWN.lock().unwrap();
    *known.entry(codec).or_insert_with(|| candidates(codec).iter().copied().find(|name| works(name)))
}

fn works(name: &str) -> bool {
    if gst::ElementFactory::find(name).is_none() {
        return false;
    }
    let trial = gst::parse::launch(&format!(
        "videotestsrc num-buffers=4 ! video/x-raw,width=1280,height=720,framerate=30/1 ! videoconvert ! {name} ! fakesink"
    ));
    let Ok(trial) = trial else { return false };
    let good = trial.set_state(gst::State::Playing).is_ok()
        && trial.bus().is_some_and(|bus| {
            let ends = [gst::MessageType::Eos, gst::MessageType::Error];
            bus.timed_pop_filtered(gst::ClockTime::from_seconds(5), &ends)
                .is_some_and(|message| message.type_() == gst::MessageType::Eos)
        });
    let _ = trial.set_state(gst::State::Null);
    good
}

pub fn on_graphics_card(name: &str) -> bool {
    name.starts_with("nv") || name.starts_with("va")
}

fn tune(encoder: &gst::Element, name: &str, purpose: Use, settings: &Settings) {
    let every = (settings.fps * 2).to_string();
    let kbps = settings.stream_kbps.to_string();
    let common = [
        ("key-int-max", every.as_str()),
        ("gop-size", &every),
        ("b-frames", "0"),
        ("bframes", "0"),
        ("zerolatency", "true"),
        ("aud", "false"),
    ];
    set(encoder, &common);
    if purpose == Use::Stream {
        match name {
            "x264enc" => set(encoder, &[("pass", "cbr"), ("speed-preset", "veryfast"), ("tune", "zerolatency")]),
            "openh264enc" => set(encoder, &[("rate-control", "bitrate"), ("complexity", "low")]),
            _ => set(encoder, &[("rate-control", "cbr"), ("preset", "p4"), ("target-usage", "4")]),
        }
        let bits = if name == "openh264enc" { format!("{kbps}000") } else { kbps };
        set(encoder, &[("bitrate", &bits)]);
        return;
    }
    let steps = match settings.codec {
        Codec::Av1 if purpose == Use::File => ["150", "120", "95", "60"],
        _ => ["30", "25", "21", "16"],
    };
    let step = steps[settings.quality as usize];
    match name {
        "x264enc" => set(encoder, &[("pass", "quant"), ("quantizer", step), ("speed-preset", "superfast")]),
        "x265enc" => set(encoder, &[("qp", step), ("speed-preset", "ultrafast"), ("option-string", "bframes=0")]),
        "svtav1enc" => set(encoder, &[("crf", if step == "60" { "18" } else { "30" }), ("preset", "10")]),
        "openh264enc" => set(encoder, &[("rate-control", "quality"), ("bitrate", "20000000"), ("complexity", "low")]),
        _ => set(
            encoder,
            &[
                ("rate-control", if name.starts_with("nv") { "constqp" } else { "cqp" }),
                ("qpi", step),
                ("qpp", step),
                ("qp-i", step),
                ("qp-p", step),
                ("qp-const-i", step),
                ("qp-const-p", step),
                ("preset", "p4"),
            ],
        ),
    }
}

/// Something that plays now
struct Playing {
    /// The names of its program, the one for people first
    names: [String; 2],
    /// Everything else it may be called
    also: Vec<String>,
    process: String,
    stream: u64,
}

/// Whose sound somebody wants
enum Whose {
    Program(String),
    /// By the names that windows give their programs
    Windows(Vec<String>),
}

impl Whose {
    fn is(&self, playing: &Playing) -> bool {
        match self {
            Whose::Program(name) => playing.names.contains(name),
            Whose::Windows(windows) => windows.iter().any(|window| match window.strip_prefix("steam_app_") {
                // what Steam runs through Proton is called "wine" by the mixer
                Some(number) => {
                    let about = std::fs::read(format!("/proc/{}/environ", playing.process)).unwrap_or_default();
                    let marks = ["SteamAppId", "SteamGameId"].map(|mark| format!("{mark}={number}"));
                    about.split(|byte| *byte == 0).any(|entry| marks.iter().any(|mark| entry == mark.as_bytes()))
                }
                None => playing.names.iter().chain(&playing.also).any(|name| same_program(window, name)),
            }),
        }
    }
}

/// Windows and sounds write the same program differently: org.mozilla.firefox and Firefox.
fn same_program(window: &str, name: &str) -> bool {
    let plain = |word: &str| -> String { word.chars().filter(|letter| letter.is_alphanumeric()).collect() };
    let words = |name: &str| -> Vec<String> {
        let name = name.to_lowercase();
        let name = name.trim_end_matches(".exe").trim_end_matches(".bin");
        let parts: Vec<&str> = name.split('.').collect();
        // the last part says the most, the first is only "org" or "com"
        if parts.len() > 2 { parts[1..].iter().rev().map(|part| plain(part)).collect() } else { vec![plain(name)] }
    };
    let (window, name) = (words(window), words(name));
    let begins = |long: &str, short: &str| short.len() > 3 && long.starts_with(short);
    !name[0].is_empty()
        && (window.contains(&name[0]) || begins(&window[0], &name[0]) || begins(&name[0], &window[0]))
}

/// The program of the window that is behind a picture of the desktop
pub fn window_program(node: u32) -> String {
    let dump: Vec<serde_json::Value> = serde_json::from_slice(&run("pw-dump", &[&node.to_string()])).unwrap_or_default();
    let name = dump.iter().find_map(|thing| thing["info"]["props"]["ween.app-id"].as_str());
    name.unwrap_or_default().to_string()
}

fn playing(dump: &[u8]) -> Vec<Playing> {
    let all: Vec<serde_json::Value> = serde_json::from_slice(dump).unwrap_or_default();
    all.iter()
        .filter_map(|thing| {
            let about = &thing["info"]["props"];
            // some programs tell about themselves only once, where they have connected
            let client = all.iter().find(|other| !about["client.id"].is_null() && other["id"] == about["client.id"]);
            let word = |key: &str| {
                let there = client.map(|client| &client["info"]["props"][key]);
                match [Some(&about[key]), there].into_iter().flatten().find(|value| !value.is_null()) {
                    Some(serde_json::Value::String(word)) => word.clone(),
                    Some(other) => other.to_string(),
                    None => String::new(),
                }
            };
            if word("media.class") != "Stream/Output/Audio" || word("application.name") == "Ween Studio" {
                return None;
            }
            let (node, file) = (word("node.name"), word("application.process.binary"));
            // every app made with Chromium calls itself like that
            let name = if node.starts_with("Chromium") && !file.is_empty() { file.clone() } else { node.clone() };
            let real = word("pipewire.access.portal.app_id");
            let also = vec![word("application.name"), word("application.id"), file, real];
            let process = word("application.process.id");
            Some(Playing { names: [name, node], also, process, stream: thing["id"].as_u64()? })
        })
        .collect()
}

fn run(program: &str, arguments: &[&str]) -> Vec<u8> {
    let output = std::process::Command::new(program).args(arguments).stderr(std::process::Stdio::null()).output();
    output.map(|output| output.stdout).unwrap_or_default()
}

/// Programs that play something now.
pub fn programs() -> Vec<String> {
    let mut names: Vec<String> = playing(&run("pw-dump", &[])).into_iter().map(|playing| playing.names[0].clone()).collect();
    names.sort();
    names.dedup();
    names
}

fn ear(id: u32) -> String {
    format!("ween-studio-{id}")
}

/// A silent loudspeaker that gets a copy of everything some programs play, whenever they play.
struct Ear {
    module: String,
    watch: std::process::Child,
}

impl Ear {
    fn new(whose: Whose, id: u32) -> Result<Self> {
        let name = ear(id);
        let ours = format!("sink_name={name} ");
        // one that an accident has left behind
        for line in String::from_utf8_lossy(&run("pactl", &["list", "short", "modules"])).lines() {
            if format!("{line} ").contains(&ours)
                && let Some(module) = line.split_whitespace().next()
            {
                run("pactl", &["unload-module", module]);
            }
        }
        let about = "sink_properties=device.description=Ween-Studio";
        let module = run("pactl", &["load-module", "module-null-sink", ours.trim(), about]);
        let module = String::from_utf8_lossy(&module).trim().to_string();
        if module.is_empty() {
            return Err("module-null-sink".into());
        }
        // it writes a line whenever something begins to play
        let watch = std::process::Command::new("pw-link").arg("-om").stdout(std::process::Stdio::piped()).spawn();
        let mut watch = match watch {
            Ok(watch) => watch,
            Err(err) => {
                run("pactl", &["unload-module", &module]);
                return Err(wrong(err));
            }
        };
        let lines = watch.stdout.take().ok_or("pw-link")?;
        std::thread::spawn(move || {
            let lines = std::io::BufRead::lines(std::io::BufReader::new(lines)).map_while(|line| line.ok());
            // left and right come together, one look is enough
            for _ in lines.filter(|line| line.starts_with('+') && !line.ends_with("FR")) {
                for playing in playing(&run("pw-dump", &[])).iter().filter(|playing| whose.is(playing)) {
                    run("pw-link", &[&playing.stream.to_string(), &name]);
                }
            }
        });
        Ok(Self { module, watch })
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.watch.kill();
        let _ = self.watch.wait();
        run("pactl", &["unload-module", &self.module]);
    }
}

/// Cameras and microphones that are plugged in: name for people, name for the computer.
pub fn devices(class: &str) -> Vec<(String, String)> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class), None);
    if monitor.start().is_err() {
        return vec![];
    }
    let mut found: Vec<(String, String)> = Vec::new();
    for device in monitor.devices() {
        let Some(about) = device.properties() else { continue };
        let keys = ["device.path", "api.v4l2.path", "node.name", "device.name"];
        let address = keys.iter().find_map(|key| about.get::<String>(*key).ok());
        if let Some(address) = address
            && !address.ends_with(".monitor")
            && !found.iter().any(|(_, known)| *known == address)
            && (class != "Video/Source" || address.starts_with("/dev/"))
        {
            found.push((device.display_name().to_string(), address));
        }
    }
    monitor.stop();
    found
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, process::Command};

    use cosmic::iced::futures::{StreamExt, executor::block_on};

    use super::super::{
        output::{Status, Target},
        project::{Item, Source},
    };
    use super::*;

    fn wait(seconds: f32) {
        std::thread::sleep(Duration::from_secs_f32(seconds));
    }

    fn probe(path: &PathBuf) -> String {
        let show = ["-v", "error", "-show_entries", "stream=codec_name,width,height,avg_frame_rate:format=duration"];
        let output = Command::new("ffprobe").args(show).args(["-of", "compact"]).arg(path).output().unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
    }

    #[test]
    fn windows_find_their_sound() {
        for (window, name) in [
            ("org.mozilla.firefox", "Firefox"),
            ("google-chrome", "chrome"),
            ("google-chrome", "Google Chrome"),
            ("brave-browser", "brave"),
            ("com.system76.CosmicPlayer", "cosmic-player"),
            ("com.spotify.Client", "spotify"),
            ("vesktop", "dev.vencord.Vesktop"),
            ("vesktop", "vesktop.bin"),
            ("fortniteclient-win64-shipping.exe", "FortniteClient-Win64-Shipping.exe"),
            ("mpv", "mpv"),
        ] {
            let found = name != "chrome";
            assert_eq!(same_program(window, name), found, "{window} {name}");
        }
        for (window, name) in [("org.mozilla.firefox", "Spotify"), ("mpv", "mpvpaper"), ("steam", ""), ("org.gnome.Totem", "org.gnome.Music")] {
            assert!(!same_program(window, name), "{window} {name}");
        }
        let dump = br#"[{"id": 5, "info": {"props": {"application.process.id": 77, "application.process.binary": "game",
            "pipewire.access.portal.app_id": "org.some.Game"}}},
            {"id": 9, "info": {"props": {"media.class": "Stream/Output/Audio", "node.name": "audio", "client.id": 5}}}]"#;
        let playing = playing(dump);
        assert_eq!((playing[0].names[0].as_str(), playing[0].process.as_str(), playing[0].stream), ("audio", "77", 9));
        assert!(Whose::Windows(vec!["org.some.Game".into()]).is(&playing[0]));
        assert!(!Whose::Windows(vec![]).is(&playing[0]));
    }

    /// Run by hand, in a session with a graphics card: `cargo test -- --ignored`
    #[test]
    #[ignore = "needs a graphics card"]
    fn everything_flows() {
        let folder = PathBuf::from(std::env::var_os("OUT").unwrap());
        let mut project = Project::default();
        project.settings.tracks = true;
        let color = |id, color| Source { id, kind: Kind::Color { color }, ..Default::default() };
        project.sources = vec![color(10, [20, 40, 120]), color(11, [255, 120, 40])];
        project.sources[1].effects = Effects { round: 1.0, border: 0.04, ..Default::default() };
        let small = Item { source: 11, x: 0.1, y: 0.1, w: 0.225, h: 0.4, ..Default::default() };
        project.scene_mut().items = vec![Item { source: 10, ..Default::default() }, small];
        project.scenes.push(Scene { name: "b".into(), items: vec![Item { x: 0.6, y: 0.5, ..small }] });

        let start = Instant::now();
        let (mut engine, mut events) = Engine::new(&project.settings).unwrap();
        std::thread::spawn(move || {
            while let Some(event) = block_on(events.next()) {
                match event {
                    Event::Picture | Event::Loud(..) => {}
                    other => println!("{other:?}"),
                }
            }
        });
        println!("troubles {:?}", engine.follow(&project));
        engine.place(project.scene());
        engine.paint(10, [20, 40, 120, 255].repeat(64), 8, 8);
        engine.paint(11, [255, 120, 40, 255].repeat(64), 8, 8);
        while engine.view.lock().unwrap().is_none() {
            wait(0.01);
            assert!(start.elapsed().as_secs() < 10, "no picture");
        }
        println!("first picture after {:?}", start.elapsed());
        let moving = |engine: &Engine, what: &str| {
            let mut pictures = 0;
            for _ in 0..50 {
                wait(0.01);
                pictures += engine.view.lock().unwrap().take().is_some() as u32;
            }
            println!("{pictures} pictures in half a second {what}");
        };
        moving(&engine, "at first");
        moving(&engine, "then");
        println!("encoders {:?} {:?} {:?}", encoder_for(Codec::H264), encoder_for(Codec::Hevc), encoder_for(Codec::Av1));

        let tracks = engine.tracks(Use::File);
        let file = Output::new(Target::File(folder.join("a.mkv")), tracks).unwrap();
        let memory = Output::new(Target::Memory(Duration::from_secs(3)), tracks).unwrap();
        let net = Output::new(Target::Net(1, "rtmp://127.0.0.1:1935/live/key".into()), engine.tracks(Use::Stream)).unwrap();
        engine.attach(Use::File, file.clone()).unwrap();
        engine.attach(Use::File, memory.clone()).unwrap();
        moving(&engine, "with a file");
        engine.attach(Use::Stream, net.clone()).unwrap();
        let tall = Output::new(Target::File(folder.join("tall.mkv")), engine.tracks(Use::Upright)).unwrap();
        engine.attach(Use::Upright, tall.clone()).unwrap();
        moving(&engine, "with a stream");
        wait(2.5);
        let (from, to) = (project.scenes[0].clone(), project.scenes[1].clone());
        engine.change(from, to, Change::Glide, Duration::from_millis(400));
        wait(0.15);
        let half = engine.view.lock().unwrap().clone().unwrap();
        std::fs::write(folder.join("half.rgba"), half).unwrap();
        file.rest(true);
        wait(2.0);
        file.rest(false);
        engine.key_picture(Use::File);
        wait(2.0);
        // a microphone that is pulled out and comes back, while everything runs
        engine.forget(1);
        wait(0.5);
        println!("again {:?}", engine.follow(&project));
        wait(1.0);
        println!("file {:?} {:?}, net {:?} {} bytes, lag {:?}", file.length(), file.status(), net.status(), net.bytes.load(Relaxed), net.lag());
        assert_eq!(net.status(), Status::Running);
        engine.detach(Use::File, &file);
        engine.detach(Use::Stream, &net);
        net.finish(false).unwrap();
        engine.detach(Use::Upright, &tall);
        let end = Instant::now();
        let film = file.finish(true).unwrap().unwrap();
        let tall = tall.finish(true).unwrap().unwrap();
        assert!(end.elapsed().as_secs() < 5, "{:?} to finish", end.elapsed());
        println!("{} {}", tall.display(), probe(&tall));
        assert!(probe(&tall).contains("width=608|height=1080"));
        println!("{} {}", film.display(), probe(&film));
        wait(1.0);
        let clip = memory.save(folder.join("clip.mkv"), false).unwrap().unwrap();
        println!("{} {}", clip.display(), probe(&clip));
        engine.detach(Use::File, &memory);
        assert!(engine.encoders.is_empty());
        // everything still moves after the encoders have gone
        engine.view.lock().unwrap().take();
        wait(0.3);
        assert!(engine.view.lock().unwrap().is_some());
        // the picture, the mix and every sound
        let sounds = |path: &PathBuf| probe(path).matches("aac").count();
        assert_eq!([sounds(&film), sounds(&clip)], [1 + engine.heard.len(); 2]);
        println!("stream: {}", probe(&folder.join("net.flv")));
        assert_eq!(sounds(&folder.join("net.flv")), 1);
    }
}
