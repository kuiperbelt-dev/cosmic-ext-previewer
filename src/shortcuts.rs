//! The preview window's keys: one table that key presses are looked up in and
//! the Keyboard shortcuts drawer is listed from.

#[cfg(feature = "media")]
use crate::fl;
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
    group: Section,
    /// Bindings sharing a label are listed as one row.
    label: Does,
    ctrl: bool,
    named: Option<Named>,
    /// Characters that trigger it; the first is the one listed.
    chars: &'static [&'static str],
    /// Physical keys that trigger it when no character matches, for layouts
    /// that type something else there.
    codes: &'static [Code],
    action: Action,
}

const fn named(group: Section, label: Does, key: Named, action: Action) -> Binding {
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
    group: Section,
    label: Does,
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
    group: Section,
    label: Does,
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

/// A listed group of keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Window,
    Folder,
    View,
    #[cfg(feature = "media")]
    Media,
}

impl Section {
    fn title(self) -> String {
        match self {
            Self::Window => fl!("group-window"),
            Self::Folder => fl!("group-folder"),
            Self::View => fl!("group-view"),
            #[cfg(feature = "media")]
            Self::Media => fl!("group-media"),
        }
    }
}

/// What a key does, as the list names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Close,
    Resize,
    OwnSize,
    FullScreen,
    Open,
    Copy,
    SelectAll,
    Shortcuts,
    Files,
    PageOrFiles,
    Zoom,
    Fit,
    ResetView,
    Wireframe,
    Markdown,
    Pages,
    #[cfg(feature = "media")]
    Play,
    #[cfg(feature = "media")]
    Seek,
}

impl Does {
    fn words(self) -> String {
        match self {
            Self::Close => fl!("does-close"),
            Self::Resize => fl!("does-resize"),
            Self::OwnSize => fl!("does-own-size"),
            Self::FullScreen => fl!("does-full-screen"),
            Self::Open => fl!("does-open"),
            Self::Copy => fl!("does-copy"),
            Self::SelectAll => fl!("does-select-all"),
            Self::Shortcuts => fl!("keyboard-shortcuts"),
            Self::Files => fl!("does-files"),
            Self::PageOrFiles => fl!("does-page-or-files"),
            Self::Zoom => fl!("does-zoom"),
            Self::Fit => fl!("does-fit"),
            Self::ResetView => fl!("does-reset-view"),
            Self::Wireframe => fl!("does-wireframe"),
            Self::Markdown => fl!("does-markdown"),
            Self::Pages => fl!("does-pages"),
            #[cfg(feature = "media")]
            Self::Play => fl!("does-play"),
            #[cfg(feature = "media")]
            Self::Seek => fl!("does-seek"),
        }
    }
}

