use super::highlight::{self, Highlighted};
use super::markdown;
use super::text_view::LineColors;
use crate::registry::{Rank, Viewer};
use cosmic::iced::widget::text_editor;
use mime::Mime;
use std::io::{self, Read};
use std::path::Path;

pub const MAX_READ_BYTES: usize = 256 * 1024;
pub const MAX_FILE_BYTES: u64 = 8 * 1000 * 1000;

pub struct TextViewer;

/// Source and config extensions the MIME database files under
/// `application/*` or `octet-stream`, which would otherwise show an info
/// card.
const SOURCE_EXTENSIONS: &[&str] = &[
    "mjs", "cjs", "tsx", "m", "mm", "java", "kt", "kts", "swift", "go", "rb", "php", "pl", "pm",
    "sh", "bash", "zsh", "fish", "ps1", "bat", "sql", "graphql", "proto", "env", "lock", "gradle",
    "cmake", "make", "vue", "svelte", "jsonc", "json5", "rst", "tex", "diff", "patch", "fs",
    "dart", "ex", "exs", "erl", "hrl", "hs", "ml", "mli", "nix", "tf", "hcl", "r", "jl", "scala",
    "clj", "cljs", "elm", "zig", "nim", "gd", "glsl", "vert", "frag", "wgsl", "ron", "scad", "ino",
    "service", "desktop", "rules",
];

impl Viewer for TextViewer {
    fn id(&self) -> &'static str {
        "text"
    }
    fn supports(&self, mime: &Mime, path: &Path) -> Rank {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        if mime.type_() == mime::TEXT
            || matches!(
                mime.essence_str(),
                "application/json" | "application/xml" | "application/x-shellscript"
            )
            || extension
                .as_deref()
                .is_some_and(|e| SOURCE_EXTENSIONS.contains(&e))
        {
            Rank::Preferred
        } else {
            Rank::None
        }
    }
}

#[derive(Debug, Clone)]
pub struct State {
    pub content: String,
    pub truncated: bool,
    /// Colors for the head of a source or config file.
    pub highlight: Option<Highlighted>,
    /// A Markdown file's rendered blocks.
    pub markdown: Option<Vec<markdown::Item>>,
    /// Show the file's text even though a rendering exists.
    pub show_source: bool,
    /// Why the rendering is missing or replaced, shown above the text.
    pub note: Option<String>,
    /// The text as it is selected and copied from; never edited.
    pub editor: text_editor::Content,
    /// `highlight` by line, as the text on screen takes it.
    pub colors: LineColors,
}

impl State {
    pub fn new(content: String, truncated: bool, path: &Path) -> Self {
        let highlight = highlight::highlight(&content, path);
        let editor = text_editor::Content::with_text(&content);
        let colors = LineColors::new(&content, highlight.as_ref());
        let mut state = Self {
            editor,
            colors,
            content,
            truncated,
            highlight,
            markdown: None,
            show_source: false,
            note: None,
        };
        let is_markdown =
            markdown::MarkdownViewer.supports(&crate::filetype::detect(path), path) != Rank::None;
        if is_markdown {
            state.markdown = markdown::parse(&state.content);
            if state.markdown.is_none() {
                state.note = Some("Too deeply nested to render; showing the text.".into());
            }
        }
        state
    }

    /// Whether the rendered Markdown, not the text, is on screen.
    pub fn is_rendered(&self) -> bool {
        self.markdown.is_some() && !self.show_source
    }

    /// The text selected on screen, if any, else all of it.
    pub fn copyable(&self) -> String {
        self.editor
            .selection()
            .unwrap_or_else(|| self.content.clone())
    }

    /// A move or a selection in the text; an edit is ignored.
    pub fn act(&mut self, action: text_editor::Action) {
        if !action.is_edit() {
            self.editor.perform(action);
        }
    }

    /// Flip between rendered Markdown and its text. Returns whether there
    /// was anything to flip.
    pub fn toggle_source(&mut self) -> bool {
        if self.markdown.is_none() {
            return false;
        }
        self.show_source = !self.show_source;
        true
    }
}

