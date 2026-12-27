// SPDX-License-Identifier: GPL-3.0-only

//! Turning a document's pages with the mouse: the bar under the page and
//! the wheel.

use crate::app::Message;
use cosmic::iced::mouse::ScrollDelta;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};

/// The bar's height, which the page above it does not have.
pub const HEIGHT: f32 = 40.0;
/// A touchpad's scroll that turns one page, in logical units.
const PIXELS_A_PAGE: f32 = 100.0;

/// The smallest a button's clickable area gets, and its icon.
const TARGET: u16 = 32;
const ICON: u16 = 16;

/// The padding around a button's icon: the desktop's, and never so little
/// that the button is under `TARGET`, as Compact density's would be.
fn padding(desktop: u16) -> u16 {
    desktop.max((TARGET - ICON) / 2)
}

/// A button in the bar under a document or a video. `None` grays it.
pub fn button(
    icon: &'static str,
    tip: &'static str,
    press: Option<Message>,
) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    widget::tooltip(
        widget::button::icon(widget::icon::from_name(icon).size(ICON))
            .padding(padding(spacing.space_xxs))
            .on_press_maybe(press),
        widget::text::body(tip),
        widget::tooltip::Position::Top,
    )
    .into()
}

/// The wheel's travel toward the next page.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel(f32);

impl Wheel {
    /// The pages `delta` turns: forward for a scroll down. A wheel's notch
    /// is one page; a touchpad's travel adds up to one.
    pub fn turn(&mut self, delta: ScrollDelta) -> i32 {
        let pages = match delta {
            ScrollDelta::Lines { y, .. } => -y,
            ScrollDelta::Pixels { y, .. } => -y / PIXELS_A_PAGE,
        };
        // Turning back starts afresh.
        if pages * self.0 < 0.0 {
            self.0 = 0.0;
        }
        self.0 += pages;
        let whole = self.0.trunc();
        self.0 -= whole;
        whole as i32
    }
}

/// `‹  Page 3 of 9  ›` for the zero-based `page`.
#[cfg(feature = "pdf")]
pub fn view(page: u32, pages: u32) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let turn = |delta: i32, there: bool| there.then_some(Message::PdfTurn(delta));
    let row = widget::row::with_capacity(3)
        .push(button(
            "go-previous-symbolic",
            "Previous page (Page Up)",
            turn(-1, page > 0),
        ))
        .push(widget::text::body(format!("Page {} of {pages}", page + 1)))
        .push(button(
            "go-next-symbolic",
            "Next page (Page Down)",
            turn(1, page + 1 < pages),
        ))
        .spacing(spacing.space_s)
        .align_y(Alignment::Center);
    widget::container(row)
        .center_x(Length::Fill)
        .center_y(Length::Fixed(HEIGHT))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_at_least_32_across_at_every_density() {
        // Compact, standard and spacious `space_xxs` around a 16 icon.
        for (desktop, across) in [(4, 32), (8, 32), (12, 40)] {
            assert_eq!(2 * padding(desktop) + ICON, across);
        }
    }

    #[test]
    fn a_notch_is_a_page_and_a_touchpad_adds_up() {
        let lines = |y| ScrollDelta::Lines { x: 0.0, y };
        let pixels = |y| ScrollDelta::Pixels { x: 0.0, y };
        let mut wheel = Wheel::default();
        assert_eq!(wheel.turn(lines(-1.0)), 1);
        assert_eq!(wheel.turn(lines(1.0)), -1);
        assert_eq!(wheel.turn(pixels(-60.0)), 0);
        assert_eq!(wheel.turn(pixels(-60.0)), 1);
        // What was left over does not count against going back.
        assert_eq!(wheel.turn(pixels(100.0)), -1);
    }
}
