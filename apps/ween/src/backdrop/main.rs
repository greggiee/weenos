//! `ween-wallpaper`: the moving wallpaper and the sound of the desktop.
//!
//! The graphics card unpacks the film and the compositor shows it from where it lies, nothing is
//! copied. Nothing at all happens while nobody can see it, in games and on battery.

mod play;
#[allow(dead_code)]
#[path = "../wallpaper.rs"]
mod wallpaper;

use std::{
    collections::HashMap,
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};

use cosmic::cctk::{
    cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State as Is,
    sctk::{
        self,
        compositor::{CompositorHandler, CompositorState, Region},
        dmabuf::{DmabufFeedback, DmabufHandler, DmabufState},
        output::{OutputHandler, OutputState},
        reexports::{
            calloop::{
                EventLoop, LoopHandle,
                channel::{self, Sender},
                timer::{TimeoutAction, Timer},
            },
            calloop_wayland_source::WaylandSource,
        },
        registry::{ProvidesRegistryState, RegistryState},
        shell::{
            WaylandSurface,
            wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        },
        shm::{Shm, ShmHandler, slot::SlotPool},
    },
    toplevel_info::{ToplevelInfoHandler, ToplevelInfoState},
    wayland_client::{
        Connection, QueueHandle, delegate_noop,
        globals::registry_queue_init,
        protocol::{wl_buffer::WlBuffer, wl_output, wl_shm, wl_surface::WlSurface},
    },
    wayland_protocols::{
        ext::{
            foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
            workspace::v1::client::ext_workspace_handle_v1,
        },
        wp::{
            linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1, zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1},
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
    },
    workspace::{WorkspaceHandler, WorkspaceState},
};
use gstreamer as gst;
use notify::Watcher;

use play::{Kept, Picture, Player};
use wallpaper::{Fit, Live, Rests};

pub enum Event {
    Preroll,
    Picture,
    /// The film (or else the song) is through and goes round
    Round(bool, u32),
    End(bool, u32),
    Failed(bool, u32, String),
    /// Settings, the still wallpaper or the mark of a game
    Changed,
    Others(bool),
}

/// The wallpaper on one monitor.
struct Wall {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    port: WpViewport,
    size: (i32, i32),
    /// When the compositor was asked to say that it has drawn
    asked: Option<Instant>,
    /// Nobody can see it
    hidden: bool,
    /// A window fills this monitor
    covered: bool,
    shown: bool,
}

/// One picture the compositor may still be reading.
struct Lent {
    buffer: WlBuffer,
    times: u32,
    kept: Option<Kept>,
}

struct Backdrop {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    pool: SlotPool,
    dmabuf: DmabufState,
    viewporter: WpViewporter,
    windows: Option<ToplevelInfoState>,
    spaces: WorkspaceState,
    queue: QueueHandle<Self>,
    timers: LoopHandle<'static, Self>,
    events: Sender<Event>,

    live: Live,
    shown: Option<PathBuf>,
    /// The decoder of the graphics card, and what the compositor can read of it
    card: Option<(String, Vec<String>)>,
    /// The compositor has said what it can read
    told: bool,
    walls: Vec<Wall>,
    film: Option<Player>,
    film_size: (i32, i32),
    lent: HashMap<u64, Lent>,
    /// Since when it stands still, and where
    rested: Option<Instant>,
    place: Option<gst::ClockTime>,

    songs: Vec<PathBuf>,
    song: Option<Player>,
    next: usize,
    loud: f64,
    fading: bool,

    quiet: bool,
    battery: bool,
    others: bool,
    used: bool,
    done: bool,
}

/// A compositor that draws again answers within one picture, a hidden surface waits a second.
const SEEN: Duration = Duration::from_millis(300);
/// After this long the film gives its memory back.
const LONG: Duration = Duration::from_secs(20);

