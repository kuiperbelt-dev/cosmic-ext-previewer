// SPDX-License-Identifier: GPL-3.0-only

//! One quick preview window at a time: the open preview owns a session-bus
//! name and serves `Close`; the next Alt+Space calls it instead of opening
//! a second window. A window the D-Bus service opened closes the same way.
//! The quick preview window also says which file it shows, so the key can
//! tell a second press from a press on another file.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;
use zbus::interface;

pub const BUS_NAME: &str = concat!(crate::app_id!(), ".QuickPreview");
pub const INTERFACE_NAME: &str = concat!(crate::app_id!(), ".QuickPreview1");
/// [`crate::APP_ID`] as a path (a test keeps the two in step).
pub const OBJECT_PATH: &str = "/dev/kuiperbelt/Previewer/QuickPreview";

/// The file this process's window shows, as `Shown` answers it.
static SHOWN: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_shown(path: Option<&Path>) {
    if let Ok(mut shown) = SHOWN.lock() {
        *shown = path.map(Path::to_path_buf);
    }
}

/// Whether this process's overlay has the keyboard, as `HasKeyboard`
/// answers it.
static HAS_KEYBOARD: AtomicBool = AtomicBool::new(false);

pub fn set_has_keyboard(has: bool) {
    HAS_KEYBOARD.store(has, Ordering::Relaxed);
}

pub struct QuickPreviewInterface {
    tx: mpsc::Sender<()>,
}

// zbus needs a literal here; a test checks it matches INTERFACE_NAME.
#[interface(name = "dev.kuiperbelt.Previewer.QuickPreview1")]
impl QuickPreviewInterface {
    /// Close the quick preview window.
    async fn close(&self) {
        let _ = self.tx.send(()).await;
    }

    /// Whether the preview floats and has the keyboard. It is not a
    /// toplevel, so the compositor's focused app stays the one under it.
    async fn has_keyboard(&self) -> bool {
        HAS_KEYBOARD.load(Ordering::Relaxed)
    }

    /// The path of the file in the window, as bytes; empty when none.
    async fn shown(&self) -> Vec<u8> {
        SHOWN
            .lock()
            .ok()
            .and_then(|s| s.clone())
            .map(|p| p.into_os_string().into_vec())
            .unwrap_or_default()
    }
}

/// What the open quick preview window says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub file: PathBuf,
    /// The floating preview has the keyboard.
    pub has_keyboard: bool,
}

/// The open quick preview window; None when there is no such window or it
/// does not say what it shows.
pub async fn shown(conn: &zbus::Connection) -> Option<Shown> {
    let proxy = proxy(conn, BUS_NAME, OBJECT_PATH, INTERFACE_NAME)
        .await
        .ok()?;
    let no_start = zbus::proxy::MethodFlags::NoAutoStart;
    let bytes: Vec<u8> = proxy
        .call_with_flags("Shown", no_start.into(), &())
        .await
        .ok()??;
    if bytes.is_empty() {
        return None;
    }
    let has_keyboard = proxy
        .call_with_flags("HasKeyboard", no_start.into(), &())
        .await
        .ok()
        .flatten()
        .unwrap_or(false);
    Some(Shown {
        file: PathBuf::from(OsString::from_vec(bytes)),
        has_keyboard,
    })
}

