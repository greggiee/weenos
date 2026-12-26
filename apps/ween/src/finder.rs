//! The installed apps, and the search that COSMIC's launcher uses as well.

use std::{path::PathBuf, process::Stdio};

use cosmic::{
    Element,
    iced::{
        ContentFit, Length, Rectangle, Subscription,
        futures::{SinkExt, channel::mpsc},
        stream,
        widget::{canvas::Frame, image},
    },
    widget::{icon, svg},
};
use futures_util::StreamExt;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Clone, Debug)]
pub enum Picture {
    Vector(svg::Handle),
    Pixels(image::Handle),
}

impl Picture {
    pub fn named(name: &str) -> Self {
        let path = if name.starts_with('/') {
            Some(PathBuf::from(name))
        } else {
            icon::from_name(name).size(96).path()
        };
        let path = path.or_else(|| icon::from_name("application-x-executable").size(96).path());
        match path {
            Some(path) if path.extension().is_some_and(|end| end == "svg" || end == "svgz") => {
                Self::Vector(svg::Handle::from_path(path))
            }
            Some(path) => Self::Pixels(image::Handle::from_path(path)),
            None => Self::Vector(svg::Handle::from_memory(b"<svg xmlns='http://www.w3.org/2000/svg'/>".as_slice())),
        }
    }

    pub fn draw(&self, frame: &mut Frame, place: Rectangle, opacity: f32) {
        match self {
            Self::Vector(handle) => {
                frame.draw_svg(place, cosmic::iced::core::svg::Svg::new(handle.clone()).opacity(opacity));
            }
            Self::Pixels(handle) => {
                frame.draw_image(place, cosmic::iced::core::image::Image::new(handle.clone()).opacity(opacity));
            }
        }
    }

    pub fn view<'a, M: 'a>(&self, size: f32) -> Element<'a, M> {
        let size = Length::Fixed(size);
        match self {
            Self::Vector(handle) => svg(handle.clone()).width(size).height(size).into(),
            Self::Pixels(handle) => image(handle.clone())
                .width(size)
                .height(size)
                .content_fit(ContentFit::Contain)
                .into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub picture: Picture,
}

/// Every app with an icon of its own, by name. Reads many small files, so not for the drawing thread.
pub fn apps() -> Vec<App> {
    let locale = std::env::var("LC_ALL").or_else(|_| std::env::var("LC_MESSAGES")).or_else(|_| std::env::var("LANG"));
    let locale = locale.unwrap_or_default();
    let full = locale.split('.').next().unwrap_or_default().to_string();
    let short = full.split('_').next().unwrap_or_default().to_string();
    let mut apps: Vec<App> = cosmic::desktop::load_applications(&[full, short], false, Some("COSMIC"))
        .filter_map(|entry| {
            let name = match &entry.icon {
                cosmic::desktop::fde::IconSource::Name(name) => name.clone(),
                cosmic::desktop::fde::IconSource::Path(path) => path.to_string_lossy().into_owned(),
            };
            let picture = Picture::named(&name);
            Some(App { picture, id: entry.id, name: own_name(entry.name), path: entry.path? })
        })
        .collect();
    apps.sort_by_cached_key(|app| plain(&app.name));
    apps
}

/// "COSMIC Files" is just "Files" here.
fn own_name(name: String) -> String {
    name.strip_prefix("COSMIC ").map_or(name.clone(), Into::into)
}

/// For sorting: á belongs next to a.
pub fn plain(name: &str) -> String {
    let base = |c: char| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ő' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ű' => 'u',
        'ç' | 'ć' => 'c',
        'ł' => 'l',
        'ñ' | 'ń' => 'n',
        'ś' => 's',
        'ź' | 'ż' => 'z',
        other => other,
    };
    name.to_lowercase().chars().map(base).collect()
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub id: u32,
    pub name: String,
    pub about: String,
    pub window: bool,
    pub picture: Picture,
}

#[derive(Clone, Debug)]
pub enum Ask {
    /// Nothing typed gives the open windows.
    Search(String),
    Pick(u32),
}

