//! The chat of a Twitch channel. Reading it needs no account.

use std::time::Duration;

use cosmic::iced::{
    Subscription,
    futures::{SinkExt, Stream, channel::mpsc::Sender},
    stream,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    time::{sleep, timeout},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub color: [u8; 3],
    pub text: String,
}

/// Reads along for as long as somebody subscribes to it.
pub fn read(channel: &str) -> Subscription<Line> {
    // people paste the address of the channel as well
    let name = channel.trim().trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_lowercase();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Subscription::none();
    }
    Subscription::run_with(name, follow)
}

fn follow(channel: &String) -> impl Stream<Item = Line> + use<> {
    let channel = channel.clone();
    stream::channel(64, async move |mut out: Sender<Line>| {
        loop {
            let _ = listen(&channel, &mut out).await;
            sleep(Duration::from_secs(10)).await;
        }
    })
}

async fn listen(channel: &str, out: &mut Sender<Line>) -> std::io::Result<()> {
    let mut wire = TcpStream::connect("irc.chat.twitch.tv:6667").await?;
    let guest = 10_000 + std::process::id() % 80_000;
    let hello = format!("CAP REQ :twitch.tv/tags\r\nNICK justinfan{guest}\r\nJOIN #{channel}\r\n");
    wire.write_all(hello.as_bytes()).await?;
    let (reader, mut writer) = wire.split();
    let mut lines = BufReader::new(reader).lines();
    // Twitch asks every five minutes whether somebody is still there
    while let Ok(line) = timeout(Duration::from_secs(400), lines.next_line()).await {
        let Some(line) = line? else { break };
        if line.starts_with("PING") {
            writer.write_all(b"PONG :tmi.twitch.tv\r\n").await?;
        } else if let Some(line) = understand(&line) {
            let _ = out.send(line).await;
        }
    }
    Ok(())
}

/// `@color=#FF0000;display-name=Ann :ann!ann@ann.tmi.twitch.tv PRIVMSG #channel :hello`
fn understand(line: &str) -> Option<Line> {
    let (tags, rest) = line.strip_prefix('@')?.split_once(' ')?;
    let (who, rest) = rest.strip_prefix(':')?.split_once(" PRIVMSG ")?;
    let text = rest.split_once(" :")?.1;
    let tag = |name: &str| {
        let mut all = tags.split(';').filter_map(|tag| tag.split_once('='));
        all.find(|(key, _)| *key == name).map(|(_, value)| value).filter(|value| !value.is_empty())
    };
    let login = who.split('!').next()?;
    let name = tag("display-name").unwrap_or(login);
    // "/me waves" arrives in a wrapping of its own
    let text = text.strip_prefix("\u{1}ACTION ").map_or(text, |text| text.trim_end_matches('\u{1}'));
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    Some(Line { name: name.into(), color: tag("color").and_then(color).unwrap_or_else(|| own_color(login)), text })
}

fn color(text: &str) -> Option<[u8; 3]> {
    let number = u32::from_str_radix(text.strip_prefix('#').filter(|hex| hex.len() == 6)?, 16).ok()?;
    let [_, red, green, blue] = number.to_be_bytes();
    Some([red, green, blue])
}

/// Who has not chosen a colour always gets the same one.
fn own_color(name: &str) -> [u8; 3] {
    const COLORS: [[u8; 3]; 6] =
        [[94, 234, 212], [167, 139, 250], [251, 146, 60], [96, 165, 250], [244, 114, 182], [163, 230, 53]];
    COLORS[name.bytes().map(usize::from).sum::<usize>() % COLORS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_understood() {
        let line = "@badge-info=;color=#0A80FF;display-name=Ann;emotes= :ann!ann@ann.tmi.twitch.tv PRIVMSG #me :hi : there";
        assert_eq!(understand(line), Some(Line { name: "Ann".into(), color: [10, 128, 255], text: "hi : there".into() }));
        let plain = "@color=;display-name= :bob!bob@bob.tmi.twitch.tv PRIVMSG #me :\u{1}ACTION waves\u{1}";
        let line = understand(plain).unwrap();
        assert_eq!((line.name.as_str(), line.text.as_str(), line.color), ("bob", "waves", own_color("bob")));
        assert_eq!(understand(":tmi.twitch.tv 001 justinfan1 :Welcome, GLHF!"), None);
        assert_eq!(understand("@x=y :a!a PART #me"), None);
    }
}
