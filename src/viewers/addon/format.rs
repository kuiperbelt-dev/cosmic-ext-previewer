// SPDX-License-Identifier: GPL-3.0-only

//! Format files: how an add-on says which files it takes and what program
//! makes something Previewer can show of them. `docs/ADDONS.md` describes
//! them.
//!
//! They are key files like desktop entries and thumbnailers: nothing to
//! install to read them, and three lines of shell can write one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The group every format file starts with.
const GROUP: &str = "[Previewer Format]";
/// The version of the file's form this program reads.
const VERSION: &str = "1";
/// The folder of format files below each data folder.
const FOLDER: &str = "cosmic-ext-previewer/formats";
const ENDING: &str = "format";
/// Seconds a program gets when its file says nothing, and at most.
const DEFAULT_SECONDS: u64 = 30;
const MOST_SECONDS: u64 = 120;
/// Largest format file read.
const MOST_BYTES: u64 = 16 << 10;

/// What a program makes, which decides what shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Pdf,
    Png,
    Text,
    Csv,
    Gltf,
    Stl,
}

impl Output {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "pdf" => Self::Pdf,
            "png" => Self::Png,
            "text" => Self::Text,
            "csv" => Self::Csv,
            "gltf" => Self::Gltf,
            "stl" => Self::Stl,
            _ => return None,
        })
    }

    /// The ending of the file the program writes.
    pub fn ending(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Text => "txt",
            Self::Csv => "csv",
            Self::Gltf => "gltf",
            Self::Stl => "stl",
        }
    }

    /// Every ending a cached result can have.
    pub const ENDINGS: [&str; 6] = ["pdf", "png", "txt", "csv", "gltf", "stl"];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    /// What the info card calls the kind.
    pub name: String,
    types: Vec<String>,
    /// Lower case, without the dot.
    extensions: Vec<String>,
    magic: Vec<u8>,
    /// The program and its arguments; `%i` is the input, `%o` the output.
    pub exec: Vec<String>,
    pub output: Output,
    pub seconds: u64,
    /// A person's own file that may show a kind Previewer shows itself.
    pub replaces: bool,
    /// From the person's own data folder.
    pub own: bool,
}

/// How a format came to take a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Type,
    ExtensionOrMagic,
}

impl Format {
    pub fn parse(text: &str, own: bool) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        if lines.next() != Some(GROUP) {
            return Err(format!("it does not start with {GROUP}"));
        }
        let keys: Vec<(&str, &str)> = lines
            .take_while(|l| !l.starts_with('['))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim(), v.trim()))
            .collect();
        let get = |key: &str| keys.iter().find(|(k, _)| *k == key).map_or("", |(_, v)| *v);
        if get("Version") != VERSION {
            return Err(format!("its Version is not {VERSION}"));
        }
        let list = |key: &str| -> Vec<String> {
            get(key)
                .split(';')
                .filter(|w| !w.is_empty())
                .map(str::to_ascii_lowercase)
                .collect()
        };
        let extensions = list("Extensions");
        if extensions
            .iter()
            .any(|e| !e.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        {
            return Err("an ending holds more than letters and digits".to_string());
        }
        let format = Self {
            name: get("Name").to_string(),
            types: list("MimeType"),
            extensions,
            magic: hex(get("Magic")).ok_or("Magic is not bytes in hex")?,
            exec: words(get("Exec")).ok_or("Exec has a quote that does not close")?,
            output: Output::parse(get("Output")).ok_or("Output is missing or unknown")?,
            seconds: match get("TimeLimit") {
                "" => DEFAULT_SECONDS,
                s => s
                    .parse::<u64>()
                    .map_err(|_| "TimeLimit is not a number")?
                    .clamp(1, MOST_SECONDS),
            },
            replaces: own && get("ReplacesBuiltIn") == "true",
            own,
        };
        if format.name.is_empty() {
            return Err("it has no Name".to_string());
        }
        if format.exec.is_empty() {
            return Err("it has no Exec".to_string());
        }
        if format.types.is_empty() && format.extensions.is_empty() && format.magic.is_empty() {
            return Err("it names no MimeType, Extensions or Magic".to_string());
        }
        Ok(format)
    }

    /// Whether this format takes a file of type `mime`, named `path`, which
    /// starts with `head`.
    fn matches(&self, mime: &str, path: &Path, head: &[u8]) -> Option<Match> {
        let ext = extension(path);
        if self.types.iter().any(|t| t == mime) {
            Some(Match::Type)
        } else if self.extensions.contains(&ext)
            || (!self.magic.is_empty() && head.starts_with(&self.magic))
        {
            Some(Match::ExtensionOrMagic)
        } else {
            None
        }
    }

    /// The name the program's input is given: programs go by the ending, and
    /// the file's own name stays out of their reach.
    pub fn inner_name(&self, path: &Path) -> String {
        let own = extension(path);
        let ext = match self.extensions.first() {
            Some(first) if !self.extensions.contains(&own) => Some(first),
            Some(_) => Some(&own),
            None => None,
        };
        ext.map_or_else(|| "document".to_string(), |e| format!("document.{e}"))
    }

    /// The command line for `input` and `output`.
    pub fn command(&self, input: &str, output: &str) -> Vec<String> {
        self.exec
            .iter()
            .map(|word| {
                // One pass, so a `%` in a path is left alone.
                let mut out = String::new();
                let mut chars = word.chars();
                while let Some(c) = chars.next() {
                    if c != '%' {
                        out.push(c);
                        continue;
                    }
                    match chars.next() {
                        Some('i') => out.push_str(input),
                        Some('o') => out.push_str(output),
                        Some('%') => out.push('%'),
                        Some(other) => out.extend(['%', other]),
                        None => out.push('%'),
                    }
                }
                out
            })
            .collect()
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| {
            let digit = |b: u8| (b as char).to_digit(16);
            Some((digit(pair[0])? * 16 + digit(pair[1])?) as u8)
        })
        .collect()
}