impl Backdrop {
    fn read(&mut self) {
        let live = Live::load();
        self.quiet = wallpaper::quiet_mark().exists();
        let showing = live.showing().map(PathBuf::from);
        let songs = live.songs();
        let fit = live.fit != self.live.fit;
        self.live = live;
        if songs != self.songs {
            self.songs = songs;
            (self.song, self.next, self.loud) = (None, 0, 0.0);
        }
        if showing != self.shown || (fit && self.shown.is_some()) {
            self.shown = showing;
            (self.film, self.place) = (None, None);
            self.walls.clear();
            if self.shown.is_some() {
                for output in self.outputs.outputs().collect::<Vec<_>>() {
                    self.hang(output);
                }
            }
        }
        // the service starts again with the next setting
        self.done = self.shown.is_none() && self.songs.is_empty();
        self.settle();
    }

    fn hang(&mut self, output: wl_output::WlOutput) {
        if self.shown.is_none() || self.walls.iter().any(|wall| wall.output == output) {
            return;
        }
        let surface = self.compositor.create_surface(&self.queue);
        // the pointer belongs to the icons and the menu of the desktop
        if let Ok(nothing) = Region::new(&self.compositor) {
            surface.set_input_region(Some(nothing.wl_region()));
        }
        let port = self.viewporter.get_viewport(&surface, &self.queue, ());
        let layer = self.layers.create_layer_surface(&self.queue, surface, Layer::Background, Some("ween-wallpaper"), Some(&output));
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        let wall = Wall { output, layer, port, size: (0, 0), asked: None, hidden: false, covered: false, shown: false };
        self.walls.push(wall);
    }

    /// Whether the film moves and the song is heard, after anything has changed.
    fn settle(&mut self) {
        let active = |space: &ext_workspace_handle_v1::ExtWorkspaceHandleV1| {
            let info = self.spaces.workspace_info(space);
            info.is_none_or(|info| info.state.contains(ext_workspace_handle_v1::State::Active))
        };
        let windows: Vec<_> = self.windows.iter().flat_map(|windows| windows.toplevels()).collect();
        self.used = windows.iter().any(|window| window.state.contains(&Is::Activated));
        for wall in &mut self.walls {
            wall.covered = windows.iter().any(|window| {
                (window.state.contains(&Is::Maximized) || window.state.contains(&Is::Fullscreen))
                    && !window.state.contains(&Is::Minimized)
                    && window.output.contains(&wall.output)
                    && (window.workspace.is_empty() || window.workspace.iter().any(active))
            });
        }
        let seen = self.walls.iter().any(|wall| !wall.covered && !wall.hidden && wall.size.0 > 0);
        let calm = self.quiet || self.battery && !self.live.battery || self.live.rests == Rests::Window && self.used;
        if let Some(file) = self.shown.clone().filter(|_| self.told) {
            let play = seen && !calm;
            // the first picture is needed even where the film rests
            if self.film.is_none() && (play || self.walls.iter().any(|wall| !wall.shown && wall.size.0 > 0)) {
                self.start(&file);
            }
            if let Some(film) = &mut self.film {
                film.play(play);
            }
            if play {
                self.rested = None;
            } else if self.rested.is_none() && self.film.is_some() {
                let since = Instant::now();
                self.rested = Some(since);
                let _ = self.timers.insert_source(Timer::from_duration(LONG), move |_, _, state| {
                    if state.rested == Some(since) {
                        state.place = state.film.take().and_then(|film| film.position());
                    }
                    TimeoutAction::Drop
                });
            }
        }
        self.sound();
    }

    fn start(&mut self, file: &std::path::Path) {
        let mut film = Player::film(file, self.card.as_ref().map(|(name, formats)| (&name[..], &formats[..])), &self.events);
        if let (Err(err), Some(_)) = (&film, &self.card) {
            eprintln!("the graphics card does not unpack it ({err}), the processor does");
            self.card = None;
            film = Player::film(file, None, &self.events);
        }
        match film {
            Ok(film) => {
                if let Some(place) = self.place.take() {
                    film.go_to(place);
                }
                self.film = Some(film);
            }
            Err(err) => {
                eprintln!("{}: {err}", file.display());
                self.shown = None;
                self.walls.clear();
            }
        }
    }