#[derive(Clone, Debug)]
pub enum Answer {
    Ready(mpsc::Sender<Ask>),
    Found(Vec<Hit>),
    Open(PathBuf),
    Fill(String),
    Close,
}

#[derive(Deserialize)]
enum Reply {
    Update(Vec<Row>),
    DesktopEntry { path: PathBuf },
    Fill(String),
    Close,
    #[serde(untagged)]
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Row {
    id: u32,
    name: String,
    #[serde(default)]
    description: String,
    icon: Option<Icon>,
    category_icon: Option<Icon>,
    window: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
enum Icon {
    Name(String),
    Mime(String),
}

fn understand(line: &str) -> Option<Answer> {
    Some(match serde_json::from_str(line).ok()? {
        Reply::Update(rows) => Answer::Found(
            rows.into_iter()
                .map(|row| {
                    let name = match row.icon.or(row.category_icon) {
                        Some(Icon::Name(name)) => name,
                        Some(Icon::Mime(mime)) => mime.replace('/', "-"),
                        None => "system-search".into(),
                    };
                    // for a window the second line is its title
                    let window = row.window.is_some();
                    let (name_of, about) =
                        if window { (row.description, row.name) } else { (own_name(row.name), row.description) };
                    let about = about.strip_prefix("System - ").map_or(about.clone(), Into::into);
                    Hit { id: row.id, name: name_of, about, window, picture: Picture::named(&name) }
                })
                .collect(),
        ),
        Reply::DesktopEntry { path } => Answer::Open(path),
        Reply::Fill(text) => Answer::Fill(text),
        Reply::Close => Answer::Close,
        Reply::Other(_) => return None,
    })
}

/// Runs the search for as long as somebody subscribes to it.
pub fn search() -> Subscription<Answer> {
    Subscription::run(|| {
        stream::channel(8, async |mut out: mpsc::Sender<Answer>| {
            let mut launcher = std::process::Command::new("pop-launcher");
            crate::system::apart(&mut launcher);
            let child = tokio::process::Command::from(launcher)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn();
            let Ok(mut child) = child else { return };
            let mut input = child.stdin.take().unwrap();
            let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
            let (sender, mut questions) = mpsc::channel(8);
            let _ = out.send(Answer::Ready(sender)).await;
            loop {
                tokio::select! {
                    ask = questions.next() => {
                        let line = match ask {
                            Some(Ask::Search(text)) => serde_json::json!({ "Search": text }),
                            Some(Ask::Pick(id)) => serde_json::json!({ "Activate": id }),
                            None => return,
                        };
                        if input.write_all(format!("{line}\n").as_bytes()).await.is_err() {
                            return;
                        }
                    }
                    line = lines.next_line() => {
                        let Ok(Some(line)) = line else { return };
                        if let Some(answer) = understand(&line) {
                            let _ = out.send(answer).await;
                        }
                    }
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_the_search_are_understood() {
        let line = r#"{"Update":[{"id":3,"name":"Doc — Edit","description":"Edit","icon":{"Name":"edit"},"window":[0,5]},
            {"id":4,"name":"2+2 = 4","description":"","icon":null,"category_icon":{"Mime":"text/plain"}}]}"#;
        let Some(Answer::Found(hits)) = understand(line) else { panic!() };
        assert!(hits[0].window && hits[0].name == "Edit" && hits[0].about == "Doc — Edit");
        assert!(!hits[1].window && hits[1].id == 4);
        assert!(matches!(understand(r#""Close""#), Some(Answer::Close)));
        assert!(matches!(
            understand(r#"{"DesktopEntry":{"path":"/a.desktop","gpu_preference":"Default","action_name":null}}"#),
            Some(Answer::Open(path)) if path == PathBuf::from("/a.desktop")
        ));
        assert!(understand(r#"{"Context":{"id":1,"options":[]}}"#).is_none());
        assert!(understand("nonsense").is_none());
        assert_eq!(plain("Ördög Árny"), "ordog arny");
    }
}
