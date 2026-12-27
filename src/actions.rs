// SPDX-License-Identifier: GPL-3.0-only

//! What can be done with the file on show: opening it in an app, showing it
//! in Files and copying what is seen.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// An installed app that opens the file on show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    /// Its desktop entry.
    pub entry: PathBuf,
}

/// The apps that open `path`, the default one first, without this one.
/// Starts short processes: call it off the UI thread.
pub fn apps(path: &Path) -> Vec<App> {
    let gio = |args: &[&std::ffi::OsStr]| {
        Command::new("gio")
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let listing = gio(&[
        "info".as_ref(),
        "-a".as_ref(),
        "standard::content-type".as_ref(),
        path.as_os_str(),
    ])
    .and_then(|info| content_type(&info).map(str::to_string))
    .and_then(|kind| gio(&["mime".as_ref(), kind.as_ref()]));
    let dirs = data_dirs();
    let language = std::env::var("LC_MESSAGES")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    listing
        .map(|l| openers(&l))
        .unwrap_or_default()
        .into_iter()
        .filter(|id| {
            let app = id.strip_suffix(".desktop");
            app != Some(crate::APP_ID) && app != Some(crate::OLD_APP_ID)
        })
        .filter_map(|id| {
            let entry = dirs
                .iter()
                .map(|d| d.join("applications").join(&id))
                .find(|p| p.is_file())?;
            let name = entry_name(&std::fs::read_to_string(&entry).ok()?, &language)?;
            Some(App { name, entry })
        })
        .collect()
}

/// The type in the output of `gio info -a standard::content-type`.
fn content_type(info: &str) -> Option<&str> {
    info.lines()
        .find_map(|l| l.trim().strip_prefix("standard::content-type:"))
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

/// The desktop entries in the output of `gio mime TYPE`, the default first.
fn openers(listing: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for line in listing.lines() {
        let id = if line.starts_with("Default application for") {
            line.rsplit_once(": ").map(|(_, id)| id)
        } else {
            line.strip_prefix('\t')
        };
        let Some(id) = id.map(str::trim).filter(|id| id.ends_with(".desktop")) else {
            continue;
        };
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

/// The folders that hold desktop entries and type descriptions, the user's
/// own first.
pub fn data_dirs() -> Vec<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|h| Path::new(&h).join(".local/share")));
    let system = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(std::env::split_paths(&system))
        .collect()
}

/// A desktop entry's name in `language` (`de_DE.UTF-8`), else its plain one.
fn entry_name(entry: &str, language: &str) -> Option<String> {
    let full = language.split(['.', '@']).next().unwrap_or("");
    let short = full.split('_').next().unwrap_or("");
    let mut lines = entry
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['));
    let (mut plain, mut near, mut exact) = (None, None, None);
    for line in &mut lines {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = Some(value.trim().to_string());
        match key.trim() {
            "Name" => plain = value,
            k if k == format!("Name[{full}]") => exact = value,
            k if k == format!("Name[{short}]") => near = value,
            _ => {}
        }
    }
    exact.or(near).or(plain)
}

/// Starts `app` with `path`.
pub fn open_in(app: &App, path: &Path) -> bool {
    Command::new("gio")
        .arg("launch")
        .arg(&app.entry)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Shows `path` selected in the file manager, or its folder where the file
/// manager cannot select.
pub async fn show_in_files(path: PathBuf) {
    let shown = async {
        let bus = zbus::Connection::session().await?;
        bus.call_method(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            Some("org.freedesktop.FileManager1"),
            "ShowItems",
            &(vec![file_uri(&path)], ""),
        )
        .await
    };
    if shown.await.is_err()
        && let Some(folder) = path.parent().map(Path::to_path_buf)
    {
        let _ = tokio::task::spawn_blocking(move || Command::new("xdg-open").arg(folder).status())
            .await;
    }
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// A picture as other apps paste it.
pub struct Png(pub Vec<u8>);

impl cosmic::iced::clipboard::mime::AsMimeTypes for Png {
    fn available(&self) -> Cow<'static, [String]> {
        Cow::Owned(vec!["image/png".to_string()])
    }
    fn as_bytes(&self, mime_type: &str) -> Option<Cow<'static, [u8]>> {
        (mime_type == "image/png").then(|| Cow::Owned(self.0.clone()))
    }
}

/// The picture in `handle` as a PNG.
pub fn png(handle: &cosmic::widget::image::Handle) -> Option<Png> {
    let cosmic::widget::image::Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };
    let mut out = std::io::Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut out,
        pixels,
        *width,
        *height,
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .ok()?;
    Some(Png(out.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_app_comes_first_and_none_twice() {
        let listing = "Default application for 'text/plain': b.desktop\n\
                       Registered applications:\n\ta.desktop\n\tb.desktop\n\
                       Recommended applications:\n\ta.desktop\n";
        assert_eq!(openers(listing), ["b.desktop", "a.desktop"]);
        assert_eq!(
            openers("No default applications for 'x/y'\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_app_is_named_in_the_users_language() {
        let entry = "[Desktop Entry]\nName=Text Editor\nName[de]=Texteditor\n\
                     Name[pt_BR]=Editor de Texto\n[Desktop Action new]\nName=New\n";
        assert_eq!(entry_name(entry, "de_DE.UTF-8").unwrap(), "Texteditor");
        assert_eq!(entry_name(entry, "pt_BR").unwrap(), "Editor de Texto");
        assert_eq!(entry_name(entry, "fr_FR.UTF-8").unwrap(), "Text Editor");
    }

    #[test]
    fn a_uri_escapes_what_a_name_may_hold() {
        assert_eq!(
            file_uri(Path::new("/a b/100%#é.txt")),
            "file:///a%20b/100%25%23%C3%A9.txt"
        );
    }

    #[test]
    fn a_picture_is_copied_as_the_same_pixels() {
        let handle = cosmic::widget::image::Handle::from_rgba(2, 1, vec![9, 8, 7, 255, 1, 2, 3, 0]);
        let back = image::load_from_memory(&png(&handle).unwrap().0).unwrap();
        assert_eq!(back.to_rgba8().into_raw(), [9, 8, 7, 255, 1, 2, 3, 0]);
    }
}