#[derive(Debug)]
pub enum TextLoad {
    TooLarge,
    Loaded(String),
    NotText,
}

/// Lines `content` takes on screen `columns` wide: each line, wrapped.
pub fn screen_lines(content: &str, columns: u32) -> u32 {
    let columns = columns.max(1) as usize;
    content
        .lines()
        .map(|line| line.chars().count().div_ceil(columns).max(1) as u32)
        .fold(0u32, u32::saturating_add)
}

/// Whether the file is longer than what `load` reads.
pub fn exceeds_read_cap(path: &Path) -> bool {
    path.metadata()
        .map(|m| m.len() as usize > MAX_READ_BYTES)
        .unwrap_or(false)
}

/// The text in `bytes`, whichever common encoding it was saved in; empty when they are not text.
/// `cut`: the file goes on after `bytes`, which may end in the middle of a character.
fn decode(bytes: &[u8], cut: bool) -> String {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return encoding.decode(bytes).0.into_owned();
    }
    // Pieces of UTF-8, and between them the bytes that are not.
    let (mut accented, mut broken, mut last_cut) = (0usize, 0usize, 0usize);
    let mut chunks = bytes.utf8_chunks().peekable();
    while let Some(chunk) = chunks.next() {
        accented += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        let invalid = chunk.invalid();
        let cut_off = cut
            && chunks.peek().is_none()
            && std::str::from_utf8(invalid).is_err_and(|e| e.error_len().is_none());
        if cut_off {
            last_cut = invalid.len();
        } else if !invalid.is_empty() {
            broken += 1;
        }
    }
    if broken == 0 {
        // A file cut at the read limit loses the part of a character it ends in.
        return String::from_utf8_lossy(&bytes[..bytes.len() - last_cut]).into_owned();
    }
    if bytes.contains(&0) {
        return String::new();
    }
    // A few bad bytes among UTF-8 accents are damage; otherwise it is an older Windows file.
    if accented > broken {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
    }
}

