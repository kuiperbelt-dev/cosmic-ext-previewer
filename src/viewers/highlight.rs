// SPDX-License-Identifier: GPL-3.0-only

//! Syntax highlighting for source and config files. Only the head of a file
//! is highlighted so a huge or minified file opens at once; the rest stays
//! plain.

use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use two_face::re_exports::syntect::highlighting::{
    Color, HighlightIterator, HighlightState, Highlighter, Style, Theme,
};
use two_face::re_exports::syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use two_face::theme::EmbeddedThemeName;

/// Bytes of a file that get highlighted.
pub const MAX_BYTES: usize = 64 * 1024;
/// Lines of a file that get highlighted.
pub const MAX_LINES: usize = 2000;
/// A line longer than this (minified code) is left plain.
pub const MAX_LINE_BYTES: usize = 2000;

pub type Rgb = [u8; 3];

/// A stretch of text and the colors it takes in the dark and light themes;
/// `None` is the viewer's normal text color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub len: usize,
    pub dark: Option<Rgb>,
    pub light: Option<Rgb>,
}

/// Consecutive runs covering the first `covered` bytes of the content.
#[derive(Clone, Debug, Default)]
pub struct Highlighted {
    pub runs: Vec<Run>,
    pub covered: usize,
}

impl Highlighted {
    /// The runs as byte ranges with their color in the chosen theme.
    pub fn spans(&self, dark: bool) -> Vec<(Range<usize>, Option<Rgb>)> {
        let mut at = 0;
        self.runs
            .iter()
            .map(|r| {
                let range = at..at + r.len;
                at += r.len;
                (range, if dark { r.dark } else { r.light })
            })
            .collect()
    }
}

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

struct Themes {
    dark: Theme,
    light: Theme,
}

static THEMES: LazyLock<Themes> = LazyLock::new(|| {
    let set = two_face::theme::extra();
    Themes {
        dark: set.get(EmbeddedThemeName::OneHalfDark).clone(),
        light: set.get(EmbeddedThemeName::OneHalfLight).clone(),
    }
});

/// Wall-clock allowance for one file; a pathological grammar stops here with
/// whatever was colored so far.
const TIME_BUDGET: Duration = Duration::from_millis(400);

fn syntax_for(content: &str, path: &Path) -> Option<&'static SyntaxReference> {
    // The whole name first: `CMakeLists.txt` names a grammar that `.txt` hides.
    let by_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| SYNTAXES.find_syntax_by_extension(n))
        .or_else(|| {
            path.extension()
                .and_then(|e| e.to_str())
                .and_then(|e| SYNTAXES.find_syntax_by_extension(e))
        });
    by_name
        .or_else(|| SYNTAXES.find_syntax_by_first_line(content.lines().next().unwrap_or("")))
        .filter(|s| s.name != "Plain Text")
}

/// The window's backgrounds the colors are read on.
const DARK_PAPER: Rgb = [27, 27, 27];
const LIGHT_PAPER: Rgb = [215, 215, 215];
/// The least contrast text is read with.
const CONTRAST: f32 = 4.5;

