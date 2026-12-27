// SPDX-License-Identifier: GPL-3.0-only

//! A picture that the wheel zooms at the pointer, dragging moves and a
//! double click switches between whole and full size.

use crate::app::Message;
use crate::viewers::image::{Dimensions, Zoom};
use cosmic::iced::core::image::Renderer as _;
use cosmic::iced::core::layout::{self, Layout};
use cosmic::iced::core::mouse::{self, click};
use cosmic::iced::core::renderer::Renderer as _;
use cosmic::iced::core::widget::{Tree, tree};
use cosmic::iced::core::{
    Clipboard, Element, Event, Length, Point, Rectangle, Shell, Size, Vector, Widget, renderer,
};

/// One wheel notch or one press of `+`.
pub const STEP: f32 = 1.25;
/// A touchpad's scroll that zooms by one step, in logical units.
const PIXELS_A_STEP: f32 = 60.0;
const MAX_SCALE: f32 = 20.0;

/// The scale that shows the whole picture: never larger than it is.
pub fn fit_scale(picture: Dimensions, view: Size) -> f32 {
    (view.width / picture.width as f32)
        .min(view.height / picture.height as f32)
        .min(1.0)
}

/// Where the picture is drawn, from the view's top left corner.
pub fn placed(picture: Dimensions, view: Size, zoom: Zoom) -> Rectangle {
    let (scale, center) = match zoom {
        Zoom::Fit => (fit_scale(picture, view), (0.5, 0.5)),
        Zoom::At { scale, center } => (scale, center),
    };
    let (width, height) = (picture.width as f32 * scale, picture.height as f32 * scale);
    // Smaller than the view it is centered; larger, it leaves no gap.
    let along = |view: f32, size: f32, center: f32| {
        if size <= view {
            (view - size) / 2.0
        } else {
            (view / 2.0 - center * size).clamp(view - size, 0.0)
        }
    };
    Rectangle {
        x: along(view.width, width, center.0),
        y: along(view.height, height, center.1),
        width,
        height,
    }
}

/// The zoom that draws the picture `width` wide with its corner at `corner`,
/// as near as the view allows.
fn holding(picture: Dimensions, view: Size, scale: f32, corner: Point) -> Zoom {
    let (width, height) = (picture.width as f32 * scale, picture.height as f32 * scale);
    let asked = Zoom::At {
        scale,
        center: (
            (view.width / 2.0 - corner.x) / width,
            (view.height / 2.0 - corner.y) / height,
        ),
    };
    let r = placed(picture, view, asked);
    Zoom::At {
        scale,
        center: (
            (view.width / 2.0 - r.x) / r.width,
            (view.height / 2.0 - r.y) / r.height,
        ),
    }
}

/// `zoom` times `factor`, counted from the size shown, with what is under
/// `at` staying there. Zooming out ends at the whole picture.
pub fn zoomed(picture: Dimensions, view: Size, zoom: Zoom, factor: f32, at: Point) -> Zoom {
    let now = placed(picture, view, zoom);
    let fit = fit_scale(picture, view);
    let scale = (now.width / picture.width as f32 * factor).min(MAX_SCALE.max(fit));
    if scale <= fit * 1.001 {
        return Zoom::Fit;
    }
    let grown = picture.width as f32 * scale / now.width;
    let corner = Point::new(at.x - (at.x - now.x) * grown, at.y - (at.y - now.y) * grown);
    holding(picture, view, scale, corner)
}

/// `zoom` moved by `by`; the whole picture does not move.
pub fn panned(picture: Dimensions, view: Size, zoom: Zoom, by: Vector) -> Zoom {
    let Zoom::At { scale, .. } = zoom else {
        return zoom;
    };
    let now = placed(picture, view, zoom);
    holding(picture, view, scale, Point::new(now.x, now.y) + by)
}

/// A double click at `at`: from the whole picture to `full` scale there, and
/// from any zoom back to the whole picture.
pub fn toggled(picture: Dimensions, view: Size, zoom: Zoom, full: f32, at: Point) -> Zoom {
    match zoom {
        Zoom::At { .. } => Zoom::Fit,
        Zoom::Fit => zoomed(picture, view, zoom, full / fit_scale(picture, view), at),
    }
}

pub struct ZoomView {
    pub handle: cosmic::widget::image::Handle,
    pub picture: Dimensions,
    pub zoom: Zoom,
}

#[derive(Default)]
struct State {
    /// Where a drag began, and the zoom it began from.
    drag: Option<(Point, Zoom)>,
    click: Option<click::Click>,
}