    fn show(&mut self, preroll: bool) {
        let Some(sample) = self.film.as_ref().and_then(|film| film.sample(preroll)) else { return };
        let now = Instant::now();
        // the compositor has not drawn the last one for long: nobody sees this monitor
        let mut changed = false;
        for wall in &mut self.walls {
            let late = wall.asked.is_some_and(|asked| now - asked > SEEN);
            changed |= late && !wall.hidden;
            wall.hidden |= late;
        }
        let ready = |wall: &Wall| wall.size.0 > 0 && (!wall.shown || wall.asked.is_none() && !wall.covered);
        if self.walls.iter().any(ready)
            && let Some(picture) = play::picture(&sample)
        {
            self.draw(sample, picture, ready);
        }
        if changed {
            self.settle();
        }
    }

    fn draw(&mut self, sample: gst::Sample, picture: Picture, ready: impl Fn(&Wall) -> bool) {
        let own;
        let (buffer, id, size) = match &picture {
            Picture::Card { id, planes, fourcc, modifier, size } => {
                if !self.lent.contains_key(id) {
                    let Ok(params) = self.dmabuf.create_params(&self.queue) else { return };
                    for (index, plane) in planes.iter().enumerate() {
                        params.add(play::handle(plane), index as u32, plane.offset, plane.stride, *modifier);
                    }
                    let none = zwp_linux_buffer_params_v1::Flags::empty();
                    let (buffer, _) = params.create_immed(size.0, size.1, *fourcc, none, &self.queue);
                    self.lent.insert(*id, Lent { buffer, times: 0, kept: None });
                }
                let lent = self.lent.get_mut(id).unwrap();
                lent.kept = Some(Kept::new(sample));
                (lent.buffer.clone(), Some(*id), *size)
            }
            Picture::Memory { stride, size } => {
                let Ok((buffer, canvas)) = self.pool.create_buffer(size.0, size.1, size.0 * 4, wl_shm::Format::Xrgb8888) else { return };
                let Some(data) = sample.buffer().and_then(|buffer| buffer.map_readable().ok()) else { return };
                let line = size.0 as usize * 4;
                for (to, from) in canvas.chunks_exact_mut(line).zip(data.chunks(*stride)) {
                    to.copy_from_slice(&from[..line]);
                }
                own = buffer;
                (own.wl_buffer().clone(), None, *size)
            }
        };
        self.film_size = size;
        for wall in self.walls.iter_mut().filter(|wall| ready(wall)) {
            let surface = wall.layer.wl_surface();
            let (part, whole) = place(self.live.fit, size, wall.size);
            wall.port.set_source(part.0, part.1, part.2, part.3);
            wall.port.set_destination(whole.0, whole.1);
            surface.attach(Some(&buffer), 0, 0);
            surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
            surface.frame(&self.queue, surface.clone());
            surface.commit();
            (wall.asked, wall.shown) = (Some(Instant::now()), true);
            if let Some(lent) = id.and_then(|id| self.lent.get_mut(&id)) {
                lent.times += 1;
            }
        }
    }

    // ------------------------------------------------------------ sound

    fn sound(&mut self) {
        let play = !self.songs.is_empty()
            && !self.quiet
            && !(self.live.desktop_only && self.used)
            && !(self.live.polite && self.others);
        if play && self.song.is_none() {
            self.next %= self.songs.len();
            match Player::song(&self.songs[self.next], self.songs.len() == 1, &self.events) {
                Ok(song) => self.song = Some(song),
                Err(err) => {
                    eprintln!("{}: {err}", self.songs[self.next].display());
                    self.songs.remove(self.next);
                    return self.sound();
                }
            }
        }
        let wanted = if play { f64::from(self.live.volume.clamp(0.0, 1.0)) } else { 0.0 };
        if self.song.is_none() || self.fading || (self.loud == wanted && play) {
            return;
        }
        self.fading = true;
        let _ = self.timers.insert_source(Timer::immediate(), move |_, _, state| state.fade());
    }

