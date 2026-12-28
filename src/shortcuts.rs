//! The preview window's keys: one table that key presses are looked up in and
//! the Keyboard shortcuts drawer is listed from.

#[cfg(feature = "media")]
use crate::viewers::media::SEEK_STEP_SECS;
use cosmic::iced::keyboard::key::{Code, Named, Physical};
use cosmic::iced::keyboard::{Key, Modifiers};

/// The user's window resize keys, pressed with Ctrl: `=` (or `+`) grows the
/// window, `-` shrinks it, `0` gives it back its fitted size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeKey {
    Grow,
    Shrink,
    Reset,
}

/// What a key press asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Close,
    Escape,
    FullScreen,
    /// Step this many files through the folder.
    Navigate(isize),
    /// Page Up (-1) or Page Down (1): a document turns its page, anything
    /// else steps five files.
    Page(isize),
    Size(SizeKey),
    /// A key whose meaning depends on the viewer showing.
    Viewer(char),
    #[cfg(feature = "media")]
    MediaToggle,
    #[cfg(feature = "media")]
    MediaSeek(i64),
    Shortcuts,
    /// The file chooser.
    Open,
    Copy,
    SelectAll,
}

struct Binding {
    group: &'static str,
    /// Bindings sharing a label are listed as one row.
    label: &'static str,
    ctrl: bool,
    named: Option<Named>,
    /// Characters that trigger it; the first is the one listed.
    chars: &'static [&'static str],
    /// Physical keys that trigger it when no character matches, for layouts
    /// that type something else there.
    codes: &'static [Code],
    action: Action,
}

const fn named(group: &'static str, label: &'static str, key: Named, action: Action) -> Binding {
    Binding {
        group,
        label,
        ctrl: false,
        named: Some(key),
        chars: &[],
        codes: &[],
        action,
    }
}

const fn typed(
    group: &'static str,
    label: &'static str,
    chars: &'static [&'static str],
    action: Action,
) -> Binding {
    Binding {
        group,
        label,
        ctrl: false,
        named: None,
        chars,
        codes: &[],
        action,
    }
}

const fn with_ctrl(
    group: &'static str,
    label: &'static str,
    chars: &'static [&'static str],
    codes: &'static [Code],
    action: Action,
) -> Binding {
    Binding {
        group,
        label,
        ctrl: true,
        named: None,
        chars,
        codes,
        action,
    }
}

const WINDOW: &str = "Window";
const FOLDER: &str = "Folder";
const VIEW: &str = "View";
#[cfg(feature = "media")]
const MEDIA: &str = "Audio and video";

const RESIZE: &str = "Make the window bigger or smaller";
const ZOOM: &str = "Zoom in or out";
const PAGE_KEYS: &str = "PDF page, or five files back or ahead";
const PAGES: &str = "Previous or next page, slide or sheet";

const BINDINGS: &[Binding] = &[
    // Space arrives as `Key::Unidentified` in this iced fork, so the physical
    // key counts as well as the character.
    Binding {
        codes: &[Code::Space],
        ..typed(WINDOW, "Close", &[" "], Action::Close)
    },
    named(WINDOW, "Close", Named::Escape, Action::Escape),
    with_ctrl(
        WINDOW,
        RESIZE,
        &["=", "+"],
        &[Code::Equal, Code::NumpadAdd],
        Action::Size(SizeKey::Grow),
    ),
    with_ctrl(
        WINDOW,
        RESIZE,
        &["-"],
        &[Code::Minus, Code::NumpadSubtract],
        Action::Size(SizeKey::Shrink),
    ),
    with_ctrl(
        WINDOW,
        "Back to the file's own size",
        &["0"],
        &[Code::Digit0, Code::Numpad0],
        Action::Size(SizeKey::Reset),
    ),
    named(WINDOW, "Fill the screen", Named::F11, Action::FullScreen),
    with_ctrl(WINDOW, "Open a file", &["o"], &[Code::KeyO], Action::Open),
    with_ctrl(WINDOW, "Copy", &["c"], &[Code::KeyC], Action::Copy),
    with_ctrl(
        WINDOW,
        "Select all text",
        &["a"],
        &[Code::KeyA],
        Action::SelectAll,
    ),
    with_ctrl(
        WINDOW,
        "Keyboard shortcuts",
        &["?", "/"],
        &[Code::Slash],
        Action::Shortcuts,
    ),
    named(
        FOLDER,
        "Previous or next file",
        Named::ArrowUp,
        Action::Navigate(-1),
    ),
    named(
        FOLDER,
        "Previous or next file",
        Named::ArrowDown,
        Action::Navigate(1),
    ),
    named(FOLDER, PAGE_KEYS, Named::PageUp, Action::Page(-1)),
    named(FOLDER, PAGE_KEYS, Named::PageDown, Action::Page(1)),
    // `=` zooms in too, since `+` needs Shift.
    typed(VIEW, ZOOM, &["+", "="], Action::Viewer('+')),
    typed(VIEW, ZOOM, &["-"], Action::Viewer('-')),
    typed(
        VIEW,
        "Fit to window, or page to width",
        &["f"],
        Action::Viewer('f'),
    ),
    typed(VIEW, "Reset the view", &["r"], Action::Viewer('r')),
    typed(
        VIEW,
        "Model: wireframe on or off",
        &["w"],
        Action::Viewer('w'),
    ),
    typed(
        VIEW,
        "Markdown: formatted or plain text",
        &["m"],
        Action::Viewer('m'),
    ),
    typed(VIEW, PAGES, &[","], Action::Viewer(',')),
    typed(VIEW, PAGES, &["."], Action::Viewer('.')),
    #[cfg(feature = "media")]
    typed(MEDIA, "Play or pause", &["p"], Action::MediaToggle),
    #[cfg(feature = "media")]
    named(
        MEDIA,
        "Seek back or forward 5 s",
        Named::ArrowLeft,
        Action::MediaSeek(-SEEK_STEP_SECS),
    ),
    #[cfg(feature = "media")]
    named(
        MEDIA,
        "Seek back or forward 5 s",
        Named::ArrowRight,
        Action::MediaSeek(SEEK_STEP_SECS),
    ),
];

