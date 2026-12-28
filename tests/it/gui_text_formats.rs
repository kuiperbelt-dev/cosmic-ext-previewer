// SPDX-License-Identifier: GPL-3.0-only

//! Markdown, CSV and archive views, driven on a private Xvfb display (see
//! `common::Gui`).

use crate::common::{Gui, diff_fraction};

#[test]
fn a_csv_is_laid_out_as_a_table_not_as_text() {
    let dir = tempfile::tempdir().unwrap();
    let csv = "name,qty,note\nwidget,3,first\ngadget,12,second\n";
    std::fs::write(dir.path().join("t.csv"), csv).unwrap();
    std::fs::write(dir.path().join("t.txt"), csv).unwrap();

    let table = Gui::open(&dir.path().join("t.csv")).capture();
    let text = Gui::open(&dir.path().join("t.txt")).capture();
    // Each window is sized to its content, so compare the area both share.
    let (w, h) = (
        table.width().min(text.width()),
        table.height().min(text.height()),
    );
    let shared = |img: &image::RgbaImage| image::imageops::crop_imm(img, 0, 0, w, h).to_image();
    assert!(
        diff_fraction(&shared(&table), &shared(&text)) > 0.005,
        "csv and the same bytes as .txt must not render alike"
    );
}