    /// Comes and goes softly, over half a second.
    fn fade(&mut self) -> TimeoutAction {
        let play = !self.quiet
            && !(self.live.desktop_only && self.used)
            && !(self.live.polite && self.others);
        let wanted = if play { f64::from(self.live.volume.clamp(0.0, 1.0)) } else { 0.0 };
        self.loud += (wanted - self.loud).clamp(-0.06, 0.06);
        let there = (self.loud - wanted).abs() < 0.001;
        if there {
            self.loud = wanted;
        }
        if let Some(song) = &mut self.song {
            song.volume(self.loud);
            song.play(play || !there);
        }
        if there || self.song.is_none() {
            self.fading = false;
            return TimeoutAction::Drop;
        }
        TimeoutAction::ToDuration(Duration::from_millis(30))
    }

    fn happened(&mut self, event: Event) {
        if let Event::Round(film, number) | Event::End(film, number) | Event::Failed(film, number, _) = &event {
            let now = if *film { &self.film } else { &self.song };
            if now.as_ref().is_none_or(|player| player.number != *number) {
                return;
            }
        }
        match event {
            Event::Preroll => self.show(true),
            Event::Picture => self.show(false),
            Event::Round(true, _) => self.film.iter().for_each(Player::again),
            Event::Round(false, _) => self.song.iter().for_each(Player::again),
            Event::End(true, _) => self.film.iter().for_each(|film| film.go_to(gst::ClockTime::ZERO)),
            Event::End(false, _) => {
                self.next += 1;
                self.song = None;
                self.loud = 0.0;
                self.sound();
            }
            Event::Failed(true, _, err) => {
                eprintln!("film: {err}");
                self.film = None;
                // once more by the processor, then the still picture has to do
                if self.card.take().is_none() {
                    self.shown = None;
                    self.walls.clear();
                }
                self.settle();
            }
            Event::Failed(false, _, err) => {
                eprintln!("sound: {err}");
                self.song = None;
                if self.next < self.songs.len() {
                    self.songs.remove(self.next);
                }
                self.sound();
            }
            Event::Changed => self.read(),
            Event::Others(playing) => {
                self.others = playing;
                self.sound();
            }
        }
    }
}

/// Which part of the film is seen (x, y, w, h), and how large.
fn place(fit: Fit, film: (i32, i32), wall: (i32, i32)) -> ((f64, f64, f64, f64), (i32, i32)) {
    let (fw, fh, w, h) = (f64::from(film.0), f64::from(film.1), f64::from(wall.0), f64::from(wall.1));
    let all = (0.0, 0.0, fw, fh);
    match fit {
        Fit::Stretch => (all, wall),
        Fit::Zoom => {
            let scale = (w / fw).max(h / fh);
            let (pw, ph) = ((w / scale).min(fw), (h / scale).min(fh));
            (((fw - pw) / 2.0, (fh - ph) / 2.0, pw, ph), wall)
        }
        Fit::Fit => {
            let scale = (w / fw).min(h / fh);
            (all, (((fw * scale).round() as i32).max(1), ((fh * scale).round() as i32).max(1)))
        }
    }
}