/// Waits until a window told to close has let go of its name, so that the
/// next one can take it.
pub async fn released(conn: &zbus::Connection) -> zbus::Result<()> {
    let bus = zbus::fdo::DBusProxy::new(conn).await?;
    let name = zbus::names::BusName::try_from(BUS_NAME)?;
    for _ in 0..200 {
        if !bus.name_has_owner(name.clone()).await? {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    Ok(())
}

/// Ask an open preview window to close: a quick preview window, else the one
/// the D-Bus service shows for a file manager or launcher. Ok(true) when one
/// was open.
pub async fn close_existing(conn: &zbus::Connection) -> zbus::Result<bool> {
    use crate::dbus;
    Ok(
        call_close(conn, BUS_NAME, OBJECT_PATH, INTERFACE_NAME).await?
        // The service exits with its window, so an owned name is an open window.
        || call_close(
            conn,
            dbus::BUS_NAME,
            dbus::OBJECT_PATH,
            dbus::INTERFACE_NAME,
        )
        .await?
        // One of an earlier release, still open across an update.
        || call_close(
            conn,
            dbus::OLD_BUS_NAME,
            dbus::OLD_OBJECT_PATH,
            dbus::OLD_INTERFACE_NAME,
        )
        .await?,
    )
}

/// Call `Close` on `name` if a program owns it, never starting one.
/// Ok(false) when nobody does, or the owner exited before replying.
async fn call_close(
    conn: &zbus::Connection,
    name: &str,
    path: &str,
    interface: &str,
) -> zbus::Result<bool> {
    let proxy = proxy(conn, name, path, interface).await?;
    let no_start = zbus::proxy::MethodFlags::NoAutoStart.into();
    match proxy
        .call_with_flags::<_, _, ()>("Close", no_start, &())
        .await
    {
        Ok(_) => Ok(true),
        Err(zbus::Error::MethodError(error, _, _))
            if matches!(
                error.as_str(),
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
                    | "org.freedesktop.DBus.Error.NoReply"
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

async fn proxy<'a>(
    conn: &zbus::Connection,
    name: &'a str,
    path: &'a str,
    interface: &'a str,
) -> zbus::Result<zbus::Proxy<'a>> {
    zbus::proxy::Builder::new(conn)
        .destination(name)?
        .path(path)?
        .interface(interface)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
}

/// Serve `Close` and take the name; every call arrives on `tx`. The name goes when the connection is dropped.
/// Ok(None) when another quick preview window already holds the name.
pub async fn serve(tx: mpsc::Sender<()>) -> zbus::Result<Option<zbus::Connection>> {
    // Served by the builder: `object_server().at()` returns before zbus reads calls, and one that comes in
    // between, right after the name is taken, is never answered.
    let conn = zbus::connection::Builder::session()?
        .serve_at(OBJECT_PATH, QuickPreviewInterface { tx })?
        .build()
        .await?;
    match conn
        .request_name_with_flags(BUS_NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into())
        .await
    {
        Ok(
            zbus::fdo::RequestNameReply::PrimaryOwner | zbus::fdo::RequestNameReply::AlreadyOwner,
        ) => Ok(Some(conn)),
        Ok(_) | Err(zbus::Error::NameTaken) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Subscription for the quick preview window: hold the name for the app's
/// lifetime and turn `Close` calls into `Message::Close`. Losing the name
/// to another quick preview window also closes this one.
pub fn subscription() -> cosmic::iced::Subscription<crate::app::Message> {
    use crate::app::Message;
    use cosmic::iced::futures::SinkExt;
    cosmic::iced::Subscription::run_with(std::any::TypeId::of::<QuickPreviewInterface>(), |_| {
        cosmic::iced::stream::channel(
            4,
            |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                let (tx, mut rx) = mpsc::channel::<()>(4);
                // Holding the connection, and with it the name, until the app exits.
                let _conn = match serve(tx).await {
                    Ok(Some(conn)) => {
                        super::trace("serving the quick preview close call");
                        while rx.recv().await.is_some() {
                            if output.send(Message::Close).await.is_err() {
                                break;
                            }
                        }
                        Some(conn)
                    }
                    Ok(None) => {
                        let _ = output.send(Message::Close).await;
                        None
                    }
                    Err(e) => {
                        say!("cosmic-ext-previewer: quick preview toggle: {e}");
                        None
                    }
                };
                loop {
                    cosmic::iced::futures::pending!();
                }
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    async fn bus() -> zbus::Connection {
        zbus::Connection::session()
            .await
            .expect("tests need a session bus: run under dbus-run-session")
    }

    #[test]
    fn names_follow_the_app_id() {
        use zbus::object_server::Interface;
        assert_eq!(QuickPreviewInterface::name().as_str(), INTERFACE_NAME);
        let path = format!("/{}/QuickPreview", crate::APP_ID.replace('.', "/"));
        assert_eq!(OBJECT_PATH, path);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn toggle_closes_the_open_window_and_reports_it() {
        let (tx, mut rx) = mpsc::channel(4);
        let owner = serve(tx).await.unwrap().expect("the name is free");

        let caller = bus().await;
        assert!(close_existing(&caller).await.unwrap());
        let got = tokio::time::timeout(Duration::from_secs(5), rx.recv()).await;
        assert_eq!(got.ok().flatten(), Some(()));

        set_shown(Some(Path::new("/made-up/a b.pdf")));
        let open = |has_keyboard| Shown {
            file: PathBuf::from("/made-up/a b.pdf"),
            has_keyboard,
        };
        assert_eq!(shown(&caller).await, Some(open(false)));
        set_has_keyboard(true);
        assert_eq!(shown(&caller).await, Some(open(true)));
        set_has_keyboard(false);
        set_shown(None);
        assert_eq!(shown(&caller).await, None);

        // A second window loses the name race.
        let (tx2, _rx2) = mpsc::channel(4);
        assert!(serve(tx2).await.unwrap().is_none());

        drop(owner);
        // Once the owner is gone, nothing answers.
        let mut gone = false;
        for _ in 0..50 {
            if !close_existing(&caller).await.unwrap() {
                gone = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(gone, "name still answered after its owner disconnected");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn toggle_closes_the_window_the_service_shows() {
        struct Service(mpsc::Sender<()>);
        #[interface(name = "dev.kuiperbelt.Previewer1")]
        impl Service {
            async fn close(&self) {
                let _ = self.0.send(()).await;
            }
        }
        // A bus of its own: the other test expects nobody to answer.
        let mut daemon = std::process::Command::new("dbus-daemon")
            .args([
                concat!(
                    "--config-file=",
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/bus.conf"
                ),
                "--nofork",
                "--print-address",
            ])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        std::io::BufRead::read_line(
            &mut std::io::BufReader::new(daemon.stdout.take().unwrap()),
            &mut address,
        )
        .unwrap();
        let connect = || async {
            zbus::connection::Builder::address(address.trim())
                .unwrap()
                .build()
                .await
                .unwrap()
        };
        let caller = connect().await;
        assert!(!close_existing(&caller).await.unwrap());

        let owner = connect().await;
        let (tx, mut rx) = mpsc::channel(4);
        owner
            .object_server()
            .at(crate::dbus::OBJECT_PATH, Service(tx))
            .await
            .unwrap();
        owner.request_name(crate::dbus::BUS_NAME).await.unwrap();
        assert!(close_existing(&caller).await.unwrap());
        assert_eq!(rx.try_recv(), Ok(()));
        drop(owner);

        // An earlier release's service, under its old names alone.
        struct Earlier(mpsc::Sender<()>);
        #[interface(name = "io.github.prestonbrown.cosmic_ext_previewer1")]
        impl Earlier {
            async fn close(&self) {
                let _ = self.0.send(()).await;
            }
        }
        let owner = connect().await;
        let (tx, mut rx) = mpsc::channel(4);
        owner
            .object_server()
            .at("/io/github/prestonbrown/cosmic_ext_previewer", Earlier(tx))
            .await
            .unwrap();
        owner
            .request_name("io.github.prestonbrown.cosmic-ext-previewer")
            .await
            .unwrap();
        assert!(close_existing(&caller).await.unwrap());
        assert_eq!(rx.try_recv(), Ok(()));
        let _ = daemon.kill();
        let _ = daemon.wait();
    }
}
