// SPDX-License-Identifier: GPL-3.0-only

//! A file's text on screen: colored monospace when a highlighter covered it,
//! plain body text otherwise. It can be selected, not edited.

use super::highlight::{Highlighted, Rgb};
use super::text::State;
use crate::window_fit::measure::{BODY_LINE_HEIGHT, BODY_SIZE};
use cosmic::iced::advanced::text::highlighter::{Format, Highlighter};
use cosmic::iced::widget::text::{LineHeight, Wrapping};
use cosmic::iced::widget::text_editor::{self, TextEditor};
use cosmic::iced::{Background, Border, Color, Length, Padding};
use std::ops::Range;
use std::sync::Arc;

/// The text's widget, to give it the keyboard.
pub const ID: &str = "file-text";

/// A line's colored stretches: their bytes in the line, and their color in
/// the dark and the light theme.
type Line = Vec<(Range<usize>, Option<Rgb>, Option<Rgb>)>;

#[derive(Clone, Debug)]
pub struct LineColors(Arc<Vec<Line>>);

impl LineColors {
    pub fn new(content: &str, highlight: Option<&Highlighted>) -> Self {
        let Some(highlight) = highlight else {
            return Self(Arc::default());
        };
        let mut runs = highlight
            .spans(true)
            .into_iter()
            .zip(highlight.spans(false));
        let mut run = runs.next();
        let mut start = 0;
        let lines = content
            .split_inclusive('\n')
            .map(|text| {
                let end = start + text.len();
                let shown = start + text.trim_end_matches(['\r', '\n']).len();
                let mut line = Line::new();
                while let Some(((range, dark), (_, light))) = &run {
                    let from = range.start.max(start);
                    let to = range.end.min(shown);
                    if from < to && (dark.is_some() || light.is_some()) {
                        line.push((from - start..to - start, *dark, *light));
                    }
                    // A run that goes on belongs to the next line too.
                    if range.end > end {
                        break;
                    }
                    run = runs.next();
                }
                start = end;
                line
            })
            .collect();
        Self(Arc::new(lines))
    }
}

#[derive(Clone, Debug)]
struct Settings {
    colors: LineColors,
    dark: bool,
}

impl PartialEq for Settings {
    fn eq(&self, other: &Self) -> bool {
        self.dark == other.dark && Arc::ptr_eq(&self.colors.0, &other.colors.0)
    }
}

struct Colorer {
    settings: Settings,
    line: usize,
}

impl Highlighter for Colorer {
    type Settings = Settings;
    type Highlight = Rgb;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Rgb)>;

    fn new(settings: &Settings) -> Self {
        Self {
            settings: settings.clone(),
            line: 0,
        }
    }

    fn update(&mut self, settings: &Settings) {
        self.settings = settings.clone();
        self.line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.line = self.line.min(line);
    }

    fn highlight_line(&mut self, text: &str) -> Self::Iterator<'_> {
        let dark = self.settings.dark;
        let colored: Vec<_> = self
            .settings
            .colors
            .0
            .get(self.line)
            .into_iter()
            .flatten()
            .filter(|(range, ..)| text.get(range.clone()).is_some())
            .filter_map(|(range, d, l)| Some((range.clone(), if dark { (*d)? } else { (*l)? })))
            .collect();
        self.line += 1;
        colored.into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

/// `state`'s text. `on_action` gets what the pointer and the keys do in it.
pub fn view<'a, M: Clone + 'a>(
    state: &'a State,
    theme: &cosmic::Theme,
    on_action: impl Fn(text_editor::Action) -> M + 'a,
) -> cosmic::Element<'a, M> {
    let settings = Settings {
        colors: state.colors.clone(),
        dark: theme.cosmic().is_dark,
    };
    let mut editor = TextEditor::new(&state.editor)
        .id(cosmic::widget::Id::new(ID))
        .on_action(on_action)
        .padding(Padding::ZERO)
        .height(Length::Shrink)
        .size(BODY_SIZE)
        .wrapping(Wrapping::WordOrGlyph)
        .style(|theme: &cosmic::Theme, _| {
            let cosmic = theme.cosmic();
            let text = Color::from(cosmic.background(false).on);
            let mut selection = Color::from(cosmic.accent.base);
            selection.a = 0.4;
            text_editor::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                placeholder: text,
                value: text,
                selection,
            }
        });
    editor = if state.highlight.is_some() {
        editor.font(cosmic::font::mono())
    } else {
        editor
            .font(cosmic::font::default())
            .line_height(LineHeight::Absolute(BODY_LINE_HEIGHT.into()))
    };
    editor
        .highlight_with::<Colorer>(settings, |color, _| Format {
            color: Some(Color::from_rgb8(color[0], color[1], color[2])),
            font: None,
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewers::highlight::Run;

    #[test]
    fn colors_are_cut_at_the_ends_of_lines() {
        let red = Some([200, 0, 0]);
        let run = |len, color| Run {
            len,
            dark: color,
            light: color,
        };
        // "ab\ncdef": plain "a", colored "b\ncd", plain "ef".
        let highlight = Highlighted {
            runs: vec![run(1, None), run(4, red), run(2, None)],
            covered: 7,
        };
        let lines = LineColors::new("ab\ncdef", Some(&highlight));
        assert_eq!(
            *lines.0,
            vec![vec![(1..2, red, red)], vec![(0..2, red, red)]]
        );
    }
}