fn on_battery() -> bool {
    let read = |entry: &std::fs::DirEntry, name: &str| std::fs::read_to_string(entry.path().join(name)).unwrap_or_default();
    let supplies = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten();
    // batteries of mice and gamepads say that they belong to a device
    let mut own = supplies.filter(|entry| read(entry, "type").trim() == "Battery" && read(entry, "scope").trim() != "Device");
    own.any(|entry| read(&entry, "status").trim() == "Discharging")
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    if let [_, bring, file] = &std::env::args().collect::<Vec<_>>()[..]
        && bring == "bring-in"
    {
        println!("{}", wallpaper::bring_in(file.as_ref(), Live::load().rate)?.folder.display());
        return Ok(());
    }
    gst::init()?;
    let connection = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<Backdrop>(&connection)?;
    let handle = queue.handle();
    let mut events = EventLoop::<Backdrop>::try_new()?;
    WaylandSource::new(connection, queue).insert(events.handle())?;
    let (sender, receiver) = channel::channel();
    events.handle().insert_source(receiver, |event, _, state| {
        if let channel::Event::Msg(event) = event {
            state.happened(event);
        }
    })?;

    let tell = sender.clone();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|event| !event.kind.is_access()) {
            let _ = tell.send(Event::Changed);
        }
    })?;
    let mark = wallpaper::quiet_mark();
    for folder in wallpaper::folders().iter().map(PathBuf::as_path).chain(mark.parent()) {
        std::fs::create_dir_all(folder)?;
        watcher.watch(folder, notify::RecursiveMode::NonRecursive)?;
    }
    play::listen(sender.clone());

    let registry = RegistryState::new(&globals);
    let shm = Shm::bind(&globals, &handle)?;
    let dmabuf = DmabufState::new(&globals, &handle);
    // without an answer to wait for, the processor unpacks
    let told = dmabuf.get_default_feedback(&handle).is_err();
    let mut state = Backdrop {
        outputs: OutputState::new(&globals, &handle),
        compositor: CompositorState::bind(&globals, &handle)?,
        layers: LayerShell::bind(&globals, &handle)?,
        pool: SlotPool::new(4096, &shm)?,
        shm,
        dmabuf,
        viewporter: globals.bind(&handle, 1..=1, ())?,
        windows: ToplevelInfoState::try_new(&registry, &handle),
        spaces: WorkspaceState::new(&registry, &handle),
        registry,
        queue: handle,
        timers: events.handle(),
        events: sender,
        live: Live::default(),
        shown: None,
        card: None,
        told,
        walls: Vec::new(),
        film: None,
        film_size: (0, 0),
        lent: HashMap::new(),
        rested: None,
        place: None,
        songs: Vec::new(),
        song: None,
        next: 0,
        loud: 0.0,
        fading: false,
        quiet: false,
        battery: on_battery(),
        others: false,
        used: false,
        done: false,
    };
    if std::fs::read_dir("/sys/class/power_supply").is_ok_and(|mut all| all.next().is_some()) {
        events.handle().insert_source(Timer::from_duration(Duration::from_secs(20)), |_, _, state| {
            let battery = on_battery();
            if battery != state.battery {
                state.battery = battery;
                state.settle();
            }
            TimeoutAction::ToDuration(Duration::from_secs(20))
        })?;
    }
    state.read();
    while !state.done {
        events.dispatch(None, &mut state)?;
    }
    Ok(())
}

impl CompositorHandler for Backdrop {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wl_output::Transform) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}

    fn frame(&mut self, _: &Connection, queue: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        let Some(wall) = self.walls.iter_mut().find(|wall| wall.layer.wl_surface() == surface) else { return };
        let quick = wall.asked.take().is_some_and(|asked| asked.elapsed() < SEEN);
        if !wall.hidden {
            return;
        }
        if quick {
            wall.hidden = false;
            self.settle();
        } else {
            // ask again, a visible one is answered at once
            wall.asked = Some(Instant::now());
            surface.frame(queue, surface.clone());
            surface.commit();
        }
    }
}

