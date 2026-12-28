//! Wallpapers of one's own, still or moving, and the sound of the desktop.
//! `ween-wallpaper` shows and plays what is saved here.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    #[default]
    Zoom,
    Fit,
    Stretch,
}

/// When the film stands still. It always does in games and where nobody can see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rests {
    /// A window fills the screen
    #[default]
    Covered,
    /// Any window is in use
    Window,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sound {
    #[default]
    Off,
    Film,
    Music,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    pub film: Option<PathBuf>,
    pub fit: Fit,
    pub rests: Rests,
    /// Moves on battery too
    pub battery: bool,
    /// Most pictures a second a new film gets
    pub rate: u32,
    /// Seconds between two pictures of a folder
    pub every: u64,
    pub sound: Sound,
    pub music: Vec<PathBuf>,
    pub volume: f32,
    /// Only while no window is in use
    pub desktop_only: bool,
    /// Silent while another player plays
    pub polite: bool,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            film: None,
            fit: Fit::Zoom,
            rests: Rests::Covered,
            battery: false,
            rate: 30,
            every: 1800,
            sound: Sound::Off,
            music: Vec::new(),
            volume: 0.4,
            desktop_only: true,
            polite: true,
        }
    }
}

fn below(variable: &str, otherwise: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::home_dir().unwrap_or_default().join(otherwise))
}

/// The folder of the settings, and the one where COSMIC keeps the still wallpaper.
pub fn folders() -> [PathBuf; 2] {
    let cosmic = below("XDG_CONFIG_HOME", ".config").join("cosmic");
    ["org.weenos.Wallpaper/v1", "com.system76.CosmicBackground/v1"].map(|name| cosmic.join(name))
}

/// Exists while a game runs.
pub fn quiet_mark() -> PathBuf {
    below("XDG_RUNTIME_DIR", ".cache").join("ween-quiet/on")
}

pub fn quiet(on: bool) -> io::Result<()> {
    let mark = quiet_mark();
    fs::create_dir_all(mark.parent().unwrap_or(Path::new("/")))?;
    if on { fs::write(mark, "") } else { fs::remove_file(mark).or_else(|err| if err.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(err) }) }
}

impl Live {
    pub fn load() -> Self {
        let text = fs::read_to_string(folders()[0].join("all")).unwrap_or_default();
        ron::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let [folder, _] = folders();
        fs::create_dir_all(&folder)?;
        let text = ron::to_string(self).map_err(io::Error::other)?;
        // in one step, the player reads it the moment it changes
        fs::write(folder.join(".all"), text)?;
        fs::rename(folder.join(".all"), folder.join("all"))
    }

    /// The film, as long as nobody has picked another wallpaper elsewhere since.
    pub fn showing(&self) -> Option<&Path> {
        let film = self.film.as_deref().filter(|film| film.exists())?;
        let still = fs::read_to_string(folders()[1].join("all")).unwrap_or_default();
        still.contains(film.parent()?.to_str()?).then_some(film)
    }

    /// What is heard on the desktop, one after the other.
    pub fn songs(&self) -> Vec<PathBuf> {
        let songs = match self.sound {
            Sound::Off => Vec::new(),
            Sound::Film => self.showing().map(|film| film.with_file_name("sound.ogg")).into_iter().collect(),
            Sound::Music => self.music.clone(),
        };
        songs.into_iter().filter(|song| song.exists()).collect()
    }
}

/// One wallpaper the user has brought in; everything of it lies in a folder of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub name: String,
    pub folder: PathBuf,
    pub still: PathBuf,
    pub film: Option<PathBuf>,
    pub sound: bool,
}

pub fn home() -> PathBuf {
    below("XDG_DATA_HOME", ".local/share").join("ween/wallpapers")
}

fn own(folder: PathBuf) -> Option<Own> {
    let still = fs::read_dir(&folder).ok()?.flatten().map(|file| file.path());
    let still = still.into_iter().find(|file| file.file_stem().is_some_and(|stem| stem == "still"))?;
    let film = Some(folder.join("film.mp4")).filter(|film| film.exists());
    let name = folder.file_name()?.to_string_lossy().into_owned();
    Some(Own { name, still, film, sound: folder.join("sound.ogg").exists(), folder })
}

pub fn all() -> Vec<Own> {
    let mut all: Vec<Own> =
        fs::read_dir(home()).into_iter().flatten().flatten().filter_map(|entry| own(entry.path())).collect();
    all.sort_by_key(|own| own.name.to_lowercase());
    all
}