const BINDINGS: &[Binding] = &[
    // Space arrives as `Key::Unidentified` in this iced fork, so the physical
    // key counts as well as the character.
    Binding {
        codes: &[Code::Space],
        ..typed(Section::Window, Does::Close, &[" "], Action::Close)
    },
    named(Section::Window, Does::Close, Named::Escape, Action::Escape),
    with_ctrl(
        Section::Window,
        Does::Close,
        &["q"],
        &[Code::KeyQ],
        Action::Close,
    ),
    with_ctrl(
        Section::Window,
        Does::Resize,
        &["=", "+"],
        &[Code::Equal, Code::NumpadAdd],
        Action::Size(SizeKey::Grow),
    ),
    with_ctrl(
        Section::Window,
        Does::Resize,
        &["-"],
        &[Code::Minus, Code::NumpadSubtract],
        Action::Size(SizeKey::Shrink),
    ),
    with_ctrl(
        Section::Window,
        Does::OwnSize,
        &["0"],
        &[Code::Digit0, Code::Numpad0],
        Action::Size(SizeKey::Reset),
    ),
    named(
        Section::Window,
        Does::FullScreen,
        Named::F11,
        Action::FullScreen,
    ),
    with_ctrl(
        Section::Window,
        Does::Open,
        &["o"],
        &[Code::KeyO],
        Action::Open,
    ),
    with_ctrl(
        Section::Window,
        Does::Copy,
        &["c"],
        &[Code::KeyC],
        Action::Copy,
    ),
    with_ctrl(
        Section::Window,
        Does::SelectAll,
        &["a"],
        &[Code::KeyA],
        Action::SelectAll,
    ),
    with_ctrl(
        Section::Window,
        Does::Shortcuts,
        &["?", "/"],
        &[Code::Slash],
        Action::Shortcuts,
    ),
    named(
        Section::Folder,
        Does::Files,
        Named::ArrowUp,
        Action::Navigate(-1),
    ),
    named(
        Section::Folder,
        Does::Files,
        Named::ArrowDown,
        Action::Navigate(1),
    ),
    named(
        Section::Folder,
        Does::PageOrFiles,
        Named::PageUp,
        Action::Page(-1),
    ),
    named(
        Section::Folder,
        Does::PageOrFiles,
        Named::PageDown,
        Action::Page(1),
    ),
    // `=` zooms in too, since `+` needs Shift.
    typed(Section::View, Does::Zoom, &["+", "="], Action::Viewer('+')),
    typed(Section::View, Does::Zoom, &["-"], Action::Viewer('-')),
    typed(Section::View, Does::Fit, &["f"], Action::Viewer('f')),
    typed(Section::View, Does::ResetView, &["r"], Action::Viewer('r')),
    typed(Section::View, Does::Wireframe, &["w"], Action::Viewer('w')),
    typed(Section::View, Does::Markdown, &["m"], Action::Viewer('m')),
    typed(Section::View, Does::Pages, &[","], Action::Viewer(',')),
    typed(Section::View, Does::Pages, &["."], Action::Viewer('.')),
    #[cfg(feature = "media")]
    typed(Section::Media, Does::Play, &["p"], Action::MediaToggle),
    #[cfg(feature = "media")]
    named(
        Section::Media,
        Does::Seek,
        Named::ArrowLeft,
        Action::MediaSeek(-SEEK_STEP_SECS),
    ),
    #[cfg(feature = "media")]
    named(
        Section::Media,
        Does::Seek,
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
        Some(Named::Escape) => fl!("key-escape"),
        Some(Named::F11) => "F11".to_string(),
        Some(Named::ArrowUp) => "↑".to_string(),
        Some(Named::ArrowDown) => "↓".to_string(),
        Some(Named::ArrowLeft) => "←".to_string(),
        Some(Named::ArrowRight) => "→".to_string(),
        Some(Named::PageUp) => fl!("key-page-up"),
        Some(Named::PageDown) => fl!("key-page-down"),
        _ => match b.chars.first() {
            Some(&" ") => fl!("key-space"),
            Some(&",") => fl!("key-comma"),
            Some(&".") => fl!("key-period"),
            // A letter reads as the key cap does.
            Some(c) => c.to_uppercase(),
            None => String::new(),
        },
    };
    if b.ctrl {
        fl!("key-with-ctrl", key = name)
    } else {
        name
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
pub type Group = (String, Vec<(String, String)>);

/// Every binding, grouped, in the table's order.
pub fn groups() -> Vec<Group> {
    let mut groups: Vec<(Section, Vec<(Does, String)>)> = Vec::new();
    for b in BINDINGS {
        if groups.last().is_none_or(|(section, _)| *section != b.group) {
            groups.push((b.group, Vec::new()));
        }
        let rows = &mut groups.last_mut().expect("just pushed").1;
        match rows.iter_mut().find(|(does, _)| *does == b.label) {
            Some((_, keys)) => {
                keys.push_str(", ");
                keys.push_str(&key_name(b));
            }
            None => rows.push((b.label, key_name(b))),
        }
    }
    groups
        .into_iter()
        .map(|(section, rows)| {
            let rows = rows.into_iter().map(|(does, keys)| (does.words(), keys));
            (section.title(), rows.collect())
        })
        .collect()
}