impl LayerShellHandler for Backdrop {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.walls.retain(|wall| wall.layer != *layer);
        self.settle();
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        let size = (configure.new_size.0 as i32, configure.new_size.1 as i32);
        let Some(wall) = self.walls.iter_mut().find(|wall| wall.layer == *layer) else { return };
        if wall.size != size {
            wall.size = size;
            wall.shown = false;
            // a film that rests has no picture at hand for the new size
            if self.film.is_some() && self.rested.is_some() {
                self.place = self.film.take().and_then(|film| film.position());
            }
        }
        self.settle();
    }
}

impl OutputHandler for Backdrop {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.hang(output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.walls.retain(|wall| wall.output != output);
        self.settle();
    }
}

impl DmabufHandler for Backdrop {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_feedback(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ZwpLinuxDmabufFeedbackV1, feedback: DmabufFeedback) {
        if self.told {
            return;
        }
        self.told = true;
        const NV12: u32 = u32::from_le_bytes(*b"NV12");
        let table = feedback.format_table();
        let numbers = feedback.tranches().iter().flat_map(|tranche| &tranche.formats);
        let formats = numbers.filter_map(|number| table.get(*number as usize)).filter(|format| format.format == NV12);
        let mut names: Vec<String> = formats
            .map(|format| if format.modifier == 0 { "NV12".into() } else { format!("NV12:0x{:016x}", format.modifier) })
            .collect();
        names.sort();
        names.dedup();
        self.card = play::decoder(feedback.main_device() as u64).filter(|_| !names.is_empty()).map(|name| (name, names));
        eprintln!("unpacked by {}", self.card.as_ref().map_or("the processor", |(name, _)| name));
        self.settle();
    }

    fn created(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, _: WlBuffer) {}
    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1) {
        if let Some(number) = self.film.as_ref().map(|film| film.number) {
            self.happened(Event::Failed(true, number, "the compositor cannot read the picture".into()));
        }
    }

    fn released(&mut self, _: &Connection, _: &QueueHandle<Self>, buffer: &WlBuffer) {
        if let Some(lent) = self.lent.values_mut().find(|lent| lent.buffer == *buffer) {
            lent.times = lent.times.saturating_sub(1);
            if lent.times == 0 {
                lent.kept = None;
            }
        }
        // those of a film that is over
        if self.lent.len() > 40 {
            self.lent.retain(|_, lent| {
                if lent.times == 0 {
                    lent.buffer.destroy();
                }
                lent.times > 0
            });
        }
    }
}

impl ToplevelInfoHandler for Backdrop {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        self.windows.as_mut().unwrap()
    }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ExtForeignToplevelHandleV1) {}
    fn info_done(&mut self, _: &Connection, _: &QueueHandle<Self>) {
        self.settle();
    }
}

impl WorkspaceHandler for Backdrop {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.spaces
    }
    fn done(&mut self) {
        self.settle();
    }
}

impl ShmHandler for Backdrop {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Backdrop {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers![OutputState];
}

sctk::delegate_compositor!(Backdrop);
sctk::delegate_output!(Backdrop);
sctk::delegate_layer!(Backdrop);
sctk::delegate_shm!(Backdrop);
sctk::delegate_dmabuf!(Backdrop);
sctk::delegate_registry!(Backdrop);
cosmic::cctk::delegate_toplevel_info!(Backdrop);
cosmic::cctk::delegate_workspace!(Backdrop);
delegate_noop!(Backdrop: ignore WpViewporter);
delegate_noop!(Backdrop: ignore WpViewport);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_fills_the_wall_without_being_bent() {
        let wide = place(Fit::Zoom, (2560, 1080), (1920, 1080));
        assert_eq!(wide, ((320.0, 0.0, 1920.0, 1080.0), (1920, 1080)));
        assert_eq!(place(Fit::Zoom, (640, 360), (1920, 1080)).0, (0.0, 0.0, 640.0, 360.0));
        assert_eq!(place(Fit::Fit, (1000, 1000), (1920, 1080)).1, (1080, 1080));
        assert_eq!(place(Fit::Stretch, (10, 10), (1920, 1080)).1, (1920, 1080));
    }
}
