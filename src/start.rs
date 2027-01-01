// SPDX-License-Identifier: GPL-3.0-only

//! The window shown without a file, and the quick preview switch it shares
//! with the header bar's menu.

use crate::app::Message;
use crate::fl;
use crate::quick_switch::{Problem, Switch};
use cosmic::app::Task;
use cosmic::iced::alignment::Horizontal;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};
use cosmic_ext_parts::empty;
use cosmic_ext_parts::transfer::{self, Given, Wants};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// A start page with less height than this is laid out short.
const SHORT_PAGE: f32 = 260.0;

/// The file chooser, answered through the desktop portal.
pub fn choose_file() -> Task<Message> {
    cosmic::task::future(async {
        use cosmic::dialog::file_chooser;
        let picked = file_chooser::open::Dialog::new()
            .title(fl!("choose-file-title"))
            .open_file()
            .await;
        match picked {
            Ok(response) => Message::OpenPaths(response.url().to_file_path().into_iter().collect()),
            Err(file_chooser::Error::Cancelled) => Message::None,
            Err(_) => {
                cosmic_ext_log::error!("file-chooser-failed", "The file chooser did not open");
                Message::None
            }
        }
    })
}

/// Where pictures and documents that arrive as contents are written, one folder
/// for each running program.
fn drop_root() -> Option<PathBuf> {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(runtime) => Some(PathBuf::from(runtime).join("cosmic-ext-previewer-dropped")),
        None => Some(crate::cache_dir()?.join("dropped")),
    }
}

/// Removes what programs that have ended got by drop.
pub fn clear_dropped() {
    let Some(entries) = drop_root().and_then(|root| std::fs::read_dir(root).ok()) else {
        return;
    };
    for entry in entries.flatten() {
        if !Path::new("/proc").join(entry.file_name()).exists() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The files to open for a drop. `None`: it holds nothing that can be shown.
pub fn dropped_paths(given: Given) -> Option<Vec<PathBuf>> {
    match given {
        Given::Files(paths) => Some(paths),
        Given::File { stem, ext, bytes } => {
            let folder = drop_root()?.join(std::process::id().to_string());
            let written = std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&folder)
                .and_then(|()| transfer::save(&folder, stem.as_deref(), ext, &bytes));
            match written {
                Ok(path) => Some(vec![path]),
                Err(_) => {
                    cosmic_ext_log::warning!(
                        "drop-not-written",
                        "What was dropped could not be written to a temporary file"
                    );
                    None
                }
            }
        }
        _ => None,
    }
}

/// What the page says and offers.
struct Words {
    title: String,
    line: Option<String>,
    buttons: Vec<(String, Message)>,
}

/// `switch`: `None` where there is no quick preview, else its key, if on.
fn words(switch: Option<Option<&str>>) -> Words {
    let open = (fl!("open-a-file"), Message::OpenDialog);
    let title = fl!("start-title");
    match switch {
        None => Words {
            title: fl!("start-empty"),
            line: Some(fl!("start-drop")),
            buttons: vec![open],
        },
        Some(None) => Words {
            title,
            line: Some(fl!("start-how", key = "Alt+Space")),
            buttons: vec![
                (
                    fl!("turn-on-key", key = "Alt+Space"),
                    Message::QuickSwitch(true),
                ),
                open,
            ],
        },
        Some(Some(key)) => Words {
            title,
            line: Some(fl!("start-how", key = key)),
            buttons: vec![open],
        },
    }
}

/// `unusable`: the last drop held nothing that can be shown.
pub fn view<'a>(switch: Option<&'a Switch>, unusable: bool) -> Element<'a, Message> {
    let page = widget::responsive(move |size| page(switch, unusable, size.height < SHORT_PAGE));
    transfer::area(page, Wants::new().files().pictures(), Message::Dropped)
}

/// A short window has only the title and the buttons, so these stay in view.
fn page<'a>(switch: Option<&'a Switch>, unusable: bool, short: bool) -> Element<'a, Message> {
    let spacing = cosmic::theme::spacing();
    let words = words(switch.map(|s| s.key.as_deref()));
    let top: Element<'a, Message> = if short {
        let buttons = words
            .buttons
            .into_iter()
            .enumerate()
            .map(|(at, (label, m))| {
                if at == 0 {
                    widget::button::suggested(label).on_press(m).into()
                } else {
                    widget::button::standard(label).on_press(m).into()
                }
            });
        let column = widget::column::with_capacity(2)
            .spacing(spacing.space_xs)
            .align_x(Horizontal::Center)
            .push(widget::text::heading(words.title).align_x(Horizontal::Center))
            .push(widget::flex_row(buttons.collect()).spacing(spacing.space_xs));
        widget::container(column)
            .center(Length::Fill)
            .padding(spacing.space_xxs)
            .into()
    } else {
        let mut page = empty::page("text-x-generic-symbolic", words.title).buttons(words.buttons);
        if let Some(line) = words.line {
            page = page.line(line);
        }
        page.view()
    };
    let mut column = widget::column::with_capacity(2)
        .push(top)
        .align_x(Horizontal::Center)
        .width(Length::Fill)
        .height(Length::Fill);
    if unusable {
        column = column.push(
            widget::container(widget::text::body(fl!("start-drop-unusable")))
                .center_x(Length::Fill)
                .padding(spacing.space_s),
        );
    }
    if let Some(problem) = switch.and_then(|s| s.problem.as_ref()) {
        column = column.push(
            widget::container(problem_view(problem))
                .center_x(Length::Fill)
                .padding(spacing.space_m),
        );
    }
    column.into()
}

/// The switch as a menu entry, with what kept it from turning under it.
pub fn menu_switch(switch: &Switch) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let key = switch.key.as_deref().unwrap_or("Alt+Space");
    let row = widget::row::with_capacity(2)
        .push(widget::text::body(fl!("key-in-files", key = key)).width(Length::Fill))
        .push(widget::toggler(switch.key.is_some()).on_toggle(Message::QuickSwitch))
        .align_y(Alignment::Center)
        .spacing(spacing.space_xs);
    let mut column = widget::column::with_capacity(3)
        .push(row)
        .push(widget::text::caption(fl!("switch-caption")))
        .spacing(spacing.space_xxs);
    if let Some(problem) = &switch.problem {
        column = column.push(problem_view(problem));
    }
    widget::container(column)
        .padding([spacing.space_xxxs, spacing.space_s])
        .into()
}

fn problem_view(problem: &Problem) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let mut column = widget::column::with_capacity(3).spacing(spacing.space_xxs);
    match problem {
        Problem::Taken { key, by, others } => {
            column = column.push(widget::text::body(fl!(
                "key-used-by",
                key = key.as_str(),
                by = by.as_str()
            )));
            if others.is_empty() {
                column = column.push(widget::text::body(fl!("change-in-settings")));
            }
            for other in others {
                column = column.push(
                    widget::button::standard(fl!("use-key", key = other.as_str()))
                        .on_press(Message::QuickKey(other.clone())),
                );
            }
        }
        Problem::Failed(why) => column = column.push(widget::text::body(why.clone())),
    }
    column.into()
}
