//! The ScreenCast portal: the user picks a screen or window in a system dialog and we get a
//! PipeWire stream of just that. The choice is remembered (a restore token) until the user
//! picks again, so later sessions start without the dialog.

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ashpd::PortalError;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType, StartCastOptions,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, Session, SessionPortal};
use ashpd::zbus::{self, MatchRule, MessageStream, message};
use ashpd::zvariant::{self, OwnedObjectPath};
use futures_util::{FutureExt, StreamExt};

use crate::i18n::tr;

/// A running screencast: the PipeWire connection and node to read from.
pub struct Cast {
    pub fd: OwnedFd,
    pub node: u32,
    session: Arc<Session<Screencast>>,
    closed: Closed,
}

/// The session's `Closed` signal: the desktop ended it (sharing stopped from the desktop, the screen
/// or window went away). A portal that crashes ends the stream without it.
struct Closed {
    signal: MessageStream,
    /// It comes once, and is asked about again after that.
    came: bool,
}

impl Closed {
    fn came(&mut self) -> bool {
        // Not an error, nor the end of the signals: that is the session bus gone, not the session.
        self.came |= matches!(self.signal.next().now_or_never(), Some(Some(Ok(_))));
        self.came
    }
}

impl Cast {
    /// Whether the desktop has ended the session.
    pub fn was_closed(&mut self) -> bool {
        self.closed.came()
    }
}

impl Drop for Cast {
    fn drop(&mut self) {
        // Ends the screencast (and the desktop's "sharing" indicator) right away. Not waited for
        // longer: a portal that hangs, as it can after PipeWire restarts, would freeze the window.
        let session = self.session.clone();
        super::within(Duration::from_secs(2), move || {
            let _ = pollster::block_on(session.close());
        });
    }
}

fn token_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("tinycorder").join("screencast-token"))
}

/// The restore token in the file at `path`. A power cut can leave the file full of zeros, which
/// D-Bus closes the connection for; whether anything else is a token is for the portal to say.
fn saved_token(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().filter(|t| !t.contains('\0'))
}

/// Tells the portal what to offer, and `token`, to skip the dialog. The portal refuses one that is
/// not written as its own are (a file cut short, or a token of a newer portal: they were UUIDs
/// before xdg-desktop-portal 1.22.1), and would do so every time; without it, it asks the user.
async fn select_sources(proxy: &Screencast, session: &Session<Screencast>, cursor: CursorMode, token: Option<&str>) -> Result<(), ashpd::Error> {
    let select = |token: Option<&str>| {
        let options = SelectSourcesOptions::default()
            .set_cursor_mode(cursor)
            .set_sources(SourceType::Monitor | SourceType::Window)
            .set_multiple(false)
            .set_restore_token(token)
            .set_persist_mode(PersistMode::ExplicitlyRevoked);
        proxy.select_sources(session, options)
    };
    match select(token).await {
        Err(ashpd::Error::Portal(PortalError::InvalidArgument(_))) if token.is_some() => select(None).await?,
        selected => selected?,
    }
    // Sway and Hyprland ask the user already here, not in `Start`.
    .response()
}

/// The error of a session whose dialog the user cancelled.
pub fn cancelled() -> &'static str {
    tr!("se canceló la elección de pantalla o ventana", "choosing a screen or window was cancelled")
}

