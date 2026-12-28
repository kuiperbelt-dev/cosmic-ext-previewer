// SPDX-License-Identifier: GPL-3.0-only

//! Font specimen viewer, driven on a private Xvfb display (see
//! `common::Gui`).

use crate::common::{Gui, diff_fraction};
use std::path::Path;

/// Copies a committed font fixture into `dir` under `name`, renaming its
/// family (same length, in the UTF-16BE and Mac Roman name records) so no
/// installed system font can stand in for it.
fn renamed_font(dir: &Path, fixture: &str, from: &str, to: &str, name: &str) -> std::path::PathBuf {
    assert_eq!(from.len(), to.len());
    let mut bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(fixture),
    )
    .unwrap_or_else(|e| panic!("assets/{fixture} missing ({e}); see assets/README.md"));
    let utf16 = |s: &str| {
        s.encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect::<Vec<u8>>()
    };
    let mut replaced = 0;
    for (old, new) in [
        (utf16(from), utf16(to)),
        (from.as_bytes().to_vec(), to.as_bytes().to_vec()),
    ] {
        let mut i = 0;
        while i + old.len() <= bytes.len() {
            if bytes[i..i + old.len()] == old[..] {
                bytes[i..i + old.len()].copy_from_slice(&new);
                replaced += 1;
                i += old.len();
            } else {
                i += 1;
            }
        }
    }
    assert!(replaced > 0, "{fixture} has no {from:?} name record");
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The rows below the heading: everything from 40% of the height down.
fn specimen_rows(img: &image::RgbaImage) -> image::RgbaImage {
    let top = img.height() * 2 / 5;
    image::imageops::crop_imm(img, 0, top, img.width(), img.height() - top).to_image()
}

#[test]
fn specimen_is_drawn_in_the_previewed_font() {
    let dir = tempfile::tempdir().unwrap();
    let sans = renamed_font(
        dir.path(),
        "test-font.ttf",
        "Liberation Sans",
        "Cpvtest Sans XY",
        "sans.ttf",
    );
    let mono = renamed_font(
        dir.path(),
        "test-font-mono.ttf",
        "Liberation Mono",
        "Cpvtest Mono XY",
        "mono.ttf",
    );

    let sans_rows = specimen_rows(&Gui::open(&sans).capture());
    let mono_rows = specimen_rows(&Gui::open(&mono).capture());

    assert!(
        diff_fraction(&sans_rows, &mono_rows) > 0.01,
        "a sans and a monospace font must not produce the same specimen"
    );
}
