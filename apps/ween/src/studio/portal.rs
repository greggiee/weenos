//! Asks the desktop for a screen or a window. The person chooses which, and only once.

use std::{
    fmt,
    os::fd::OwnedFd,
    sync::{Arc, Mutex},
    time::Instant,
};

use ashpd::desktop::{
    PersistMode, Session,
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType},
};

/// What the desktop has opened.
#[derive(Clone)]
pub struct Opened {
    /// The connection to PipeWire, taken out once by the engine
    pub file: Arc<Mutex<Option<OwnedFd>>>,
    pub node: u32,
    /// The program whose window it is; empty for a whole screen
    pub program: String,
    /// Opens the same screen again without a question
    pub token: String,
    pub since: Instant,
    session: Arc<Session<Screencast>>,
}

impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Opened({})", self.node)
    }
}

pub async fn open(token: String) -> Result<Opened, String> {
    ask(token).await.map_err(|err| err.to_string())
}

async fn ask(token: String) -> ashpd::Result<Opened> {
    // The question of the desktop shall not be about an "unknown app". A name is taken only before
    // anything else is said, and the window has already used the shared connection.
    let bus = ashpd::zbus::Connection::session().await?;
    if let Ok(id) = "org.weenos.Studio".parse() {
        let _ = ashpd::register_host_app_with_connection(bus.clone(), id).await;
    }
    let portal = Screencast::with_connection(bus).await?;
    let session = portal.create_session(Default::default()).await?;
    let wish = SelectSourcesOptions::default()
        .set_cursor_mode(CursorMode::Embedded)
        .set_sources(SourceType::Monitor | SourceType::Window)
        .set_multiple(false)
        .set_restore_token(Some(token.as_str()).filter(|token| !token.is_empty()))
        .set_persist_mode(PersistMode::ExplicitlyRevoked);
    portal.select_sources(&session, wish).await?;
    let answer = portal.start(&session, None, Default::default()).await?.response()?;
    let stream = answer.streams().first().ok_or(ashpd::Error::NoResponse)?;
    let node = stream.pipe_wire_node_id();
    let token = answer.restore_token().unwrap_or_default().to_string();
    let file = portal.open_pipe_wire_remote(&session, Default::default()).await?;
    let program = tokio::task::spawn_blocking(move || crate::engine::window_program(node)).await.unwrap_or_default();
    Ok(Opened { file: Arc::new(Mutex::new(Some(file))), node, program, token, since: Instant::now(), session: Arc::new(session) })
}

impl Opened {
    /// Ends the sharing, and with it the sign that the desktop shows.
    pub async fn close(self) {
        let _ = self.session.close().await;
    }
}
