use crate::fl;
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
    pub problem: Option<Problem>,
    /// An add-on's own name for the kind.
    pub kind: Option<String>,
}

impl InfoData {
    /// `Email message, 122 B`: what it is and how much.
    pub fn summary(&self) -> String {
        let kind = if self.folder {
            fl!("kind-folder")
        } else if let Some(kind) = &self.kind {
            kind.clone()
        } else {
            describe(&self.mime, &crate::actions::data_dirs())
        };
        let amount = match self.items {
            Some(n) => Some(fl!("item-count", count = n)),
            None => self.size.map(human_size),
        };
        [Some(kind), amount, self.modified.clone()]
            .into_iter()
            .flatten()
            .reduce(|first, second| fl!("details-join", first = first, second = second))
            .unwrap_or_default()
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
        .unwrap_or_else(|| fl!("kind-file"))
}

/// Why no richer preview exists. The card says it in one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotFound,
    NotOpened,
    NoPermission,
    Password,
    WrongPassword,
    TooLarge,
    Empty,
    NothingToShow,
    NoCodec,
    NoPlayback,
    NoPdf,
    NotConverted,
    InstallLibreOffice,
    NotWholeDocument,
    InstallPostscript,
    InstallXps,
    InstallDvi,
    NotThisVersion,
    NoProgram,
    NoSandbox,
}

impl Problem {
    pub fn line(self) -> String {
        match self {
            Self::NotFound => fl!("problem-not-found"),
            Self::NotOpened => fl!("problem-not-opened"),
            Self::NoPermission => fl!("problem-no-permission"),
            Self::Password => fl!("problem-password"),
            Self::WrongPassword => fl!("problem-wrong-password"),
            Self::TooLarge => fl!("problem-too-large"),
            Self::Empty => fl!("problem-empty"),
            Self::NothingToShow => fl!("problem-nothing"),
            Self::NoCodec => fl!("problem-no-codec"),
            Self::NoPlayback => fl!("problem-no-playback"),
            Self::NoPdf => fl!("problem-no-pdf"),
            Self::NotConverted => fl!("problem-not-converted"),
            Self::InstallLibreOffice => fl!("problem-install-libreoffice"),
            Self::NotWholeDocument => fl!("problem-not-whole"),
            Self::InstallPostscript => fl!("problem-install-postscript"),
            Self::InstallXps => fl!("problem-install-xps"),
            Self::InstallDvi => fl!("problem-install-dvi"),
            Self::NotThisVersion => fl!("problem-not-this-version"),
            Self::NoProgram => fl!("problem-no-program"),
            Self::NoSandbox => fl!("problem-no-sandbox"),
        }
    }
}

/// A viewer's failure reason for a LibreOffice conversion that did not work.
pub const NOT_CONVERTED: &str = "LibreOffice could not convert this file";

/// The card's line for a viewer's failure `reason`, which is a library's or
/// this program's technical text. An unrecognized one does not say whose fault it is.
fn failure_line(reason: &str) -> Problem {
    match reason {
        crate::viewers::office::NEEDS_LIBREOFFICE => return Problem::InstallLibreOffice,
        crate::viewers::office::SANDBOXED => return Problem::NotWholeDocument,
        NOT_CONVERTED => return Problem::NotConverted,
        _ => {}
    }
    let reason = reason.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| reason.contains(w));
    if has(&["permission denied"]) {
        Problem::NoPermission
    } else if has(&["passworderror", "passwordrequired", "password required"]) {
        Problem::Password
    } else if has(&["too large", "too many", "too much", "inflates past"]) {
        Problem::TooLarge
    } else if has(&[
        "no embedded jpeg",
        "no drawable triangles",
        "no triangles",
        "no faces",
        "buffer not loaded",
        "buffer path not loaded",
    ]) {
        Problem::NothingToShow
    } else if has(&["missing a plug-in", "missing plugin", "missing a plugin"]) {
        Problem::NoCodec
    } else if has(&[
        "gstreamer unavailable",
        "audio sink",
        "could not start playback",
    ]) {
        Problem::NoPlayback
    } else if has(&["loadlibraryerror", "libpdfium"]) {
        Problem::NoPdf
    } else {
        Problem::NotOpened
    }
}

pub fn human_size(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit < 4 {
        size /= 1000.0;
        unit += 1;
    }
    let value = if unit == 0 {
        bytes.to_string()
    } else {
        format!("{size:.1}")
    };
    match unit {
        0 => fl!("size-bytes", value = value),
        1 => fl!("size-kb", value = value),
        2 => fl!("size-mb", value = value),
        3 => fl!("size-gb", value = value),
        _ => fl!("size-tb", value = value),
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
        fl!("today")
    } else if now.date().yesterday().is_ok_and(|y| then.date() == y) {
        fl!("yesterday")
    } else {
        then.strftime("%b %-d, %Y").to_string()
    };
    let clock = if military { "%H:%M" } else { "%-I:%M %p" };
    fl!(
        "day-and-time",
        day = day,
        time = then.strftime(clock).to_string()
    )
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
            problem: Some(Problem::NotFound),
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
        kind: None,
    }
}

pub fn load(path: &Path) -> InfoData {
    gather(path)
}

/// Info card for a file whose viewer failed. The card says what is wrong in
/// a line.
pub fn load_failed(path: &Path, reason: String) -> InfoData {
    log_failure();
    let data = gather(path);
    InfoData {
        problem: data.problem.or(Some(failure_line(&reason))),
        ..data
    }
}

pub fn log_failure() {
    cosmic_ext_log::warning!("preview-failed", "A file could not be previewed");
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
        assert_eq!(data.problem, Some(Problem::NotOpened));
        assert_eq!(data.size, Some(3));
        assert_eq!(gather(&f).problem, None);
    }
}
