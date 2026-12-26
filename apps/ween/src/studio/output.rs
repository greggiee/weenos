//! Where encoded pictures and sounds go: into a file, to a streaming service, or into memory for the
//! moment that somebody wants to keep. Every output counts its own time from its first picture.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread::JoinHandle,
    time::Duration,
};

use gst::{ClockTime, prelude::*};
use gstreamer as gst;
use gstreamer_app as gst_app;

use super::engine::Result;

/// One encoded picture or bit of sound. Track 0 is the picture, 1 is the mix, then single sounds.
#[derive(Clone)]
pub struct Piece {
    track: usize,
    key: bool,
    time: ClockTime,
    buffer: gst::Buffer,
    caps: gst::Caps,
}

impl Piece {
    pub fn new(track: usize, sample: &gst::Sample) -> Option<Self> {
        let segment = sample.segment()?.downcast_ref::<ClockTime>()?;
        let buffer = sample.buffer_owned()?;
        Some(Self {
            track,
            key: !buffer.flags().contains(gst::BufferFlags::DELTA_UNIT),
            time: segment.to_running_time(buffer.pts()?)?,
            caps: sample.caps_owned()?,
            buffer,
        })
    }
}

/// Turns the time of the mixer into the time of one output, leaving out the breaks.
#[derive(Debug)]
struct Clock {
    /// Nothing may go through before the next whole picture.
    waiting: bool,
    resting: bool,
    /// What the mixer's time was when this output's time was 0, breaks included
    zero: ClockTime,
    end: ClockTime,
    last: Vec<ClockTime>,
}

impl Clock {
    fn new(tracks: usize) -> Self {
        let zero = ClockTime::ZERO;
        Self { waiting: true, resting: false, zero, end: zero, last: vec![zero; tracks] }
    }

    fn map(&mut self, track: usize, key: bool, time: ClockTime, length: ClockTime) -> Option<ClockTime> {
        if self.resting {
            return None;
        }
        if self.waiting {
            if track != 0 || !key {
                return None;
            }
            self.zero = time.saturating_sub(self.end);
            self.waiting = false;
        }
        let time = time.checked_sub(self.zero)?;
        if time < *self.last.get(track)? {
            return None;
        }
        self.last[track] = time;
        self.end = self.end.max(time + length);
        Some(time)
    }