pub fn load(path: &Path) -> io::Result<TextLoad> {
    let file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > MAX_FILE_BYTES {
        return Ok(TextLoad::TooLarge);
    }
    if size == 0 {
        return Ok(TextLoad::NotText);
    }
    let cap = size.min(MAX_READ_BYTES as u64) as usize;
    let mut buf = vec![0u8; cap];
    let mut take = file.take(cap as u64);
    take.read_exact(&mut buf)?;
    let text = decode(&buf, size > cap as u64);
    Ok(if text.is_empty() {
        TextLoad::NotText
    } else {
        TextLoad::Loaded(text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path named `name` in a fresh folder, deleted when the folder drops.
    fn tmp(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(name);
        (d, p)
    }

    fn state(name: &str, content: &str) -> State {
        State::new(content.to_string(), false, Path::new(name))
    }

    #[test]
    fn the_text_can_be_selected_and_copied_but_not_changed() {
        let mut s = state("a.txt", "one two\nthree\n");
        assert_eq!(s.copyable(), "one two\nthree\n", "nothing selected: all");
        s.act(text_editor::Action::Edit(text_editor::Edit::Insert('x')));
        s.act(text_editor::Action::SelectLine);
        assert_eq!(s.copyable(), "one two");
        s.act(text_editor::Action::SelectAll);
        assert_eq!(s.copyable().trim_end(), "one two\nthree");
    }

    #[test]
    fn source_files_are_highlighted_and_plain_text_is_not() {
        assert!(state("a.rs", "fn main() {}\n").highlight.is_some());
        assert!(state("a.txt", "fn main() {}\n").highlight.is_none());
    }

    #[test]
    fn markdown_opens_rendered_and_toggles_to_highlighted_source() {
        let mut s = state("README.md", "# Title\n\ntext\n");
        assert!(s.is_rendered());
        assert!(s.highlight.is_some(), "the source view is highlighted too");
        assert!(s.toggle_source());
        assert!(!s.is_rendered());
        assert!(s.toggle_source());
        assert!(s.is_rendered());
    }

    #[test]
    fn toggling_a_non_markdown_file_does_nothing() {
        let mut s = state("a.rs", "fn main() {}\n");
        assert!(!s.toggle_source());
        assert!(!s.is_rendered());
        assert!(!s.show_source);
    }

    #[test]
    fn markdown_too_deeply_nested_shows_its_text_with_a_note() {
        let s = state("evil.md", &">".repeat(5000));
        assert!(s.markdown.is_none());
        assert!(!s.is_rendered());
        assert!(s.note.is_some());
    }

    #[test]
    fn the_viewer_claims_source_extensions_that_mime_guess_leaves_binary() {
        for f in [
            "a.go", "a.sh", "a.java", "a.kt", "a.rb", "a.sql", "a.cmake", "a.tf", "a.rs", "a.toml",
        ] {
            let p = Path::new(f);
            let mime = crate::filetype::detect(p);
            assert_eq!(TextViewer.supports(&mime, p), Rank::Preferred, "{f}");
        }
        for f in ["a.png", "a.pdf", "a.bin", "a.mp4"] {
            let p = Path::new(f);
            let mime = crate::filetype::detect(p);
            assert_eq!(TextViewer.supports(&mime, p), Rank::None, "{f}");
        }
    }

    #[test]
    fn small_utf8_loads() {
        let (_dir, p) = tmp("a.txt");
        std::fs::write(&p, "hello").unwrap();
        assert!(matches!(load(&p), Ok(TextLoad::Loaded(s)) if s == "hello"));
    }

    #[test]
    fn empty_file_is_not_text() {
        let (_dir, p) = tmp("empty.txt");
        std::fs::write(&p, "").unwrap();
        assert!(matches!(load(&p), Ok(TextLoad::NotText)));
    }

    fn loaded(bytes: &[u8]) -> Option<String> {
        let (_dir, p) = tmp("a.txt");
        std::fs::write(&p, bytes).unwrap();
        match load(&p).unwrap() {
            TextLoad::Loaded(s) => Some(s),
            _ => None,
        }
    }

    #[test]
    fn a_text_from_windows_is_shown_to_its_end() {
        assert_eq!(
            loaded(b"The caf\xe9 costs 5 \x80.\r\nCancel the order.\r\n").as_deref(),
            Some("The café costs 5 €.\r\nCancel the order.\r\n")
        );
        assert_eq!(loaded(b"un caf\xe9").as_deref(), Some("un café"));
    }

    #[test]
    fn utf16_with_its_mark_is_text() {
        let le: Vec<u8> = "\u{feff}café\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let be: Vec<u8> = "\u{feff}café\n"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(loaded(&le).as_deref(), Some("café\n"));
        assert_eq!(loaded(&be).as_deref(), Some("café\n"));
    }

    #[test]
    fn a_damaged_utf8_file_keeps_its_accents() {
        assert_eq!(
            loaded(
                "é ü ñ"
                    .as_bytes()
                    .iter()
                    .copied()
                    .chain(*b"\xff end")
                    .collect::<Vec<_>>()
                    .as_slice()
            )
            .as_deref(),
            Some("é ü ñ\u{fffd} end")
        );
    }

    #[test]
    fn a_character_cut_at_the_read_limit_is_dropped() {
        assert_eq!(decode(b"na\xc3\xafve caf\xc3", true), "naïve caf");
    }

    #[test]
    fn bytes_that_are_no_text_are_not_shown_as_text() {
        assert_eq!(loaded(b"\x7fELF\x02\x01\0\0\xff\xfe"), None);
    }

    #[test]
    fn oversize_file_rejected() {
        let (_dir, p) = tmp("big.txt");
        let big = vec![b'a'; 8 * 1000 * 1000 + 1];
        std::fs::write(&p, &big).unwrap();
        assert!(matches!(load(&p), Ok(TextLoad::TooLarge)));
    }

    #[test]
    fn read_cap_respected() {
        let (_dir, p) = tmp("cap.txt");
        std::fs::write(&p, vec![b'x'; 300 * 1024]).unwrap();
        match load(&p) {
            Ok(TextLoad::Loaded(s)) => assert_eq!(s.len(), MAX_READ_BYTES),
            other => panic!("expected Loaded, got {other:?}"),
        }
    }
}