/// Another choice was asked for and not made yet: `start` shows the dialog, whatever is remembered.
static ASK: AtomicBool = AtomicBool::new(false);
/// How many times the portal was asked: only the answer to the last one is a choice. An earlier
/// dialog may still be open, and answered later.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// Asks the portal for a stream; shows the dialog unless an earlier choice can be restored.
pub fn start(cursor: bool) -> Result<Cast, String> {
    let request = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    let ask = choosing();
    let token = if ask { None } else { remembered() };
    let result = pollster::block_on(async {
        let proxy = Screencast::new().await?;
        let session = proxy.create_session(CreateSessionOptions::default()).await?;
        let closed = closed_signal(proxy.connection(), &session).await?;
        let cursor = if cursor { CursorMode::Embedded } else { CursorMode::Hidden };
        select_sources(&proxy, &session, cursor, token.as_deref()).await?;
        let streams = proxy.start(&session, None, StartCastOptions::default()).await?.response()?;
        let node = streams.streams().first().map(|s| s.pipe_wire_node_id());
        if node.is_some() && ASKED.load(Ordering::Relaxed) == request {
            let settled = remember(streams.restore_token(), ask);
            ASK.store(!settled, Ordering::Relaxed);
        }
        let fd = proxy.open_pipe_wire_remote(&session, OpenPipeWireRemoteOptions::default()).await?;
        Ok::<_, ashpd::Error>((session, closed, fd, node))
    });
    let (session, closed, fd, node) = result.map_err(|e| match e {
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled) => cancelled().to_owned(),
        // Cinnamon, MATE and Xfce have none: say so instead of naming the D-Bus interface, and, on
        // X11, where their screens are listed, what works instead.
        ashpd::Error::PortalNotFound(_) if super::x11::session() => {
            tr!("este escritorio no ofrece compartir pantalla a las apps: usa Captura de pantalla", "this desktop does not offer screen sharing to apps: use Display Capture").to_owned()
        }
        ashpd::Error::PortalNotFound(_) => {
            tr!("este escritorio no ofrece compartir pantalla a las apps (GNOME y KDE Plasma sí)", "this desktop does not offer screen sharing to apps (GNOME and KDE Plasma do)").to_owned()
        }
        e => e.to_string(),
    })?;
    let node = node.ok_or_else(|| tr!("el portal no devolvió ninguna imagen", "the portal returned no stream").to_owned())?;
    Ok(Cast { fd, node, session: Arc::new(session), closed: Closed { signal: closed, came: false } })
}

/// Keeps the token of the choice just made, for the next session. Of another choice (`another`) the
/// one before is forgotten first, whether this one can be kept or not. False if the one before is
/// still there: the next session has to ask.
fn remember(token: Option<&str>, another: bool) -> bool {
    let Some(path) = token_path() else { return true };
    if another {
        let _ = std::fs::remove_file(&path);
    }
    // Restore tokens are single use: keep the new one for next time.
    if let Some(token) = token {
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
        // Whole or not at all: a disk that is full leaves the file empty.
        let new = path.with_extension("new");
        if std::fs::write(&new, token).and_then(|()| std::fs::rename(&new, &path)).is_ok() {
            return true;
        }
        let _ = std::fs::remove_file(&new);
    }
    !another || !path.exists()
}

/// The `Closed` signal of `session`, on the connection the portal sends it to.
pub(super) async fn closed_signal<T: SessionPortal>(connection: &zbus::Connection, session: &Session<T>) -> Result<MessageStream, ashpd::Error> {
    // ashpd does not give out the session's path, only its D-Bus encoding.
    let context = zvariant::serialized::Context::new_dbus(zvariant::LE, 0);
    let path: OwnedObjectPath = zvariant::to_bytes(context, session)?.deserialize()?.0;
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .interface("org.freedesktop.portal.Session")?
        .member("Closed")?
        .path(path)?
        .build();
    Ok(MessageStream::for_match_rule(rule, connection, Some(1)).await?)
}

/// The next sessions ask, until a choice is made (`ask`), or go on with the one remembered. That one
/// stays until there is another: the dialog may be cancelled.
pub fn ask_again(ask: bool) {
    ASK.store(ask, Ordering::Relaxed);
}

/// Whether another choice was asked for and not made yet.
pub fn choosing() -> bool {
    ASK.load(Ordering::Relaxed)
}

/// The token of the choice a session can go on with, without asking.
pub fn remembered() -> Option<String> {
    saved_token(&token_path()?)
}

/// Keeps the screen on, and the computer from sleeping, while it lives: desktops turn both off when
/// nobody touches them, and a screen that is off is recorded black or as a frozen picture.
pub struct Awake(Option<zbus::Connection>);

impl Awake {
    /// Asks the Inhibit portal. The desktop holds to it for as long as the connection it was asked
    /// on, so this one is its own and even a crash ends it. `None` without a session bus.
    pub fn new() -> Option<Self> {
        Self::on(zbus::connection::Builder::session().ok()?)
    }