    fn rest(&mut self, resting: bool) {
        self.resting = resting;
        // go on with a whole picture
        self.waiting = true;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    Running,
    /// The connection was lost, this is the number of the attempt.
    Again(u32),
    Failed(String),
}

struct Pipe {
    pipeline: gst::Pipeline,
    tracks: Vec<gst_app::AppSrc>,
}

pub struct Output {
    /// The file, or the name of the service
    pub to: Target,
    tracks: usize,
    pipe: Mutex<Option<Pipe>>,
    clock: Mutex<Clock>,
    kept: Mutex<VecDeque<Piece>>,
    status: Mutex<Status>,
    stopped: AtomicBool,
    /// Looks out for trouble with a file
    watcher: Mutex<Option<JoinHandle<()>>>,
    /// Too far behind: leave out pictures until the next whole one
    skipping: AtomicBool,
    pub bytes: AtomicU64,
    pub skipped: AtomicU64,
}

#[derive(Clone)]
pub enum Target {
    File(PathBuf),
    /// Number in the project, address with the key
    Net(u32, String),
    Memory(Duration),
}

const FAR_BEHIND: ClockTime = ClockTime::from_seconds(4);

impl Output {
    /// `tracks` is how many sounds come after the picture.
    pub fn new(to: Target, tracks: usize) -> Result<Arc<Self>> {
        let output = Arc::new(Self {
            to,
            tracks: tracks + 1,
            pipe: Mutex::default(),
            clock: Mutex::new(Clock::new(tracks + 1)),
            kept: Mutex::default(),
            status: Mutex::default(),
            stopped: AtomicBool::new(false),
            watcher: Mutex::default(),
            skipping: AtomicBool::new(false),
            bytes: AtomicU64::new(0),
            skipped: AtomicU64::new(0),
        });
        match &output.to {
            Target::Memory(_) => output.set(Status::Running),
            Target::File(path) => {
                if let Some(folder) = path.parent() {
                    fs::create_dir_all(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
                }
                output.open()?;
                let watched = output.clone();
                *output.watcher.lock().unwrap() = Some(std::thread::spawn(move || watched.watch_file()));
            }
            Target::Net(..) => {
                let watched = output.clone();
                std::thread::spawn(move || watched.stay_connected());
            }
        }
        Ok(output)
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    fn set(&self, status: Status) {
        *self.status.lock().unwrap() = status;
    }

    fn open(&self) -> Result<()> {
        let mut text = match &self.to {
            Target::File(_) => "matroskamux name=mux writing-app=\"Ween Studio\" ! filesink name=end".to_string(),
            _ => "flvmux name=mux streamable=true ! rtmp2sink name=end sync=false async-connect=true".to_string(),
        };
        for track in 0..self.tracks {
            let entry = match (&self.to, track) {
                (Target::File(_), 0) => "video_0".to_string(),
                (Target::File(_), _) => format!("audio_{}", track - 1),
                (_, 0) => "video".into(),
                _ => "audio".into(),
            };
            text += &format!(
                " appsrc name=track-{track} format=time max-bytes=0 \
                 ! queue max-size-time=0 max-size-buffers=0 max-size-bytes=4000000 ! mux.{entry}"
            );
        }
        let pipeline = gst::parse::launch(&text)
            .map_err(|err| err.to_string())?
            .downcast::<gst::Pipeline>()
            .map_err(|_| "pipeline")?;
        let end = pipeline.by_name("end").ok_or("end")?;
        match &self.to {
            Target::File(path) => end.set_property("location", path.to_string_lossy().as_ref()),
            Target::Net(_, address) => end.set_property("location", address),
            Target::Memory(_) => {}
        }
        let track = |track: usize| pipeline.by_name(&format!("track-{track}")).and_downcast::<gst_app::AppSrc>();
        let tracks = (0..self.tracks).filter_map(track).collect();
        pipeline.set_state(gst::State::Playing).map_err(|_| match &self.to {
            Target::File(path) => path.display().to_string(),
            _ => "rtmp".into(),
        })?;
        *self.pipe.lock().unwrap() = Some(Pipe { pipeline, tracks });
        Ok(())
    }

    fn bus(&self) -> Option<gst::Bus> {
        self.pipe.lock().unwrap().as_ref()?.pipeline.bus()
    }

    fn close(&self) {
        let pipe = self.pipe.lock().unwrap().take();
        if let Some(pipe) = pipe {
            let _ = pipe.pipeline.set_state(gst::State::Null);
        }
    }

    fn watch_file(&self) {
        let Some(bus) = self.bus() else { return };
        self.set(Status::Running);
        while !self.stopped.load(Relaxed) {
            if let Some(message) = bus.timed_pop_filtered(ClockTime::from_mseconds(100), &[gst::MessageType::Error])
                && let gst::MessageView::Error(error) = message.view()
            {
                self.set(Status::Failed(error.error().message().into()));
                self.close();
                return;
            }
        }
    }

    /// Connects, and connects again for as long as nobody stops it.
    fn stay_connected(&self) {
        let mut attempt = 0;
        while !self.stopped.load(Relaxed) {
            *self.clock.lock().unwrap() = Clock::new(self.tracks);
            self.skipping.store(false, Relaxed);
            let trouble = match self.open() {
                Ok(()) => self.talk(&mut attempt),
                Err(err) => err,
            };
            self.close();
            if self.stopped.load(Relaxed) {
                return;
            }
            attempt += 1;
            // a service that says no at once will not change its mind
            if attempt > 8 {
                self.set(Status::Failed(trouble));
                return;
            }
            self.set(Status::Again(attempt));
            for _ in 0..(5 << attempt.min(4)) {
                std::thread::sleep(Duration::from_millis(100));
                if self.stopped.load(Relaxed) {
                    return;
                }
            }
        }
    }

    /// Until the connection breaks; gives the reason.
    fn talk(&self, attempt: &mut u32) -> String {
        let Some(bus) = self.bus() else { return "bus".into() };
        let sent = || -> Option<u64> {
            let pipe = self.pipe.lock().unwrap();
            let stats = pipe.as_ref()?.pipeline.by_name("end")?.property::<gst::Structure>("stats");
            stats.get("out-bytes-total").ok()
        };
        let mut quiet = 0;
        let mut before = 0;
        while !self.stopped.load(Relaxed) {
            if let Some(message) =
                bus.timed_pop_filtered(ClockTime::from_mseconds(500), &[gst::MessageType::Error, gst::MessageType::Eos])
            {
                return match message.view() {
                    gst::MessageView::Error(error) => error.error().message().into(),
                    _ => "The other side has closed the connection".into(),
                };
            }
            let now = sent().unwrap_or(0);
            quiet = if now == before { quiet + 1 } else { 0 };
            before = now;
            self.bytes.store(now, Relaxed);
            // the handshake is some kilobytes, more is the stream itself
            if now > 20_000 {
                self.set(Status::Running);
                *attempt = 0;
            }
            if quiet > 40 {
                return "The other side does not answer".into();
            }
        }
        String::new()
    }

    /// How much waits to be sent.
    pub fn lag(&self) -> Duration {
        let pipe = self.pipe.lock().unwrap();
        let track = pipe.as_ref().and_then(|pipe| pipe.tracks.first());
        track.map_or(Duration::ZERO, |track| track.current_level_time().into())
    }

    pub fn length(&self) -> Duration {
        self.clock.lock().unwrap().end.into()
    }

    pub fn rest(&self, resting: bool) {
        self.clock.lock().unwrap().rest(resting);
    }

    pub fn resting(&self) -> bool {
        self.clock.lock().unwrap().resting
    }

    pub fn take(&self, piece: &Piece) {
        if piece.track >= self.tracks {
            return;
        }
        if let Target::Memory(length) = self.to {
            let mut kept = self.kept.lock().unwrap();
            kept.push_back(piece.clone());
            // two more seconds, because a clip has to begin with a whole picture
            let oldest = piece.time.saturating_sub(ClockTime::try_from(length).unwrap_or_default() + ClockTime::from_seconds(2));
            while kept.front().is_some_and(|front| front.time < oldest) {
                kept.pop_front();
            }
            return;
        }
        let pipe = self.pipe.lock().unwrap();
        let Some(pipe) = pipe.as_ref() else { return };
        let track = &pipe.tracks[piece.track];
        if matches!(self.to, Target::Net(..)) && piece.track == 0 {
            let lag = track.current_level_time();
            if lag > FAR_BEHIND || self.skipping.load(Relaxed) && !(piece.key && lag < FAR_BEHIND / 2) {
                self.skipping.store(true, Relaxed);
                self.skipped.fetch_add(1, Relaxed);
                return;
            }
            self.skipping.store(false, Relaxed);
        }
        let length = piece.buffer.duration().unwrap_or(ClockTime::from_mseconds(16));
        let Some(time) = self.clock.lock().unwrap().map(piece.track, piece.key, piece.time, length) else { return };
        // the data stays where it is, only the times are this output's own
        let mut buffer = piece.buffer.copy();
        let own = buffer.make_mut();
        own.set_pts(time);
        own.set_dts(time);
        if !matches!(self.to, Target::Net(..)) {
            self.bytes.fetch_add(own.size() as u64, Relaxed);
        }
        let sample = gst::Sample::builder().buffer(&buffer).caps(&piece.caps).build();
        let _ = track.push_sample(&sample);
    }

    /// Ends a stream at once, or a file properly. Gives the finished file.
    pub fn finish(&self, mp4: bool) -> Result<Option<PathBuf>> {
        self.stopped.store(true, Relaxed);
        let Target::File(path) = &self.to else {
            self.close();
            return Ok(None);
        };
        // two may not listen to one bus: the other would take the message about the end
        let watcher = self.watcher.lock().unwrap().take();
        let _ = watcher.map(JoinHandle::join);
        let bus = self.bus();
        if let Some(pipe) = self.pipe.lock().unwrap().as_ref() {
            for track in &pipe.tracks {
                let _ = track.end_of_stream();
            }
        }
        if let Some(bus) = bus {
            let ends = [gst::MessageType::Eos, gst::MessageType::Error];
            let end = bus.timed_pop_filtered(ClockTime::from_seconds(60), &ends);
            if let Some(message) = end
                && let gst::MessageView::Error(error) = message.view()
            {
                self.set(Status::Failed(error.error().message().into()));
            }
        }
        self.close();
        if self.length().is_zero() {
            let _ = fs::remove_file(path);
            return Err("Nothing was recorded".into());
        }
        if let Status::Failed(err) = self.status() {
            return Err(err);
        }
        Ok(Some(if mp4 { to_mp4(path) } else { path.clone() }))
    }

    /// Writes what is in memory into a file.
    pub fn save(&self, path: PathBuf, mp4: bool) -> Result<Option<PathBuf>> {
        let Target::Memory(length) = self.to else { return Err("memory".into()) };
        let pieces: Vec<Piece> = self.kept.lock().unwrap().iter().cloned().collect();
        let newest = pieces.last().ok_or("Nothing was recorded")?.time;
        let from = newest.saturating_sub(ClockTime::try_from(length).unwrap_or_default());
        // the last whole picture before the wanted moment, or the first there is
        let keys = || pieces.iter().enumerate().filter(|(_, piece)| piece.track == 0 && piece.key);
        let first = keys().take_while(|(_, piece)| piece.time <= from).last().or_else(|| keys().next());
        let (first, _) = first.ok_or("Nothing was recorded")?;
        let file = Output::new(Target::File(path), self.tracks - 1)?;
        for piece in &pieces[first..] {
            file.take(piece);
        }
        file.finish(mp4)
    }
}

/// Recordings are made as mkv, which survives a power cut, and get the form that opens everywhere
/// when they are complete. Nothing is encoded again, so this takes seconds.
fn to_mp4(path: &Path) -> PathBuf {
    let new = path.with_extension("mp4");
    let done = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(path)
        .args(["-map", "0", "-c", "copy", "-movflags", "+faststart", "-strict", "unofficial"])
        .arg(&new)
        .stdin(Stdio::null())
        .status();
    if done.is_ok_and(|status| status.success()) && fs::metadata(&new).is_ok_and(|file| file.len() > 0) {
        let _ = fs::remove_file(path);
        return new;
    }
    let _ = fs::remove_file(&new);
    path.into()
}

/// What the stream should use now, if so much waits to be sent.
pub fn next_kbps(now: u32, wanted: u32, lag: Duration) -> u32 {
    if lag > Duration::from_millis(1500) {
        (now * 7 / 10).max(wanted.min(500))
    } else if lag < Duration::from_millis(250) {
        (now + wanted / 25).min(wanted)
    } else {
        now
    }
}

/// A new name in the folder, from the time.
pub fn new_file(folder: &Path, what: &str) -> PathBuf {
    let now = jiff::Zoned::now().strftime("%Y-%m-%d %H-%M-%S").to_string();
    let name = |more: String| folder.join(format!("{what} {now}{more}.mkv"));
    let free = |path: &PathBuf| !path.exists() && !path.with_extension("mp4").exists();
    (1..).map(|n| name(if n == 1 { String::new() } else { format!(" ({n})") })).find(free).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_leave_no_hole() {
        let ms = ClockTime::from_mseconds;
        let mut clock = Clock::new(2);
        assert_eq!(clock.map(1, true, ms(1000), ms(20)), None);
        assert_eq!(clock.map(0, false, ms(1010), ms(10)), None);
        assert_eq!(clock.map(0, true, ms(1020), ms(10)), Some(ms(0)));
        // sound from before the first picture
        assert_eq!(clock.map(1, true, ms(1015), ms(20)), None);
        assert_eq!(clock.map(1, true, ms(1035), ms(20)), Some(ms(15)));
        assert_eq!(clock.map(0, false, ms(1030), ms(10)), Some(ms(10)));
        clock.rest(true);
        assert_eq!(clock.map(0, true, ms(1040), ms(10)), None);
        clock.rest(false);
        assert_eq!(clock.map(0, false, ms(9000), ms(10)), None);
        assert_eq!(clock.map(0, true, ms(9010), ms(10)), Some(ms(35)));
        assert_eq!(clock.map(1, true, ms(9020), ms(20)), Some(ms(45)));
    }

    #[test]
    fn a_slow_network_gets_less_and_later_more() {
        let slow = Duration::from_secs(3);
        assert_eq!(next_kbps(6000, 6000, slow), 4200);
        assert_eq!(next_kbps(600, 6000, slow), 500);
        assert_eq!(next_kbps(4200, 6000, Duration::ZERO), 4440);
        assert_eq!(next_kbps(5900, 6000, Duration::ZERO), 6000);
        assert_eq!(next_kbps(5000, 6000, Duration::from_millis(700)), 5000);
    }
}
