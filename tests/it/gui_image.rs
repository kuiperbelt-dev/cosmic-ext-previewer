// SPDX-License-Identifier: GPL-3.0-only

//! Image viewer, driven on a private Xvfb display (see `common::Gui`).

use crate::common::{Gui, coverage, diff_fraction};
use std::path::Path;

/// A `w`×`h` PNG with a vertical color gradient (no flat areas, so stale
/// pixels left behind by a redraw are visible against the background).
fn write_png(path: &Path, w: u32, h: u32) {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(255 * x / w) as u8, (255 * y / h) as u8, 200, 255])
    });
    img.save(path).unwrap();
}

#[test]
fn zoom_grows_the_image_past_the_window_and_f_refits() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("grow.png");
    // A 100x20 image opens the minimum window (360x180), where it sits
    // small in the middle.
    write_png(&file, 100, 20);
    let mut gui = Gui::open(&file);
    let fit = gui.capture();
    let background = *fit.get_pixel(5, fit.height() - 5);
    let covered = |img: &image::RgbaImage| coverage(img, background);
    assert!(covered(&fit) < 0.4, "a 100x20 image sits inside the window");
    for _ in 0..10 {
        gui.key("plus");
    }
    // 100x20 at 1.25^10 is about 930x186: it overflows the window both
    // ways and covers all of it (scrollbars included).
    // A key can land after `settle` saw two equal frames, so wait for the
    // result itself.
    gui.wait_for("the zoomed image to fill the window", |img| {
        covered(img) > 0.9
    });
    gui.key("f");
    gui.wait_for("`f` to refit", |img| diff_fraction(&fit, img) == 0.0);
}