    fn on(bus: zbus::connection::Builder) -> Option<Self> {
        let connection = pollster::block_on(bus.build()).ok()?;
        let asking = connection.clone();
        // A portal that is slow, or hangs, must not hold up the recording; closing the connection
        // ends the wait.
        std::thread::spawn(move || {
            pollster::block_on(async {
                let (portal, path) = (Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop");
                // Cinnamon refuses a request that does not say whose it is. In Flatpak the portal
                // knows, and refuses to be told: no matter. Waited for, as the portal can take the
                // next call before it is done with this one.
                let app = (super::APP_ID, HashMap::<&str, zvariant::Value>::new());
                let _ = asking.call_method(portal, path, Some("org.freedesktop.host.portal.Registry"), "Register", &app).await;
                let options = HashMap::from([("reason", zvariant::Value::from("Recording the screen"))]);
                // The first is the window it is asked for: none.
                let what = ("", SUSPEND | IDLE, options);
                let _ = asking.call_method(portal, path, Some("org.freedesktop.portal.Inhibit"), "Inhibit", &what).await;
            });
        });
        Some(Self(Some(connection)))
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(connection) = self.0.take() {
            let _ = pollster::block_on(connection.close());
        }
    }
}

/// What the Inhibit portal is asked to keep from happening.
const SUSPEND: u32 = 4;
const IDLE: u32 = 8;

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    use super::*;

