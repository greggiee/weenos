//! The film and the songs, played by GStreamer.

use std::{os::fd::AsRawFd, os::unix::fs::MetadataExt, path::Path, sync::Arc, time::Duration};

use cosmic::cctk::sctk::reexports::calloop::channel::Sender;
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_allocators as gst_allocators;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;

use crate::Event;

static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// One pipeline that begins anew at its end without a gap.
pub struct Player {
    /// Late news of one that is gone must not reach the next
    pub number: u32,
    pipe: gst::Pipeline,
    sink: Option<gst_app::AppSink>,
    /// Whether to go round, or to tell about the end
    round: bool,
    playing: bool,
}

/// A picture of the film where the graphics card has put it.
pub struct Plane {
    pub fd: std::os::fd::RawFd,
    pub offset: u32,
    pub stride: u32,
}

pub enum Picture {
    /// Never leaves the graphics card
    Card { id: u64, planes: Vec<Plane>, fourcc: u32, modifier: u64, size: (i32, i32) },
    /// Unpacked by the processor, as BGRx
    Memory { stride: usize, size: (i32, i32) },
}

fn element<T>(result: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    result.map_err(|err| err.to_string())
}

impl Player {
    fn new(line: &str, file: &Path, round: bool, film: bool, events: &Sender<Event>) -> Result<Self, String> {
        let pipe = element(gst::parse::launch(line))?.downcast::<gst::Pipeline>().map_err(|_| "no pipeline")?;
        pipe.by_name("file").ok_or("no source")?.set_property("location", file);
        let bus = pipe.bus().ok_or("no bus")?;
        let to = events.clone();
        let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        bus.set_sync_handler(move |_, message| {
            let event = match message.view() {
                gst::MessageView::SegmentDone(_) => Some(Event::Round(film, number)),
                gst::MessageView::Eos(_) => Some(Event::End(film, number)),
                gst::MessageView::Error(err) => Some(Event::Failed(film, number, err.error().to_string())),
                _ => None,
            };
            if let Some(event) = event {
                let _ = to.send(event);
            }
            gst::BusSyncReply::Drop
        });
        Ok(Self { number, pipe, sink: None, round, playing: false })
    }