/// Only what `bring_in` made goes, never the file it was made from.
pub fn forget(own: &Own) -> io::Result<()> {
    if own.folder.parent() != Some(&home()) {
        return Err(io::Error::other("not one of ours"));
    }
    fs::remove_dir_all(&own.folder)
}

/// The largest picture any connected monitor shows.
fn largest() -> (u32, u32) {
    let ports = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    let sizes = ports.filter_map(|port| {
        let modes = fs::read_to_string(port.path().join("modes")).ok()?;
        let (w, h) = modes.lines().next()?.split_once('x')?;
        Some((w.parse().ok()?, h.trim_end_matches('i').parse().ok()?))
    });
    sizes.fold((1920, 1080), |most, size: (u32, u32)| (most.0.max(size.0), most.1.max(size.1)))
}

fn ffmpeg(arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-y"])
        .args(arguments)
        .output()
        .map_err(|err| format!("ffmpeg: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(said.lines().last().unwrap_or("ffmpeg").to_string())
}

fn is_picture(file: &Path) -> bool {
    let end = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    ["jpg", "jpeg", "png", "webp", "avif", "jxl", "bmp", "tif", "tiff"].contains(&end.as_str())
}

/// Turns any picture, video or GIF into what costs the least to show: the size of the monitor, no
/// more pictures a second than wanted, and H.264, which every graphics card unpacks by itself.
pub fn bring_in(file: &Path, rate: u32) -> Result<Own, String> {
    let named = file.file_stem().ok_or("no name")?.to_string_lossy().replace(['/', '"', '\\'], "_");
    let named = named.trim_start_matches('.');
    let folder = (1..).map(|n| if n == 1 { named.to_string() } else { format!("{named} {n}") });
    let folder = folder.map(|name| home().join(name)).find(|folder| !folder.exists()).unwrap_or_default();
    fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
    let done = make(file, &folder, rate);
    let own = done.and_then(|()| own(folder.clone()).ok_or_else(|| "nothing came out".into()));
    if own.is_err() {
        let _ = fs::remove_dir_all(&folder);
    }
    own
}

fn make(file: &Path, folder: &Path, rate: u32) -> Result<(), String> {
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let source = file.to_string_lossy();
    let mut still = path("still.jpg");
    if is_picture(file) {
        let end = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        still = path(&format!("still.{end}"));
        fs::copy(file, &still).map_err(|err| err.to_string())?;
    } else {
        let (w, h) = largest();
        let small = format!("min(1,max({w}/iw,{h}/ih))");
        // a compositor that is not told otherwise reads the colours as BT.601
        let filter = format!(
            "fps='min({rate},source_fps)',scale=w='2*trunc(iw*{small}/2)':h='2*trunc(ih*{small}/2)':\
             out_color_matrix=bt601:out_range=tv,setsar=1,format=yuv420p"
        );
        let film = path("film.mp4");
        ffmpeg(&[
            "-i", &source, "-map", "0:v:0", "-an", "-vf", &filter, "-c:v", "libx264", "-preset", "medium", "-crf", "19",
            "-refs", "3", "-colorspace", "smpte170m", "-color_range", "tv", "-movflags", "+faststart", &film,
        ])?;
        // most have no sound, and then this fails
        let sound = path("sound.ogg");
        if ffmpeg(&["-i", &source, "-map", "0:a:0", "-c:a", "libopus", "-b:a", "160k", &sound]).is_err() {
            let _ = fs::remove_file(&sound);
        }
        ffmpeg(&["-i", &film, "-frames:v", "1", "-q:v", "1", &still])?;
    }
    ffmpeg(&["-i", &still, "-frames:v", "1", "-vf", "scale=448:-2", "-q:v", "3", &path("thumb.jpg")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_and_old_ones_still_load() {
        let live = Live { film: Some("/a \"b\"/film.mp4".into()), sound: Sound::Music, ..Default::default() };
        assert_eq!(ron::from_str::<Live>(&ron::to_string(&live).unwrap()).unwrap(), live);
        assert_eq!(ron::from_str::<Live>("(volume:0.4)").unwrap(), Live::default());
        assert!(is_picture(Path::new("/x/A.PNG")) && !is_picture(Path::new("/x/a.gif")));
    }
}