    /// A session bus of the test's own, for a pretend portal; it ends with the test, also with one
    /// that fails.
    struct Bus(Child);

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Such a bus and its address.
    fn own_bus() -> Option<(Bus, String)> {
        let bus = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).spawn();
        let Ok(bus) = bus else {
            eprintln!("skipped, no dbus-daemon");
            return None;
        };
        let (mut bus, mut address) = (Bus(bus), String::new());
        BufReader::new(bus.0.stdout.take().unwrap()).read_line(&mut address).unwrap();
        Some((bus, address))
    }

    #[test]
    fn a_recording_asks_to_stay_awake_until_it_ends() {
        let Some((_bus, address)) = own_bus() else { return };
        let builder = || zbus::connection::Builder::address(address.trim()).unwrap();
        pollster::block_on(async {
            let portal = builder().name("org.freedesktop.portal.Desktop").unwrap().build().await.unwrap();
            let mut calls = MessageStream::from(&portal).filter_map(async |m| m.ok().filter(|m| m.message_type() == message::Type::MethodCall)).boxed_local();
            let awake = Awake::on(builder()).expect("a connection");
            let told = calls.next().await.unwrap();
            assert_eq!(told.header().member().unwrap().as_str(), "Register");
            assert_eq!(told.body().deserialize::<(String, HashMap<String, zvariant::OwnedValue>)>().unwrap().0, super::super::APP_ID);
            // Asked only once the portal has answered that.
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(calls.next().now_or_never().is_none());
            portal.reply(&told.header(), &()).await.unwrap();
            let asked = calls.next().await.unwrap();
            assert_eq!(asked.header().member().unwrap().as_str(), "Inhibit");
            let (window, what, _): (String, u32, HashMap<String, zvariant::OwnedValue>) = asked.body().deserialize().unwrap();
            assert_eq!((window.as_str(), what), ("", SUSPEND | IDLE));
            // The desktop forgets the request when who made it leaves the bus.
            let desktop = zbus::fdo::DBusProxy::new(&portal).await.unwrap();
            let leaves = async |call: &zbus::Message, awake: Awake| {
                let who = call.header().sender().unwrap().to_owned();
                assert!(desktop.name_has_owner(who.clone().into()).await.unwrap());
                drop(awake);
                let left = std::time::Instant::now();
                while desktop.name_has_owner(who.clone().into()).await.unwrap() {
                    assert!(left.elapsed().as_secs() < 5, "still asking");
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            };
            leaves(&asked, awake).await;
            // Also with a portal that never answers.
            let awake = Awake::on(builder()).expect("a connection");
            let told = calls.next().await.unwrap();
            leaves(&told, awake).await;
        });
    }

    #[test]
    fn a_session_the_desktop_closed_stays_closed() {
        let Some((bus, address)) = own_bus() else { return };
        let builder = || zbus::connection::Builder::address(address.trim()).unwrap();
        pollster::block_on(async {
            let (portal, app) = (builder().build().await.unwrap(), builder().build().await.unwrap());
            let signal = async || {
                let rule = MatchRule::builder().msg_type(message::Type::Signal).member("Closed").unwrap().build();
                Closed { signal: MessageStream::for_match_rule(rule, &app, Some(1)).await.unwrap(), came: false }
            };
            let mut closed = signal().await;
            assert!(!closed.came());
            portal.emit_signal(None::<&str>, "/session", "org.freedesktop.portal.Session", "Closed", &()).await.unwrap();
            let sent = std::time::Instant::now();
            while !closed.came() {
                assert!(sent.elapsed().as_secs() < 5, "not seen");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(closed.came(), "a new session would be started");
            // The session bus went away: no reason to end a recording.
            let mut lost = signal().await;
            drop(bus);
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!lost.came() && !lost.came());
        });
    }

    #[test]
    fn the_portal_decides_whether_a_token_is_one() {
        type Options = HashMap<String, zvariant::OwnedValue>;
        let Some((_bus, address)) = own_bus() else { return };
        let builder = || zbus::connection::Builder::address(address.trim()).unwrap();
        let new_token = "Vq3_x0aZ9bYc7dXe5fWg1h";
        pollster::block_on(async {
            let portal = builder().name("org.freedesktop.portal.Desktop").unwrap().build().await.unwrap();
            let mut calls = MessageStream::from(&portal).filter_map(async |m| m.ok().filter(|m| m.message_type() == message::Type::MethodCall)).boxed_local();
            let mut tokens = Vec::new();
            // Takes one token and refuses all others; notes the ones it was given. Its user cancels
            // when asked for the pointer too.
            let pretend = async {
                while let Some(call) = calls.next().await {
                    let header = call.header();
                    let options: Options = match header.member().unwrap().as_str() {
                        "CreateSession" => call.body().deserialize().unwrap(),
                        "SelectSources" => call.body().deserialize::<(OwnedObjectPath, Options)>().unwrap().1,
                        _ => {
                            portal.reply_error(&header, "org.freedesktop.DBus.Error.Failed", &"no such thing").await.unwrap();
                            continue;
                        }
                    };
                    let text = |key: &str| options.get(key).map(|v| String::try_from(v.clone()).unwrap());
                    let sender = header.sender().unwrap();
                    let own = |kind: &str, token: String| format!("/org/freedesktop/portal/desktop/{kind}/{}/{token}", sender[1..].replace('.', "_"));
                    let answer = u32::from(options.get("cursor_mode").map(|v| u32::try_from(v.clone()).unwrap()) == Some(CursorMode::Embedded as u32));
                    let mut results = HashMap::new();
                    if let Some(token) = text("session_handle_token") {
                        results.insert("session_handle", zvariant::Value::from(own("session", token)));
                    } else {
                        let token = text("restore_token");
                        tokens.push(token.clone());
                        if token.is_some_and(|t| t != new_token) {
                            portal.reply_error(&header, "org.freedesktop.portal.Error.InvalidArgument", &"Restore token is not valid").await.unwrap();
                            continue;
                        }
                    }
                    let request = OwnedObjectPath::try_from(own("request", text("handle_token").unwrap())).unwrap();
                    portal.reply(&header, &request).await.unwrap();
                    portal.emit_signal(Some(sender.as_str()), &request, "org.freedesktop.portal.Request", "Response", &(answer, results)).await.unwrap();
                }
            };
            let app = async {
                let proxy = Screencast::with_connection(builder().build().await.unwrap()).await.unwrap();
                for token in [Some(new_token), Some("5f1c2b1e-0a4d"), Some(""), None] {
                    let session = proxy.create_session(CreateSessionOptions::default()).await.unwrap();
                    select_sources(&proxy, &session, CursorMode::Hidden, token).await.unwrap();
                }
                let session = proxy.create_session(CreateSessionOptions::default()).await.unwrap();
                let cancelled = select_sources(&proxy, &session, CursorMode::Embedded, None).await;
                assert!(matches!(cancelled, Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled))), "{cancelled:?}");
            };
            futures_util::future::select(std::pin::pin!(pretend), std::pin::pin!(app)).await;
            let given: Vec<_> = tokens.iter().map(Option::as_deref).collect();
            // The one it takes once, and each it refuses followed by none.
            assert_eq!(given, [Some(new_token), Some("5f1c2b1e-0a4d"), None, Some(""), None, None, None]);
        });
    }

    #[test]
    fn a_token_file_full_of_zeros_is_not_used() {
        let path = std::env::temp_dir().join(format!("tinycorder-token-{}", std::process::id()));
        for (text, token) in [("Vq3_x0aZ9bYc7dXe5fWg1h", Some("Vq3_x0aZ9bYc7dXe5fWg1h")), ("\0\0\0\0", None)] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(saved_token(&path).as_deref(), token);
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!(saved_token(&path), None);
    }
}