    /// `decoder`: the one of the graphics card and what the compositor takes from it; none: the processor.
    pub fn film(file: &Path, decoder: Option<(&str, &[String])>, events: &Sender<Event>) -> Result<Self, String> {
        let unpack = match decoder {
            Some((name, formats)) => format!(
                "{name} ! appsink name=out caps=video/x-raw(memory:DMABuf),format=DMA_DRM,drm-format={{{}}}",
                formats.join(",")
            ),
            None => "avdec_h264 max-threads=2 ! videoconvert ! appsink name=out caps=video/x-raw,format=BGRx".into(),
        };
        let line = format!("filesrc name=file ! qtdemux ! h264parse ! {unpack} max-buffers=2 drop=true enable-last-sample=false");
        let mut player = Self::new(&line, file, true, true, events)?;
        let sink = player.pipe.by_name("out").and_then(|sink| sink.downcast::<gst_app::AppSink>().ok()).ok_or("no sink")?;
        let (first, later) = (events.clone(), events.clone());
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .propose_allocation(|_, query| {
                    // without this the card does not hand out its tiled pictures
                    query.add_allocation_meta::<gst_video::VideoMeta>(None);
                    true
                })
                .new_preroll(move |_| {
                    let _ = first.send(Event::Preroll);
                    Ok(gst::FlowSuccess::Ok)
                })
                .new_sample(move |_| {
                    let _ = later.send(Event::Picture);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        player.sink = Some(sink);
        player.ready()?;
        Ok(player)
    }

    pub fn song(file: &Path, round: bool, events: &Sender<Event>) -> Result<Self, String> {
        let out = if gst::ElementFactory::find("pulsesink").is_some() { "pulsesink client-name=Ween" } else { "autoaudiosink" };
        let line = format!(
            "filesrc name=file ! decodebin ! audioconvert ! audioresample ! volume name=volume volume=0 ! {out}"
        );
        let player = Self::new(&line, file, round, false, events)?;
        player.ready()?;
        Ok(player)
    }

    fn ready(&self) -> Result<(), String> {
        element(self.pipe.set_state(gst::State::Paused))?;
        let (result, ..) = self.pipe.state(gst::ClockTime::from_seconds(5));
        element(result)?;
        // the end of a segment does not empty the pipeline, so the next round follows at once
        let how = if self.round { gst::SeekFlags::FLUSH | gst::SeekFlags::SEGMENT } else { gst::SeekFlags::FLUSH };
        element(self.pipe.seek_simple(how, gst::ClockTime::ZERO))
    }

    pub fn again(&self) {
        let _ = self.pipe.seek_simple(gst::SeekFlags::SEGMENT, gst::ClockTime::ZERO);
    }

    pub fn position(&self) -> Option<gst::ClockTime> {
        self.pipe.query_position()
    }

    pub fn go_to(&self, place: gst::ClockTime) {
        let _ = self.pipe.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::SEGMENT, place);
    }

    pub fn play(&mut self, play: bool) {
        if self.playing != play {
            self.playing = play;
            let _ = self.pipe.set_state(if play { gst::State::Playing } else { gst::State::Paused });
        }
    }

    pub fn volume(&self, volume: f64) {
        if let Some(element) = self.pipe.by_name("volume") {
            // loudness is heard in steps like these
            element.set_property("volume", volume.powi(3));
        }
    }

    pub fn sample(&self, preroll: bool) -> Option<gst::Sample> {
        let none = gst::ClockTime::ZERO;
        let sink = self.sink.as_ref()?;
        if preroll { sink.try_pull_preroll(none) } else { sink.try_pull_sample(none) }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.pipe.set_state(gst::State::Null);
    }
}

pub fn picture(sample: &gst::Sample) -> Option<Picture> {
    let (caps, buffer) = (sample.caps()?, sample.buffer()?);
    let Ok(card) = gst_video::VideoInfoDmaDrm::from_caps(caps) else {
        let info = gst_video::VideoInfo::from_caps(caps).ok()?;
        return Some(Picture::Memory { stride: info.stride()[0] as usize, size: (info.width() as i32, info.height() as i32) });
    };
    let meta = buffer.meta::<gst_video::VideoMeta>()?;
    let planes = meta.offset().iter().zip(meta.stride()).map(|(offset, stride)| {
        let (at, skip) = buffer.find_memory(*offset..offset + 1).map(|(range, skip)| (range.start, skip))?;
        let memory = buffer.peek_memory(at).downcast_memory_ref::<gst_allocators::DmaBufMemory>()?;
        Some(Plane { fd: memory.fd(), offset: (memory.offset() + skip) as u32, stride: *stride as u32 })
    });
    let planes: Vec<Plane> = planes.collect::<Option<_>>()?;
    // the same few pictures go round; the kernel numbers them
    let id = std::fs::metadata(format!("/proc/self/fd/{}", planes.first()?.fd)).ok()?.ino();
    Some(Picture::Card {
        id,
        planes,
        fourcc: card.fourcc(),
        modifier: card.modifier(),
        size: (meta.width() as i32, meta.height() as i32),
    })
}

/// The decoder on the graphics card the compositor draws with; another card would have to copy.
pub fn decoder(card: u64) -> Option<String> {
    let place = |number: u64| {
        let (major, minor) = ((number >> 8) & 0xfff, (number & 0xff) | ((number >> 12) & 0xfff00));
        std::fs::canonicalize(format!("/sys/dev/char/{major}:{minor}/device")).ok()
    };
    let wanted = place(card)?;
    let all = gst::ElementFactory::factories_with_type(gst::ElementFactoryType::DECODER, gst::Rank::NONE);
    all.iter().map(|factory| factory.name().to_string()).filter(|name| name.starts_with("va") && name.ends_with("h264dec")).find(|name| {
        let Ok(element) = gst::ElementFactory::make(name).build() else { return false };
        let path: Option<String> = element.property("device-path");
        path.and_then(|path| std::fs::metadata(path).ok()).and_then(|node| place(node.rdev())).as_ref() == Some(&wanted)
    })
}

/// Tells whenever another player begins or stops, from everyone who speaks MPRIS.
pub fn listen(events: Sender<Event>) {
    use futures_util::StreamExt;
    let work = async move {
        let bus = zbus::Connection::session().await?;
        let changes = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .path("/org/mpris/MediaPlayer2")
            .member("PropertiesChanged")
            .build()?;
        let names = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .member("NameOwnerChanged")
            .arg0ns("org.mpris.MediaPlayer2")
            .build()?;
        let changes = zbus::MessageStream::for_match_rule(changes, &bus, None).await?;
        let names = zbus::MessageStream::for_match_rule(names, &bus, None).await?;
        let mut news = futures_util::stream::select(changes, names);
        let everyone = zbus::fdo::DBusProxy::new(&bus).await?;
        loop {
            let mut playing = false;
            for name in everyone.list_names().await? {
                if name.starts_with("org.mpris.MediaPlayer2.") {
                    let player = zbus::Proxy::new(&bus, name, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player").await?;
                    playing |= player.get_property::<String>("PlaybackStatus").await.is_ok_and(|status| status == "Playing");
                }
            }
            if events.send(Event::Others(playing)).is_err() || news.next().await.is_none() {
                return Ok::<(), Box<dyn std::error::Error>>(());
            }
            // players tell about each little thing by itself
            tokio::time::sleep(Duration::from_millis(150)).await;
            while tokio::time::timeout(Duration::ZERO, news.next()).await.is_ok_and(|more| more.is_some()) {}
        }
    };
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        if let Err(err) = runtime.map_err(Into::into).and_then(|runtime| runtime.block_on(work)) {
            eprintln!("other players: {err}");
        }
    });
}

/// What keeps a picture alive while the compositor shows it.
pub type Kept = Arc<gst::Sample>;

/// Used only to say which number a file handle has.
pub fn handle(plane: &Plane) -> std::os::fd::BorrowedFd<'_> {
    // the sample the plane belongs to is held by the caller
    unsafe { std::os::fd::BorrowedFd::borrow_raw(plane.fd.as_raw_fd()) }
}