/// `line` split at spaces; double quotes hold a word together, and inside
/// them a backslash takes the next character as it is.
fn words(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().push(chars.next()?),
            c if c.is_whitespace() && !quoted => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    (!quoted).then_some(words)
}

/// The format files below `dirs`, the first folder being the person's own
/// when `own_first`. A file hides one of the same name in a later folder; a
/// broken one is logged once and passed over.
pub fn load(dirs: &[PathBuf], own_first: bool) -> Vec<Format> {
    let mut seen = BTreeSet::new();
    let mut formats = Vec::new();
    for (i, dir) in dirs.iter().enumerate() {
        let Ok(entries) = std::fs::read_dir(dir.join(FOLDER)) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        files.sort();
        for file in files {
            if file.extension().is_none_or(|e| e != ENDING) {
                continue;
            }
            let Some(name) = file.file_name().map(ToOwned::to_owned) else {
                continue;
            };
            if seen.contains(&name) {
                continue;
            }
            match read(&file, own_first && i == 0) {
                Ok(format) => {
                    seen.insert(name);
                    formats.push(format);
                }
                Err(reason) => log_broken(&file, &reason),
            }
        }
    }
    formats
}

fn read(file: &Path, own: bool) -> Result<Format, String> {
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return Err("it is not a small file".to_string());
    }
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    Format::parse(&text, own)
}

fn log_broken(file: &Path, reason: &str) {
    static LOGGED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if logged.insert(file.to_path_buf()) {
        say!(
            "cosmic-ext-previewer: {} format file {} skipped: {reason}",
            jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S%.3f"),
            file.display()
        );
    }
}

/// The first of `formats` for this file, by type before ending and first
/// bytes. `built_in` says whether Previewer itself shows the file, or the
/// type it is given: only a person's own file may take those over.
pub fn choose(
    formats: Vec<Format>,
    mime: &str,
    path: &Path,
    head: &[u8],
    built_in: impl Fn(Match) -> bool,
) -> Option<Format> {
    let mut by_bytes = None;
    for format in formats {
        match format.matches(mime, path, head) {
            Some(how) if !format.replaces && built_in(how) => {}
            Some(Match::Type) => return Some(format),
            Some(Match::ExtensionOrMagic) => {
                by_bytes.get_or_insert(format);
            }
            None => {}
        }
    }
    by_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A broken file must not take the previewer, or the good files beside
    /// it, down.
    #[test]
    fn a_broken_format_file_is_passed_over() {
        let dir = tempfile::tempdir().unwrap();
        let formats = dir.path().join(FOLDER);
        std::fs::create_dir_all(&formats).unwrap();
        for (name, bytes) in [
            ("a.format", &b"\xff\x00 not text"[..]),
            ("b.format", b"[Previewer Format]\nVersion=1\nExec=\"open"),
            (
                "c.format",
                b"[Previewer Format]\nVersion=1\nName=C\nExtensions=c3\nExec=x %i %o\nOutput=pdf\n",
            ),
        ] {
            std::fs::write(formats.join(name), bytes).unwrap();
        }
        let loaded = load(&[dir.path().to_path_buf()], false);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "C");
    }
}
