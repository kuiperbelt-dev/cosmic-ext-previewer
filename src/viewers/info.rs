use crate::registry::{Rank, Viewer};
use mime::Mime;
use std::path::Path;

pub struct InfoViewer;

impl Viewer for InfoViewer {
    fn id(&self) -> &'static str {
        "info"
    }
    fn supports(&self, mime: &Mime, path: &Path) -> Rank {
        let _ = (mime, path);
        Rank::Fallback
    }
}

#[derive(Debug, Clone, Default)]
pub struct InfoData {
    pub name: String,
    /// Empty for a folder or a file that is not there.
    pub mime: String,
    pub folder: bool,
    pub size: Option<u64>,
    /// How many things a folder holds.
    pub items: Option<usize>,
    pub modified: Option<String>,
    /// Why no richer preview exists, as the one line the card shows.
    pub problem: Option<&'static str>,
}

impl InfoData {
    /// `Email message, 122 B`: what it is and how much.
    pub fn summary(&self) -> String {
        let kind = if self.folder {
            "Folder".to_string()
        } else {
            describe(&self.mime, &crate::actions::data_dirs())
        };
        let amount = match self.items {
            Some(1) => Some("1 item".to_string()),
            Some(n) => Some(format!("{n} items")),
            None => self.size.map(human_size),
        };
        [Some(kind), amount, self.modified.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The system's icon for it.
    pub fn icon(&self) -> String {
        if self.folder {
            "folder".to_string()
        } else {
            self.mime.replace('/', "-")
        }
    }
}

/// The desktop's words for a type, as `dirs` hold them.
fn describe(mime: &str, dirs: &[std::path::PathBuf]) -> String {
    let unnamed = mime.is_empty() || mime == mime::APPLICATION_OCTET_STREAM.essence_str();
    (!unnamed)
        .then(|| {
            dirs.iter()
                .map(|d| d.join("mime").join(format!("{mime}.xml")))
                .find_map(|p| std::fs::read_to_string(p).ok())
        })
        .flatten()
        .and_then(|xml| {
            // The comment without a language is the English one.
            let text = xml.split_once("<comment>")?.1.split_once("</comment>")?.0;
            Some(
                text.replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&"),
            )
        })
        .unwrap_or_else(|| "File".to_string())
}

pub const NOT_FOUND: &str = "File not found";
pub const NOT_OPENED: &str = "This file could not be opened";
const NO_PERMISSION: &str = "No permission to open this file";
pub const PASSWORD: &str = "This file needs a password";
pub const TOO_LARGE: &str = "This file is too large to preview";
pub const WRONG_PASSWORD: &str = "Wrong password";
pub const EMPTY: &str = "This file is empty";
const NOTHING_TO_SHOW: &str = "Nothing to show in this file";
const NO_CODEC: &str = "This computer has no support for this kind of video or sound";
const NO_PLAYBACK: &str = "Cannot play audio or video";
const NO_PDF: &str = "Cannot open PDF files";
pub const NOT_CONVERTED: &str = "LibreOffice could not convert this file";

/// The card's line for a viewer's failure `reason`, which is a library's or
/// this program's technical text. An unrecognized one does not say whose fault it is.
fn failure_line(reason: &str) -> &'static str {
    for note in [
        crate::viewers::office::INSTALL_NOTE,
        crate::viewers::office::SANDBOX_NOTE,
        NOT_CONVERTED,
    ] {
        if reason == note {
            return note;
        }
    }
    let reason = reason.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| reason.contains(w));
    if has(&["permission denied"]) {
        NO_PERMISSION
    } else if has(&["passworderror", "passwordrequired", "password required"]) {
        PASSWORD
    } else if has(&["too large", "too many", "too much", "inflates past"]) {
        TOO_LARGE
    } else if has(&[
        "no embedded jpeg",
        "no drawable triangles",
        "no triangles",
        "no faces",
        "buffer not loaded",
        "buffer path not loaded",
    ]) {
        NOTHING_TO_SHOW
    } else if has(&["missing a plug-in", "missing plugin", "missing a plugin"]) {
        NO_CODEC
    } else if has(&[
        "gstreamer unavailable",
        "audio sink",
        "could not start playback",
    ]) {
        NO_PLAYBACK
    } else if has(&["loadlibraryerror", "libpdfium"]) {
        NO_PDF
    } else {
        NOT_OPENED
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

/// A time as the desktop writes it: today's and yesterday's by name.
pub fn fmt_time(t: std::time::SystemTime) -> String {
    jiff::Zoned::try_from(t)
        .map(|then| date_line(&then, &jiff::Zoned::now(), military_time()))
        .unwrap_or_default()
}

fn date_line(then: &jiff::Zoned, now: &jiff::Zoned, military: bool) -> String {
    let day = if then.date() == now.date() {
        "Today".to_string()
    } else if now.date().yesterday().is_ok_and(|y| then.date() == y) {
        "Yesterday".to_string()
    } else {
        then.strftime("%b %-d, %Y").to_string()
    };
    let clock = if military { "%H:%M" } else { "%-I:%M %p" };
    format!("{day}, {}", then.strftime(clock))
}

/// The clock COSMIC's settings ask for.
fn military_time() -> bool {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    set("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| set("HOME").map(|h| Path::new(&h).join(".config")))
        .and_then(|config| {
            std::fs::read_to_string(
                config.join("cosmic/com.system76.CosmicAppletTime/v1/military_time"),
            )
            .ok()
        })
        .is_some_and(|v| v.trim() == "true")
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn gather(path: &Path) -> InfoData {
    if matches!(path.try_exists(), Ok(false)) {
        return InfoData {
            name: file_name(path),
            problem: Some(NOT_FOUND),
            ..InfoData::default()
        };
    }
    let meta = std::fs::metadata(path).ok();
    let folder = meta.as_ref().is_some_and(std::fs::Metadata::is_dir);
    let mime = if folder {
        String::new()
    } else {
        crate::filetype::detect(path).essence_str().to_string()
    };
    InfoData {
        name: file_name(path),
        mime,
        folder,
        size: meta.as_ref().filter(|_| !folder).map(|m| m.len()),
        items: folder
            .then(|| std::fs::read_dir(path).ok().map(Iterator::count))
            .flatten(),
        modified: meta.as_ref().and_then(|m| m.modified().ok()).map(fmt_time),
        problem: None,
    }
}

pub fn load(path: &Path) -> InfoData {
    gather(path)
}

/// Info card for a file whose viewer failed. The card says what is wrong in
/// a line; `reason` goes to the log.
pub fn load_failed(path: &Path, reason: String) -> InfoData {
    log_failure(path, &reason);
    let data = gather(path);
    InfoData {
        problem: data.problem.or(Some(failure_line(&reason))),
        ..data
    }
}

pub fn log_failure(path: &Path, reason: &str) {
    say!(
        "cosmic-ext-previewer: {} {}: {reason}",
        jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S%.3f"),
        path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(999), "999 B");
        assert_eq!(human_size(1000), "1.0 KB");
        assert_eq!(human_size(1_500_000), "1.5 MB");
        assert_eq!(human_size(3_000_000_000), "3.0 GB");
    }

    #[test]
    fn gather_reads_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let f = dir.join("hello.md");
        std::fs::write(&f, "# hi").unwrap();
        let data = gather(&f);
        assert_eq!(data.name, "hello.md");
        assert_eq!(data.mime, "text/markdown");
        assert_eq!(data.size, Some(4));
        assert!(data.modified.is_some());
    }

    #[test]
    fn a_folder_says_how_much_it_holds() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["a", "b"] {
            std::fs::write(tmp.path().join(name), "x").unwrap();
        }
        let data = gather(tmp.path());
        assert_eq!((data.items, data.size), (Some(2), None));
        assert!(
            data.summary().starts_with("Folder, 2 items, Today, "),
            "{}",
            data.summary()
        );
    }

    #[test]
    fn a_type_is_named_in_the_desktops_words() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("mime/message")).unwrap();
        std::fs::write(
            tmp.path().join("mime/message/rfc822.xml"),
            "<mime-type>\n <comment>Email &amp; more</comment>\n <comment xml:lang=\"de\">E-Mail</comment>",
        )
        .unwrap();
        let dirs = [tmp.path().to_path_buf()];
        assert_eq!(describe("message/rfc822", &dirs), "Email & more");
        assert_eq!(describe("application/x-unheard-of", &dirs), "File");
    }

    #[test]
    fn dates_name_today_and_yesterday() {
        let at = |s: &str| {
            s.parse::<jiff::civil::DateTime>()
                .unwrap()
                .to_zoned(jiff::tz::TimeZone::UTC)
                .unwrap()
        };
        let now = at("2026-03-01T09:00");
        for (then, military, shown) in [
            ("2026-03-01T00:49", false, "Today, 12:49 AM"),
            ("2026-02-28T13:05", true, "Yesterday, 13:05"),
            ("2025-12-03T13:05", false, "Dec 3, 2025, 1:05 PM"),
        ] {
            assert_eq!(date_line(&at(then), &now, military), shown);
        }
    }

    #[test]
    fn a_file_that_fails_keeps_its_details_under_one_plain_line() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("bad.woff2");
        std::fs::write(&f, "xyz").unwrap();
        let data = load_failed(&f, "PdfiumLibraryInternalError( FormatError, )".to_string());
        assert_eq!(data.problem, Some("This file could not be opened"));
        assert_eq!(data.size, Some(3));
        assert_eq!(gather(&f).problem, None);
    }

    #[test]
    fn a_missing_file_says_so_and_has_no_details() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("gone.pdf");
        for data in [gather(&f), load_failed(&f, "No such file".to_string())] {
            assert_eq!(data.problem, Some("File not found"));
            assert_eq!(data.name, "gone.pdf");
            assert_eq!((data.mime.as_str(), data.size), ("", None));
        }
    }

    #[test]
    fn a_failure_that_is_not_damage_is_named_for_what_it_is() {
        for (reason, line) in [
            (
                "Permission denied (os error 13)",
                "No permission to open this file",
            ),
            (
                "PdfiumLibraryInternalError( PasswordError, )",
                "This file needs a password",
            ),
            (
                "file too large: 900000000",
                "This file is too large to preview",
            ),
            (
                "SVGZ inflates past 64 MB",
                "This file is too large to preview",
            ),
            ("no embedded JPEG preview", "Nothing to show in this file"),
            (
                "Your GStreamer installation is missing a plug-in.",
                "This computer has no support for this kind of video or sound",
            ),
            (
                "GStreamer unavailable: init failed",
                "Cannot play audio or video",
            ),
            (
                "Install LibreOffice for a full preview",
                "Install LibreOffice for a full preview",
            ),
            (
                "LibreOffice could not convert this file",
                "LibreOffice could not convert this file",
            ),
            (
                "invalid Zip archive: no central directory",
                "This file could not be opened",
            ),
        ] {
            assert_eq!(failure_line(reason), line, "{reason}");
        }
    }
}
