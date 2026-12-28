// SPDX-License-Identifier: GPL-3.0-only

//! Headless integration test for `--dbus-service` mode.
//!
//! The test brings its own session bus (a private `dbus-daemon`) and its
//! own display (a private Xvfb), so it never touches the caller's desktop
//! and a previewer already running there cannot interfere.
//!
//! Missing `dbus-daemon` or `Xvfb` fails the test: a suite that cannot run
//! must not report success.

use crate::common::Xvfb;
use futures_util::StreamExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use zbus::match_rule::MatchRule;
use zbus::message::Type;
use zbus::{Proxy, connection};

const BUS_NAME: &str = "dev.kuiperbelt.Previewer";
const INTERFACE_NAME: &str = "dev.kuiperbelt.Previewer1";
const OBJECT_PATH: &str = "/dev/kuiperbelt/Previewer";
/// What earlier releases were called: name, object, interface.
const OLD: (&str, &str, &str) = (
    "io.github.prestonbrown.cosmic-ext-previewer",
    "/io/github/prestonbrown/cosmic_ext_previewer",
    "io.github.prestonbrown.cosmic_ext_previewer1",
);

/// The provisioned resource; a missing one fails the test with the reason.
fn required<T>(what: &str, provisioned: Result<T, String>) -> T {
    provisioned.unwrap_or_else(|reason| panic!("{what} is required: {reason}"))
}

/// A private session bus, killed on drop.
struct PrivateBus {
    daemon: Child,
    address: String,
}

