// SPDX-License-Identifier: GPL-3.0-only

//! The window sizes itself to each file, read back from the X server on a
//! private Xvfb display (see `common::Gui`). Most tests use a 1920x1080
//! screen, where the cap (90%: 1728x972) leaves room for uncapped sizes.

use crate::common::Gui;
use std::path::{Path, PathBuf};

const HD: &str = "1920x1080";
fn write_png(path: &Path, w: u32, h: u32) {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(255 * x / w) as u8, (255 * y / h) as u8, 200, 255])
    });
    img.save(path).unwrap();
}

fn file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

#[test]
fn down_from_a_wide_image_to_a_tall_one_changes_the_shape() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&file(&dir, "a.png"), 1600, 400);
    write_png(&file(&dir, "b.png"), 300, 1200);
    let mut gui = Gui::open_on_screen(&file(&dir, "a.png"), HD, &[]);
    let (w, h) = gui.wait_for_geometry("the wide window", |(w, _)| w == 1600);
    assert!(w > h);
    gui.key("Down");
    gui.wait_for_geometry("the tall window", |size| size == (360, 972));
    gui.key("Up");
    gui.wait_for_geometry("the wide window again", |(w, _)| w == 1600);
}

#[test]
fn a_user_resize_stands_and_the_next_file_opens_at_the_users_scale() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&file(&dir, "a.png"), 1600, 400);
    write_png(&file(&dir, "b.png"), 300, 1200);
    let trace = [("COSMIC_EXT_PREVIEWER_TRACE", Path::new("1"))];
    let mut gui = Gui::open_on_screen(&file(&dir, "a.png"), HD, &trace);
    let (_, fitted_h) = gui.wait_for_geometry("the wide window", |(w, _)| w == 1600);
    // Well after the app's own request (its answer time is 1 s), so the
    // app cannot take it for the compositor answering one.
    std::thread::sleep(std::time::Duration::from_millis(1200));
    gui.resize_window(900, 700);
    std::thread::sleep(std::time::Duration::from_millis(800));
    assert_eq!(gui.geometry(), (900, 700), "the user's size stands");
    let log = gui.log();
    assert!(
        log.contains("resized 900x700 (User"),
        "the resize is recorded as the user's:\n{log}"
    );
    // One factor for both axes, the geometric mean of the two ratios; the
    // tall file's own window is 360x972, and 360 is the narrowest window.
    let scale = ((900.0 / 1600.0) * (700.0 / fitted_h as f64)).sqrt();
    let tall = (360, (972.0 * scale).round() as u32);
    assert!(scale < 0.95 && tall.1 < 972, "{scale}");
    gui.key("Down");
    gui.wait_for_geometry("the next file at the user's scale", |size| size == tall);
}