/// How bright a color looks, 0 black to 1 white.
fn luminance(color: Rgb) -> f32 {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, moved toward black or white only as far as it takes to read it
/// on `paper`.
fn readable(color: Rgb, paper: Rgb) -> Rgb {
    let toward = if luminance(paper) > 0.18 { 0.0 } else { 255.0 };
    (0..=20)
        .map(|step| {
            let t = step as f32 / 20.0;
            color.map(|c| (f32::from(c) + (toward - f32::from(c)) * t).round() as u8)
        })
        .find(|c| contrast(*c, paper) >= CONTRAST)
        .unwrap_or(color)
}

/// The color a style asks for, or `None` when it is the theme's own text
/// color (the viewer's normal color then follows the desktop theme).
fn color_of(style: Style, default: Color, paper: Rgb) -> Option<Rgb> {
    let c = style.foreground;
    (c != default).then(|| readable([c.r, c.g, c.b], paper))
}

fn push_run(runs: &mut Vec<Run>, run: Run) {
    if run.len == 0 {
        return;
    }
    match runs.last_mut() {
        Some(last) if last.dark == run.dark && last.light == run.light => last.len += run.len,
        _ => runs.push(run),
    }
}

/// Highlight the head of `content` with the grammar the file name or first
/// line selects; `None` for plain text and unknown file types.
pub fn highlight(content: &str, path: &Path) -> Option<Highlighted> {
    highlight_within(content, path, TIME_BUDGET)
}

/// [`highlight`] with an explicit time allowance.
pub fn highlight_within(content: &str, path: &Path, budget: Duration) -> Option<Highlighted> {
    if content.is_empty() {
        return None;
    }
    let syntax = syntax_for(content, path)?;
    let themes = &*THEMES;
    let dark_hl = Highlighter::new(&themes.dark);
    let light_hl = Highlighter::new(&themes.light);
    let dark_default = themes.dark.settings.foreground.unwrap_or(Color::WHITE);
    let light_default = themes.light.settings.foreground.unwrap_or(Color::BLACK);
    let mut parse = ParseState::new(syntax);
    let mut dark_state = HighlightState::new(&dark_hl, ScopeStack::new());
    let mut light_state = HighlightState::new(&light_hl, ScopeStack::new());
    let deadline = Instant::now() + budget;
    let mut out = Highlighted::default();
    let mut colored = 0usize;
    for line in content.split_inclusive('\n').take(MAX_LINES) {
        if Instant::now() > deadline {
            break;
        }
        if line.len() > MAX_LINE_BYTES {
            push_run(
                &mut out.runs,
                Run {
                    len: line.len(),
                    dark: None,
                    light: None,
                },
            );
            out.covered += line.len();
            continue;
        }
        if colored + line.len() > MAX_BYTES {
            break;
        }
        colored += line.len();
        let Ok(ops) = parse.parse_line(line, &SYNTAXES) else {
            break;
        };
        let dark: Vec<_> = HighlightIterator::new(&mut dark_state, &ops, line, &dark_hl).collect();
        let light: Vec<_> =
            HighlightIterator::new(&mut light_state, &ops, line, &light_hl).collect();
        // Both iterators split at the same scope boundaries.
        for ((ds, text), (ls, _)) in dark.into_iter().zip(light) {
            push_run(
                &mut out.runs,
                Run {
                    len: text.len(),
                    dark: color_of(ds, dark_default, DARK_PAPER),
                    light: color_of(ls, light_default, LIGHT_PAPER),
                },
            );
        }
        out.covered += line.len();
    }
    (out.covered > 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generous allowance so a loaded machine never changes what is covered.
    fn hl(content: &str, name: &str) -> Option<Highlighted> {
        highlight_within(content, Path::new(name), Duration::from_secs(60))
    }

    #[test]
    fn highlighting_stops_when_the_time_allowance_is_spent() {
        let src = "let a = 1;\n".repeat(1000);
        assert!(highlight_within(&src, Path::new("a.js"), Duration::ZERO).is_none());
    }

    #[test]
    fn runs_tile_the_covered_prefix_on_char_boundaries() {
        let src = "fn é() { \"ünïcode ✓\" }\n";
        let h = hl(src, "a.rs").unwrap();
        assert_eq!(h.covered, src.len());
        let mut at = 0;
        for (range, _) in h.spans(true) {
            assert_eq!(range.start, at);
            assert!(src.is_char_boundary(range.end));
            at = range.end;
        }
        assert_eq!(at, h.covered);
    }

    #[test]
    fn only_the_first_bytes_are_highlighted() {
        let line = format!("let s = \"{}\";\n", "x".repeat(90));
        let src = line.repeat(1000);
        let h = hl(&src, "a.js").unwrap();
        assert!(h.covered <= MAX_BYTES);
        assert!(h.covered > MAX_BYTES - 2 * line.len());
        assert!(src[..h.covered].ends_with('\n'));
    }

    #[test]
    fn a_minified_line_is_left_plain_and_does_not_stall() {
        let src = format!("var a=0;{}\nvar b=1;\n", "a=a+1;".repeat(20_000));
        let started = std::time::Instant::now();
        let h = hl(&src, "min.js").unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        // The giant line is one plain run; the line after it is colored.
        let spans = h.spans(true);
        let long_end = src.find('\n').unwrap() + 1;
        assert!(
            spans
                .iter()
                .filter(|(r, _)| r.end <= long_end)
                .all(|s| s.1.is_none())
        );
        assert!(
            spans
                .iter()
                .any(|(r, c)| r.start >= long_end && c.is_some())
        );
    }
}
