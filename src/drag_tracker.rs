// SPDX-License-Identifier: GPL-3.0-only

//! Cursor tracking for the mesh viewer's orbit drag.
//!
//! [`MouseArea`](crate::mouse_area::MouseArea) reports an in-flight drag as
//! the marquee rectangle spanned by the drag SOURCE and the current cursor
//! (its `State::drag_rect`: per axis, `min`/`max` of the two points). The
//! source is the cursor position at button press and is BIT-STATIONARY for
//! the entire gesture. Consequences, from those semantics alone:
//!
//! - The rect's four corners are the `{x_min,x_max} × {y_min,y_max}` grid;
//!   exactly one corner equals the source, and the true cursor is the corner
//!   DIAGONALLY OPPOSITE it (each coordinate reflected through the rect
//!   center: `2·x + width - s.x`, `2·y + height - s.y`).
//! - A fixed corner choice (e.g. rect.x/y) is the stationary source in two of
//!   four quadrants, pinning dx/dy at 0; a nearest-previous-estimate choice
//!   without more can pin to its first seed. Instead: the source ALWAYS
//!   survives unchanged between consecutive events, so the corners of the
//!   current rect that also existed (within `EPS`) in the previous rect are
//!   the stationary candidates — the source is among them — and the cursor
//!   estimate is the diagonal opposite of a stationary corner.
//! - Axis-aligned cursor motion makes a second corner stationary as well
//!   (e.g. straight down: `(cursor.x, source.y)`). Both stationary corners'
//!   diagonal opposites AGREE on the moving axis (the only axis producing
//!   deltas) and differ only on the stationary axis, whose true delta is 0 —
//!   so any consistent choice yields correct deltas. Ties are broken by
//!   continuity with the previous estimate, which keeps the choice
//!   consistent; near the source the rect is small, so even a flip is bounded
//!   by the (tiny) rect extents.
//! - Mid-gesture reversal THROUGH the source (extents converging onto the
//!   source, then re-expanding with min/max roles swapped) is handled
//!   naturally: matching is on corner POINTS, not min/max roles, and the
//!   source point survives the swap, so its diagonal opposite tracks the
//!   cursor on both sides of the crossing.
//! - If NO corner is stable between events (impossible for a real gesture,
//!   since the source is bit-stable, but guarded anyway) the event is
//!   suppressed rather than guessed at.
//! - A single rect cannot reveal its diagonal (source and cursor are
//!   indistinguishable), so the first event only stores the rect, the second
//!   only seeds the estimate, and deltas begin with the third event — one
//!   inter-event increment of motion is lost, never a spurious jump.

use cosmic::iced::{Point, Rectangle};

/// Corner-match tolerance. The drag source recurs bit-identically across
/// events, so this only absorbs float noise; sub-pixel keeps genuinely
/// moving corners (>= 1px/event under `drag_rect`'s 1px threshold) excluded.
const EPS: f32 = 0.5;

/// Tracks one drag gesture's rect sequence into cursor deltas.
#[derive(Default)]
pub struct DragTracker {
    prev_rect: Option<Rectangle>,
    estimate: Option<Point>,
}

fn corners(rect: &Rectangle) -> [Point; 4] {
    [
        Point::new(rect.x, rect.y),
        Point::new(rect.x, rect.y + rect.height),
        Point::new(rect.x + rect.width, rect.y),
        Point::new(rect.x + rect.width, rect.y + rect.height),
    ]
}

fn dist(a: Point, b: Point) -> f32 {
    ((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)).sqrt()
}

impl DragTracker {
    /// Feed the next drag rectangle of the current gesture; returns the
    /// cursor movement since the previous event, or `None` when this event
    /// must be suppressed (gesture warm-up or unstable geometry).
    pub fn delta(&mut self, rect: &Rectangle) -> Option<(f32, f32)> {
        let estimate = self.prev_rect.and_then(|prev| {
            let prev_corners = corners(&prev);
            let mut best: Option<(Point, f32)> = None;
            for corner in corners(rect) {
                // Only corners that did not move since the previous event
                // can be the drag source; the cursor sits diagonally
                // opposite it. Ties (axis-aligned motion: two stationary
                // corners) break toward continuity with the previous
                // estimate; with no estimate yet, scan order wins — both
                // choices agree on the moving axis, so deltas stay correct.
                if !prev_corners.iter().any(|p| dist(corner, *p) <= EPS) {
                    continue;
                }
                let opposite = Point::new(
                    2.0 * rect.x + rect.width - corner.x,
                    2.0 * rect.y + rect.height - corner.y,
                );
                let score = self.estimate.map_or(0.0, |e| dist(opposite, e));
                if best.is_none_or(|(_, best_score)| score <= best_score) {
                    best = Some((opposite, score));
                }
            }
            best.map(|(p, _)| p)
        });
        let delta = match (self.estimate, estimate) {
            (Some(prev), Some(current)) => Some((current.x - prev.x, current.y - prev.y)),
            _ => None,
        };
        self.prev_rect = Some(*rect);
        self.estimate = estimate;
        delta
    }

    /// Clear all gesture state (drag ended, or the viewer switched away).
    pub fn reset(&mut self) {
        self.prev_rect = None;
        self.estimate = None;
    }
}
