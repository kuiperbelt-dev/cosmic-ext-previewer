// SPDX-License-Identifier: GPL-3.0-only

//! Add-ons: kinds of file another program turns into something Previewer
//! shows. A format file ([`format`]) names the program, [`run`] boxes it.
//! Previewer ships format files for a few kinds as packages of their own, and
//! knows their names so that the card can say which one to install.

pub mod format;
pub mod run;

pub use format::Output;
pub use run::Converter;

use crate::registry::Registry;
use format::Match;
use mime::Mime;
use std::io::Read;
use std::path::Path;

/// A kind one of Previewer's own add-on packages shows.
struct Known {
    types: &'static [&'static str],
    extensions: &'static [&'static str],
    note: &'static str,
}

const INSTALL_POSTSCRIPT: &str =
    "Install cosmic-ext-previewer-postscript to preview PostScript files";
const INSTALL_XPS: &str = "Install cosmic-ext-previewer-xps to preview XPS files";
const INSTALL_DVI: &str = "Install cosmic-ext-previewer-dvi to preview DVI files";
const FLATPAK_NOTE: &str = "This version of Previewer can’t show this kind of file";

const KNOWN: [Known; 3] = [
    Known {
        types: &["application/postscript", "image/x-eps"],
        extensions: &["ps", "eps"],
        note: INSTALL_POSTSCRIPT,
    },
    Known {
        types: &["application/vnd.ms-xpsdocument", "application/oxps"],
        extensions: &["xps", "oxps"],
        note: INSTALL_XPS,
    },
    Known {
        types: &["application/x-dvi"],
        extensions: &["dvi"],
        note: INSTALL_DVI,
    },
];

/// Every line the card can show in place of an add-on's preview.
pub const NOTES: [&str; 6] = [
    INSTALL_POSTSCRIPT,
    INSTALL_XPS,
    INSTALL_DVI,
    FLATPAK_NOTE,
    run::NO_PROGRAM,
    run::NEEDS_BOX,
];

/// A file that is an add-on's to show.
pub enum Claim {
    Convert(Converter),
    /// Why it cannot be shown, and the add-on's name for the kind.
    Blocked {
        note: &'static str,
        kind: Option<String>,
    },
}

/// The add-on for `path`, which [`crate::filetype`] calls `mime`, when it is
/// one's to show. `registry` holds Previewer's own viewers, whose files an
/// add-on does not take over.
pub fn claim(path: &Path, mime: &Mime, misnamed: bool, registry: &Registry) -> Option<Claim> {
    let named = mime_guess::from_path(path).first_or_octet_stream();
    let shown_here = |mime: &Mime, path: &Path| {
        let ours = KNOWN.iter().any(|k| k.types.contains(&mime.essence_str()));
        !ours
            && registry
                .select(mime, path)
                .is_some_and(|(id, _)| id != "info")
    };
    // What the name says, and what the first bytes say against the name.
    let taken = shown_here(&named, path) || (misnamed && shown_here(mime, Path::new("")));
    let built_in = |how| taken || (how == Match::Type && shown_here(mime, Path::new("")));

    let mut head = Vec::new();
    let _ = std::fs::File::open(path).and_then(|f| f.take(64).read_to_end(&mut head));
    let dirs = crate::actions::data_dirs();
    let own_first = ["XDG_DATA_HOME", "HOME"]
        .iter()
        .any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()));
    let formats = format::load(&dirs, own_first);
    if let Some(found) = format::choose(formats, mime.essence_str(), path, &head, built_in) {
        let kind = found.name.clone();
        return Some(match Converter::detect(found) {
            Ok(converter) => Claim::Convert(converter),
            Err(note) => Claim::Blocked {
                note,
                kind: Some(kind),
            },
        });
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let known = KNOWN
        .iter()
        .find(|k| k.types.contains(&mime.essence_str()))
        .or_else(|| {
            KNOWN
                .iter()
                .find(|k| !taken && k.extensions.contains(&ext.as_str()))
        })?;
    let note = if crate::viewers::office::in_flatpak() {
        FLATPAK_NOTE
    } else {
        known.note
    };
    Some(Claim::Blocked { note, kind: None })
}
