// SPDX-License-Identifier: GPL-3.0-only

//! The window shown without a file, and the quick preview switch it shares
//! with the header bar's menu.

use crate::app::Message;
use crate::quick_switch::{Problem, Switch};
use cosmic::app::Task;
use cosmic::iced::alignment::Horizontal;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};
use cosmic_ext_parts::empty;
use std::path::PathBuf;

const URI_LIST: &str = "text/uri-list";
/// A start page with less height than this is laid out short.
const SHORT_PAGE: f32 = 260.0;

/// The file chooser, answered through the desktop portal.
pub fn choose_file() -> Task<Message> {
    cosmic::task::future(async {
        use cosmic::dialog::file_chooser;
        let picked = file_chooser::open::Dialog::new()
            .title("Open a file")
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

/// The local files a dropped `text/uri-list` names.
fn dropped_paths(data: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(data)
        .lines()
        .filter_map(|line| crate::dbus::uri_to_path(line.trim()))
        .collect()
}

/// What the page says and offers.
struct Words {
    title: &'static str,
    line: Option<String>,
    buttons: Vec<(String, Message)>,
}

/// `switch`: `None` where there is no quick preview, else its key, if on.
fn words(switch: Option<Option<&str>>) -> Words {
    let open = ("Open a file…".to_owned(), Message::OpenDialog);
    let title = "Preview files from COSMIC Files";
    match switch {
        None => Words {
            title: "No file open",
            line: Some("Drop a file here".to_owned()),
            buttons: vec![open],
        },
        Some(None) => Words {
            title,
            line: Some(
                "Select a file there and press Alt+Space for a quick look. \
                 Press it again and the preview is gone."
                    .to_owned(),
            ),
            buttons: vec![
                ("Turn on Alt+Space".to_owned(), Message::QuickSwitch(true)),
                open,
            ],
        },
        Some(Some(key)) => Words {
            title,
            line: Some(format!(
                "Select a file there and press {key} for a quick look. \
                 Press it again and the preview is gone."
            )),
            buttons: vec![open],
        },
    }
}

pub fn view<'a>(switch: Option<&'a Switch>) -> Element<'a, Message> {
    let page = widget::responsive(move |size| page(switch, size.height < SHORT_PAGE));
    widget::dnd_destination(page, vec![URI_LIST.into()])
        .on_finish(|_, data, _, _, _| Message::OpenPaths(dropped_paths(&data)))
        .into()
}

/// A short window has only the title and the buttons, so these stay in view.
fn page<'a>(switch: Option<&'a Switch>, short: bool) -> Element<'a, Message> {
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
        .push(widget::text::body(format!("{key} in Files")).width(Length::Fill))
        .push(widget::toggler(switch.key.is_some()).on_toggle(Message::QuickSwitch))
        .align_y(Alignment::Center)
        .spacing(spacing.space_xs);
    let mut column = widget::column::with_capacity(3)
        .push(row)
        .push(widget::text::caption("Previews the file selected there"))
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
            column = column.push(widget::text::body(format!("{key} is used by {by}")));
            if others.is_empty() {
                column = column.push(widget::text::body("Change it in COSMIC Settings."));
            }
            for other in others {
                column = column.push(
                    widget::button::standard(format!("Use {other}"))
                        .on_press(Message::QuickKey(other.clone())),
                );
            }
        }
        Problem::Failed(why) => column = column.push(widget::text::body(why.clone())),
    }
    column.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_uri_list_gives_the_local_files() {
        let data = b"# c\r\nfile:///home/a/My%20pic.png\r\nhttps://example.org/x\r\n";
        assert_eq!(
            dropped_paths(data),
            vec![PathBuf::from("/home/a/My pic.png")]
        );
    }
}