impl PrivateBus {
    fn start() -> Result<PrivateBus, String> {
        use std::io::BufRead;
        let mut daemon = Command::new("dbus-daemon")
            .args([
                concat!(
                    "--config-file=",
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/bus.conf"
                ),
                "--nofork",
                "--nopidfile",
                "--print-address=1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot spawn dbus-daemon: {e}"))?;
        let mut address = String::new();
        let read = std::io::BufReader::new(daemon.stdout.take().expect("piped stdout"))
            .read_line(&mut address);
        let address = address.trim().to_string();
        if read.is_err() || address.is_empty() {
            let _ = daemon.kill();
            let _ = daemon.wait();
            return Err("dbus-daemon printed no bus address".into());
        }
        Ok(PrivateBus { daemon, address })
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// Guard that kills and reaps the service on every path (assert panics
/// included), satisfying clippy's zombie-processes lint.
/// The home is removed after the service is gone.
struct Service(Child, #[allow(dead_code)] tempfile::TempDir);

impl Service {
    fn spawn(display: &str, bus: &PrivateBus) -> Service {
        let home = tempfile::tempdir().expect("a home for the service");
        Service::spawn_in(display, bus, home)
    }

    /// With `home` as the service's home: it writes to the user's settings.
    fn spawn_in(display: &str, bus: &PrivateBus, home: tempfile::TempDir) -> Service {
        // Scrub the caller's session so the daemon can only see the private
        // bus and the private Xvfb display.
        let child = Command::new(env!("CARGO_BIN_EXE_cosmic-ext-previewer"))
            .arg("--dbus-service")
            .env("DISPLAY", display)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env_remove("WAYLAND_SOCKET")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("X_PRIVILEGED_WAYLAND_SOCKET")
            .env("HOME", home.path())
            .env("XDG_CONFIG_HOME", home.path().join(".config"))
            .env("XDG_CACHE_HOME", home.path().join(".cache"))
            .env("XDG_DATA_HOME", home.path().join(".local/share"))
            .env("XDG_STATE_HOME", home.path().join(".local/state"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn cosmic-ext-previewer --dbus-service");
        Service(child, home)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.0.try_wait()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn name_has_owner(session: &connection::Connection, name: &str) -> zbus::Result<bool> {
    let proxy = Proxy::new(
        session,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await?;
    proxy
        .call_method("NameHasOwner", &(name,))
        .await?
        .body()
        .deserialize()
}

#[tokio::test]
async fn owns_name_and_toggles() -> Result<(), Box<dyn std::error::Error>> {
    let bus = required("dbus-daemon", PrivateBus::start());
    let xvfb = required("Xvfb", Xvfb::start());
    let session = connection::Builder::address(bus.address.as_str())?
        .build()
        .await?;
    assert!(
        !name_has_owner(&session, BUS_NAME).await?,
        "a fresh private bus has no owner for {BUS_NAME}"
    );

    let mut child = Service::spawn(&xvfb.display, &bus);
    let mut owned = false;
    for _ in 0..50 {
        if name_has_owner(&session, BUS_NAME).await? {
            owned = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(owned, "service must own {BUS_NAME}");

    let proxy = Proxy::new(&session, BUS_NAME, OBJECT_PATH, INTERFACE_NAME).await?;

    // Close with no preview is a no-op: the service must stay alive.
    proxy.call_method("Close", &()).await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        child.try_wait()?.is_none(),
        "service must survive headless Close with no preview"
    );

    // ShowFile opens a window on the private display; the service must not
    // crash even though the "display" is a virtual framebuffer.
    let file = tempfile::Builder::new().suffix(".stl").tempfile()?;
    let uri = format!("file://{}", file.path().display());
    proxy.call_method("ShowFile", &(uri.as_str(), "")).await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(child.try_wait()?.is_none(), "service must survive ShowFile");

    // Watch for the Closed signal before triggering the toggle-close.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(INTERFACE_NAME)?
        .member("Closed")?
        .build();
    let mut signals = zbus::MessageStream::for_match_rule(rule, &session, None).await?;

    // The same uri again toggles: the window closes, the Closed signal is
    // emitted, and the service exits.
    proxy.call_method("ShowFile", &(uri.as_str(), "")).await?;

    let mut exited = None;
    for _ in 0..50 {
        if let Some(status) = child.try_wait()? {
            exited = Some(status);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let status = exited.expect("service must exit after toggle-close");
    assert_eq!(status.code(), Some(0), "clean exit after Closed");

    // The Closed signal must have reached the bus before the exit.
    let closed = tokio::time::timeout(Duration::from_millis(3000), signals.next()).await;
    let member_is_closed = |msg: &zbus::Message| {
        msg.header()
            .member()
            .is_some_and(|m| m.as_str() == "Closed")
    };
    assert!(
        matches!(&closed, Ok(Some(Ok(msg))) if member_is_closed(msg)),
        "Closed signal must be emitted on toggle-close, got {closed:?}"
    );

    Ok(())
}

/// A program written for an earlier release: the old name, object and
/// interface, its `Closed` signal included. The new ones are there at once.
#[tokio::test]
async fn a_caller_of_an_earlier_release_is_answered() -> Result<(), Box<dyn std::error::Error>> {
    let bus = required("dbus-daemon", PrivateBus::start());
    let xvfb = required("Xvfb", Xvfb::start());
    let session = connection::Builder::address(bus.address.as_str())?
        .build()
        .await?;
    let home = tempfile::tempdir()?;
    std::fs::create_dir_all(home.path().join(".config"))?;
    let choices = home.path().join(".config/mimeapps.list");
    std::fs::write(
        &choices,
        format!("[Default Applications]\nimage/png={}.desktop\n", OLD.0),
    )?;
    let mut child = Service::spawn_in(&xvfb.display, &bus, home);
    for _ in 0..50 {
        if name_has_owner(&session, OLD.0).await? {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(name_has_owner(&session, OLD.0).await?, "owns the old name");
    assert!(
        name_has_owner(&session, BUS_NAME).await?,
        "owns the new name"
    );
    assert_eq!(
        std::fs::read_to_string(&choices)?,
        "[Default Applications]\nimage/png=dev.kuiperbelt.Previewer.desktop\n"
    );

    let proxy = Proxy::new(&session, OLD.0, OLD.1, OLD.2).await?;
    let mut closed = Vec::new();
    for interface in [OLD.2, INTERFACE_NAME] {
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(interface)?
            .member("Closed")?
            .build();
        closed.push(zbus::MessageStream::for_match_rule(rule, &session, None).await?);
    }
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "text\n")?;
    let uri = format!("file://{}", file.display());
    proxy.call_method("ShowFile", &(uri.as_str(), "")).await?;
    proxy.call_method("Close", &()).await?;
    for (signals, path) in closed.iter_mut().zip([OLD.1, OBJECT_PATH]) {
        let msg = tokio::time::timeout(Duration::from_secs(5), signals.next())
            .await?
            .ok_or("the signal stream ended")??;
        assert_eq!(msg.header().path().map(|p| p.as_str()), Some(path));
    }
    for _ in 0..50 {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the service did not exit after closing");
}

/// Runs xdotool on `display`; its stdout.
fn xdotool(display: &str, args: &[&str]) -> String {
    let out = Command::new("xdotool")
        .args(args)
        .env("DISPLAY", display)
        .output()
        .expect("xdotool is required");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The window titled `name` on `display`, once it is mapped: its size and
/// the share of it that is pure white (a rendered blank page).
fn window_shown(display: &str, name: &str) -> Option<((u32, u32), f64)> {
    let found = xdotool(
        display,
        &["search", "--onlyvisible", "--name", &format!("^{name}$")],
    );
    let id = found.lines().next()?.to_string();
    let geometry = xdotool(display, &["getwindowgeometry", &id]);
    let (w, h) = geometry
        .lines()
        .find_map(|l| l.trim().strip_prefix("Geometry: "))?
        .split_once('x')?;
    let out = Command::new("import")
        .args(["-window", &id, "png:-"])
        .env("DISPLAY", display)
        .output()
        .expect("ImageMagick is required");
    let img = image::load_from_memory(&out.stdout).ok()?.to_rgba8();
    let white = img.pixels().filter(|p| p.0 == [255, 255, 255, 255]).count();
    let share = white as f64 / (img.width() * img.height()) as f64;
    Some(((w.parse().ok()?, h.parse().ok()?), share))
}

/// Sends `key` to the window titled `name`, once it is on screen.
async fn press(display: &str, name: &str, key: &str) {
    for _ in 0..100 {
        let found = xdotool(
            display,
            &["search", "--onlyvisible", "--name", &format!("^{name}$")],
        );
        if let Some(id) = found.lines().next() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            xdotool(display, &["windowfocus", "--sync", id]);
            xdotool(display, &["key", key]);
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no window titled {name}");
}

/// A service on a private bus and display, with `a.txt` and `b.txt` to show.
struct Folder {
    session: connection::Connection,
    _child: Service,
    xvfb: Xvfb,
    _bus: PrivateBus,
    _dir: tempfile::TempDir,
    a: String,
}

impl Folder {
    async fn start() -> Result<Folder, Box<dyn std::error::Error>> {
        let bus = required("dbus-daemon", PrivateBus::start());
        let xvfb = required("Xvfb", Xvfb::start());
        let session = connection::Builder::address(bus.address.as_str())?
            .build()
            .await?;
        let child = Service::spawn(&xvfb.display, &bus);
        for _ in 0..50 {
            if name_has_owner(&session, BUS_NAME).await? {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let dir = tempfile::tempdir()?;
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.path().join(name), "text\n")?;
        }
        let uri = |name: &str| format!("file://{}", dir.path().join(name).display());
        let a = uri("a.txt");
        Ok(Folder {
            session,
            _child: child,
            xvfb,
            _bus: bus,
            _dir: dir,
            a,
        })
    }

    async fn proxy(&self) -> zbus::Result<Proxy<'_>> {
        Proxy::new(&self.session, BUS_NAME, OBJECT_PATH, INTERFACE_NAME).await
    }

    async fn signals(&self) -> Result<zbus::MessageStream, Box<dyn std::error::Error>> {
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(INTERFACE_NAME)?
            .build();
        Ok(zbus::MessageStream::for_match_rule(rule, &self.session, None).await?)
    }
}

async fn next_member(signals: &mut zbus::MessageStream) -> Option<String> {
    let msg = tokio::time::timeout(Duration::from_secs(3), signals.next())
        .await
        .ok()??
        .ok()?;
    msg.header().member().map(|m| m.to_string())
}

#[tokio::test]
async fn a_caller_that_handles_navigation_gets_the_signals()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Folder::start().await?;
    let proxy = f.proxy().await?;
    let mut signals = f.signals().await?;
    let options = std::collections::HashMap::from([(
        "handles-navigation",
        zbus::zvariant::Value::from(true),
    )]);
    proxy
        .call_method("ShowFileWithOptions", &(f.a.as_str(), "", options))
        .await?;
    press(&f.xvfb.display, "a.txt", "Down").await;
    assert_eq!(
        next_member(&mut signals).await.as_deref(),
        Some("NextRequested")
    );
    press(&f.xvfb.display, "a.txt", "Prior").await;
    assert_eq!(
        next_member(&mut signals).await.as_deref(),
        Some("PrevRequested")
    );
    assert!(
        window_shown(&f.xvfb.display, "a.txt").is_some(),
        "the caller moves"
    );
    Ok(())
}
