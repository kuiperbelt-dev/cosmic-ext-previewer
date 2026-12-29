//! The header bar's menu and the two pages it opens in the drawer:
//! the keyboard shortcuts and About.

use crate::actions::App;
use crate::app::Message;
use crate::quick_switch::Switch;
use crate::shortcuts::{self, Action};
use crate::window_fit::measure;
use cosmic::Element;
use cosmic::iced::Length;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar};
use cosmic::iced::widget::text::Wrapping;
use cosmic::widget::{self, about::About, settings};
use cosmic_ext_parts::feedback::feedback_link;

pub const NAME: &str = "Previewer";
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const MENU_WIDTH: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    Shortcuts,
    About,
}

impl Drawer {
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Shortcuts => Some("Keyboard shortcuts"),
            // The page shows the app's name itself.
            Self::About => None,
        }
    }
}

pub fn about() -> About {
    About::default()
        .name(NAME)
        .icon(widget::icon::from_name(crate::APP_ID))
        .version(env!("CARGO_PKG_VERSION"))
        .author("Preston Brown")
        .comments("Quick file previews for the COSMIC™ desktop")
        .license("GPL-3.0-only")
        .license_url("https://spdx.org/licenses/GPL-3.0-only")
        .links([
            ("Source code", REPOSITORY.to_owned()),
            (
                "Send feedback",
                feedback_link("previewer", env!("CARGO_PKG_VERSION")),
            ),
        ])
}

/// What the menus offer for the file on show.
#[derive(Clone, Copy, Debug)]
pub struct FileMenu<'a> {
    /// There is a file.
    pub there: bool,
    /// The apps that open it, the default one first.
    pub apps: &'a [App],
    /// The menu lists `apps` to choose from.
    pub choosing: bool,
    pub can_copy: bool,
}

/// A menu entry; without a message it is gray.
fn item(label: String, key: Option<Action>, message: Option<Message>) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    // A row is at least as high as the desktop's buttons.
    let around = spacing
        .space_l
        .saturating_sub(measure::BODY_LINE_HEIGHT as u16)
        .div_ceil(2)
        .max(spacing.space_xxs);
    let mut entry = widget::row::with_capacity(2)
        .spacing(spacing.space_xs)
        .push(widget::text::body(label).width(Length::Fill));
    if let Some(keys) = key.map(shortcuts::keys_of) {
        entry = entry.push(widget::text::body(keys));
    }
    widget::button::custom(entry)
        .class(cosmic::theme::Button::MenuItem)
        .width(Length::Fill)
        .padding([around, spacing.space_s])
        .on_press_maybe(message)
        .into()
}

/// The entries that act on the file, or the apps to choose from.
fn file_items(file: FileMenu<'_>) -> Vec<Element<'static, Message>> {
    if file.choosing {
        return file
            .apps
            .iter()
            .enumerate()
            .map(|(at, app)| item(app.name.clone(), None, Some(Message::OpenIn(at))))
            .collect();
    }
    let default = file.apps.first();
    let open = default.map_or_else(
        || "Open in app".to_owned(),
        |app| format!("Open in {}", app.name),
    );
    vec![
        item(open, None, default.map(|_| Message::OpenIn(0))),
        item(
            "Open with…".to_owned(),
            None,
            default.map(|_| Message::ChooseApp),
        ),
        item(
            "Show in Files".to_owned(),
            None,
            file.there.then_some(Message::ShowInFiles),
        ),
        item(
            "Copy".to_owned(),
            Some(Action::Copy),
            file.can_copy.then_some(Message::Copy),
        ),
    ]
}

fn menu_box(items: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let menu = widget::column::with_children(items)
        .padding([spacing.space_xxs, 0])
        .spacing(spacing.space_xxxs)
        .width(Length::Fixed(MENU_WIDTH));
    // In a window shorter than the menu, the entries scroll.
    // The bar is thin enough for an entry's padding, so it covers no key names.
    let menu = widget::scrollable(menu)
        .direction(Direction::Vertical(
            Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Shrink);
    let menu = widget::container(menu).class(cosmic::theme::Container::Dropdown);
    // A press nothing in the menu takes would count as one outside it and
    // close it. A switch takes only the release.
    widget::mouse_area(menu).on_press(Message::None).into()
}

/// The menu of a right press on the file.
pub fn context_menu(file: FileMenu<'_>) -> Element<'static, Message> {
    menu_box(file_items(file))
}

/// The header bar's button and, while open, the menu under it. `open_file`
/// lists Open…; `switch` is the quick preview switch, where there is one.
pub fn menu_button(
    open: bool,
    open_file: bool,
    switch: Option<&Switch>,
    file: FileMenu<'_>,
) -> Element<'static, Message> {
    let button = widget::button::icon(widget::icon::from_name("view-more-symbolic"))
        // The header is 32 high inside at every density: more padding cuts the icon.
        .padding(cosmic::theme::spacing().space_xxs.min(8))
        .on_press(Message::ToggleMenu);
    let popover = widget::popover(button);
    if !open {
        return popover.into();
    }
    let mut items = file_items(file);
    if !file.choosing {
        items.push(widget::divider::horizontal::light().into());
        if open_file {
            let key = Some(Action::Open);
            items.push(item("Open…".to_owned(), key, Some(Message::OpenDialog)));
        }
        if let Some(switch) = switch {
            items.push(crate::start::menu_switch(switch));
        }
        if open_file || switch.is_some() {
            items.push(widget::divider::horizontal::light().into());
        }
        items.extend([
            item(
                "Keyboard shortcuts…".to_owned(),
                Some(Action::Shortcuts),
                Some(Message::ToggleDrawer(Drawer::Shortcuts)),
            ),
            widget::divider::horizontal::light().into(),
            item(
                format!("About {NAME}…"),
                None,
                Some(Message::ToggleDrawer(Drawer::About)),
            ),
        ]);
    }
    popover
        .popup(menu_box(items))
        .position(widget::popover::Position::Bottom)
        .on_close(Message::CloseMenu)
        .into()
}

/// What the drawer shows for `page`.
pub fn page(page: Drawer, about: &About) -> Element<'_, Message> {
    match page {
        Drawer::About => widget::about(about, |url| Message::OpenUrl(url.to_owned())),
        Drawer::Shortcuts => {
            let sections = shortcuts::groups().into_iter().map(|(title, rows)| {
                let mut section = settings::section().title(title);
                for (label, keys) in rows {
                    // The keys keep their width and the label wraps, so a
                    // narrow drawer cuts neither off.
                    section = section.add(settings::item_row(vec![
                        widget::text::body(label)
                            .wrapping(Wrapping::Word)
                            .width(Length::Fill)
                            .into(),
                        widget::text::body(keys).wrapping(Wrapping::None).into(),
                    ]));
                }
                section.into()
            });
            settings::view_column(sections.collect()).into()
        }
    }
}