/// The action a key press is bound to.
pub fn lookup(key: Key<&str>, physical: Physical, modifiers: Modifiers) -> Option<Action> {
    let ctrl = modifiers.control() && !modifiers.alt() && !modifiers.logo();
    if !ctrl {
        // `+` arrives as Shift+`=` on QWERTY, so Shift alone is allowed for
        // character keys; every other key requires no modifiers at all.
        let shift_for_character = modifiers == Modifiers::SHIFT && matches!(key, Key::Character(_));
        if !modifiers.is_empty() && !shift_for_character {
            return None;
        }
    }
    let mut candidates = BINDINGS.iter().filter(|b| b.ctrl == ctrl);
    candidates
        .clone()
        .find(|b| match key {
            Key::Named(n) => b.named == Some(n),
            Key::Character(c) => b.chars.contains(&c),
            Key::Unidentified => false,
        })
        .or_else(|| {
            let Physical::Code(code) = physical else {
                return None;
            };
            candidates.find(|b| b.codes.contains(&code))
        })
        .map(|b| b.action)
}

fn key_name(b: &Binding) -> String {
    let name = match b.named {
        Some(Named::Escape) => "Esc",
        Some(Named::F11) => "F11",
        Some(Named::ArrowUp) => "↑",
        Some(Named::ArrowDown) => "↓",
        Some(Named::ArrowLeft) => "←",
        Some(Named::ArrowRight) => "→",
        Some(Named::PageUp) => "Page Up",
        Some(Named::PageDown) => "Page Down",
        _ => match b.chars.first() {
            Some(&" ") => "Space",
            Some(&",") => "Comma",
            Some(&".") => "Period",
            // A letter reads as the key cap does.
            Some(c) => return with_modifier(b.ctrl, &c.to_uppercase()),
            None => "",
        },
    };
    with_modifier(b.ctrl, name)
}

fn with_modifier(ctrl: bool, name: &str) -> String {
    if ctrl {
        format!("Ctrl+{name}")
    } else {
        name.to_string()
    }
}

/// The key a menu entry shows for `action`: the first one bound to it.
pub fn keys_of(action: Action) -> String {
    BINDINGS
        .iter()
        .find(|b| b.action == action)
        .map(key_name)
        .unwrap_or_default()
}

/// A listed group: its title and its rows of (what it does, keys).
pub type Group = (&'static str, Vec<(&'static str, String)>);

/// Every binding, grouped, in the table's order.
pub fn groups() -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for b in BINDINGS {
        if groups.last().is_none_or(|(title, _)| *title != b.group) {
            groups.push((b.group, Vec::new()));
        }
        let rows = &mut groups.last_mut().expect("just pushed").1;
        match rows.iter_mut().find(|(label, _)| *label == b.label) {
            Some((_, keys)) => {
                keys.push_str(", ");
                keys.push_str(&key_name(b));
            }
            None => rows.push((b.label, key_name(b))),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(rows: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        rows.iter().map(|(l, k)| (*l, k.to_string())).collect()
    }

    #[test]
    fn the_list_names_every_key() {
        let mut expected = vec![
            (
                "Window",
                rows(&[
                    ("Close", "Space, Esc"),
                    ("Make the window bigger or smaller", "Ctrl+=, Ctrl+-"),
                    ("Back to the file's own size", "Ctrl+0"),
                    ("Fill the screen", "F11"),
                    ("Open a file", "Ctrl+O"),
                    ("Copy", "Ctrl+C"),
                    ("Select all text", "Ctrl+A"),
                    ("Keyboard shortcuts", "Ctrl+?"),
                ]),
            ),
            (
                "Folder",
                rows(&[
                    ("Previous or next file", "↑, ↓"),
                    (
                        "PDF page, or five files back or ahead",
                        "Page Up, Page Down",
                    ),
                ]),
            ),
            (
                "View",
                rows(&[
                    ("Zoom in or out", "+, -"),
                    ("Fit to window, or page to width", "F"),
                    ("Reset the view", "R"),
                    ("Model: wireframe on or off", "W"),
                    ("Markdown: formatted or plain text", "M"),
                    ("Previous or next page, slide or sheet", "Comma, Period"),
                ]),
            ),
        ];
        if cfg!(feature = "media") {
            expected.push((
                "Audio and video",
                rows(&[("Play or pause", "P"), ("Seek back or forward 5 s", "←, →")]),
            ));
        }
        assert_eq!(groups(), expected);
    }

    #[test]
    fn a_menu_entry_shows_the_key_of_its_action() {
        assert_eq!(keys_of(Action::Open), "Ctrl+O");
        assert_eq!(keys_of(Action::Shortcuts), "Ctrl+?");
    }

    #[test]
    fn ctrl_question_mark_opens_the_list_with_or_without_the_shifted_character() {
        let both = Modifiers::CTRL | Modifiers::SHIFT;
        let slash = Physical::Code(Code::Slash);
        for key in ["?", "/"] {
            assert_eq!(
                lookup(Key::Character(key), slash, both),
                Some(Action::Shortcuts)
            );
        }
        assert_eq!(lookup(Key::Character("?"), slash, Modifiers::SHIFT), None);
    }
}