impl Widget<Message, cosmic::Theme, cosmic::Renderer> for ZoomView {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &cosmic::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut cosmic::Renderer,
        _theme: &cosmic::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let at = placed(self.picture, bounds.size(), self.zoom);
        // Its own layer: the image's clip alone lets a zoomed picture run
        // over the header.
        renderer.with_layer(bounds, |renderer| {
            let drawn = at + Vector::new(bounds.x, bounds.y);
            if let Some(gray) = crate::viewers::image::backing(&self.handle)
                && let Some(behind) = drawn.intersection(&bounds)
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: behind,
                        ..Default::default()
                    },
                    gray,
                );
            }
            renderer.draw_image(
                cosmic::iced::core::image::Image::new(self.handle.clone()),
                at + Vector::new(bounds.x, bounds.y),
                bounds,
            );
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &cosmic::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let view = bounds.size();
        let local = |p: Point| Point::new(p.x - bounds.x, p.y - bounds.y);
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(at) = cursor.position_over(bounds) else {
                    return;
                };
                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / PIXELS_A_STEP,
                };
                if steps != 0.0 {
                    shell.publish(Message::ImageZoomAt(STEP.powf(steps), local(at), view));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(at) = cursor.position_over(bounds) else {
                    return;
                };
                let click = click::Click::new(at, mouse::Button::Left, state.click);
                state.click = Some(click);
                if click.kind() == click::Kind::Double {
                    state.drag = None;
                    shell.publish(Message::ImageToggle(local(at), view));
                } else {
                    state.drag = Some((at, self.zoom));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some((from, zoom)) = state.drag
                    && matches!(zoom, Zoom::At { .. })
                {
                    shell.publish(Message::ImagePan(zoom, *position - from, view));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag = None;
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &cosmic::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let at = placed(self.picture, bounds.size(), self.zoom);
        let larger = at.width > bounds.width + 0.5 || at.height > bounds.height + 0.5;
        if tree.state.downcast_ref::<State>().drag.is_some() && larger {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) && larger {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

impl From<ZoomView> for Element<'static, Message, cosmic::Theme, cosmic::Renderer> {
    fn from(view: ZoomView) -> Self {
        Element::new(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTO: Dimensions = Dimensions {
        width: 9000,
        height: 6000,
    };
    const VIEW: Size = Size::new(900.0, 700.0);

    fn scale(zoom: Zoom) -> f32 {
        placed(PHOTO, VIEW, zoom).width / PHOTO.width as f32
    }

    /// The picture's point, 0 to 1 each way, under `at`.
    fn under(zoom: Zoom, at: Point) -> (f32, f32) {
        let r = placed(PHOTO, VIEW, zoom);
        ((at.x - r.x) / r.width, (at.y - r.y) / r.height)
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn zoom_counts_from_the_size_shown() {
        let middle = Point::new(450.0, 350.0);
        let once = zoomed(PHOTO, VIEW, Zoom::Fit, STEP, middle);
        assert!((scale(once) - 0.1 * STEP).abs() < 1e-4, "{}", scale(once));
        assert!(matches!(
            zoomed(PHOTO, VIEW, Zoom::Fit, 1.0 / STEP, middle),
            Zoom::Fit
        ));
        assert!(matches!(
            zoomed(PHOTO, VIEW, once, 1.0 / STEP, middle),
            Zoom::Fit
        ));
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut zoom = zoomed(PHOTO, VIEW, Zoom::Fit, 4.0, Point::new(450.0, 350.0));
        let at = Point::new(200.0, 500.0);
        let held = under(zoom, at);
        zoom = zoomed(PHOTO, VIEW, zoom, STEP, at);
        assert!(
            near(under(zoom, at), held),
            "{:?} {held:?}",
            under(zoom, at)
        );
    }

    #[test]
    fn dragging_moves_a_zoomed_picture_no_further_than_its_edge() {
        let middle = Point::new(450.0, 350.0);
        let zoom = zoomed(PHOTO, VIEW, Zoom::Fit, 5.0, middle);
        let before = placed(PHOTO, VIEW, zoom);
        let moved = panned(PHOTO, VIEW, zoom, Vector::new(30.0, -20.0));
        let after = placed(PHOTO, VIEW, moved);
        assert!((after.x - before.x - 30.0).abs() < 0.01);
        assert!((after.y - before.y + 20.0).abs() < 0.01);
        let edge = placed(
            PHOTO,
            VIEW,
            panned(PHOTO, VIEW, zoom, Vector::new(1e6, 1e6)),
        );
        assert!(edge.x.abs() < 0.01 && edge.y.abs() < 0.01, "{edge:?}");
        // Going back moves at once, with nothing to make up first.
        let edge = panned(PHOTO, VIEW, zoom, Vector::new(1e6, 1e6));
        let back = placed(
            PHOTO,
            VIEW,
            panned(PHOTO, VIEW, edge, Vector::new(-10.0, 0.0)),
        );
        assert!((back.x + 10.0).abs() < 0.01, "{back:?}");
        assert!(matches!(
            panned(PHOTO, VIEW, Zoom::Fit, Vector::new(5.0, 5.0)),
            Zoom::Fit
        ));
    }

    #[test]
    fn a_double_click_switches_between_whole_and_full_size() {
        let at = Point::new(450.0, 350.0);
        let full = toggled(PHOTO, VIEW, Zoom::Fit, 1.0, at);
        assert!((scale(full) - 1.0).abs() < 1e-3);
        assert!(matches!(toggled(PHOTO, VIEW, full, 1.0, at), Zoom::Fit));
    }
}
