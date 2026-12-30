// SPDX-License-Identifier: GPL-3.0-only

//! The bar under a video or a sound: play, the position and mute.

use crate::app::Message;
use crate::fl;
use crate::page_bar::{button, button_size, height};
use crate::viewers::media::{self, PlayState};
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};

pub fn view(player: &media::Player, muted: bool) -> Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let play = if player.state == PlayState::Playing {
        button(
            "media-playback-pause-symbolic",
            fl!("media-pause"),
            Some(Message::MediaToggle),
        )
    } else {
        button(
            "media-playback-start-symbolic",
            fl!("media-play"),
            Some(Message::MediaToggle),
        )
    };
    let mute = if muted {
        button(
            "audio-volume-muted-symbolic",
            fl!("media-unmute"),
            Some(Message::MediaMute),
        )
    } else {
        button(
            "audio-volume-high-symbolic",
            fl!("media-mute"),
            Some(Message::MediaMute),
        )
    };
    // Nothing to drag along until the length is known.
    let length = player.duration.map_or(0.0, |d| d.as_secs_f32());
    let position = player.position.as_secs_f32().min(length);
    let slider = widget::slider(0.0..=length, position, Message::MediaSeekTo)
        .step(0.1)
        // The bar takes a press as far around its line as a button does.
        .height(button_size())
        .width(Length::Fill);
    let row = widget::row::with_capacity(4)
        .push(play)
        .push(slider)
        .push(widget::text::body(media::transport_label(
            player.position,
            player.duration,
        )))
        .push(mute)
        .spacing(spacing.space_xs)
        .align_y(Alignment::Center);
    widget::container(row)
        .padding([0, spacing.space_xs])
        .center_y(Length::Fixed(height()))
        .into()
}
