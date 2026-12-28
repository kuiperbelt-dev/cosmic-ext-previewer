// SPDX-License-Identifier: GPL-3.0-only

//! Interactive STL viewer, driven on a private Xvfb display (see
//! `common::Gui`).

use crate::common::{Gui, diff_fraction};
use std::path::Path;

/// A binary STL tetrahedron with three differently-facing sides.
fn write_tetrahedron(path: &Path) {
    let tris: [[[f32; 3]; 3]; 4] = [
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for tri in tris {
        bytes.extend_from_slice(&[0u8; 12]);
        for v in tri {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0u8; 2]);
    }
    std::fs::write(path, bytes).unwrap();
}

fn open_tetrahedron(name: &str) -> (tempfile::TempDir, Gui) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(name);
    write_tetrahedron(&file);
    let gui = Gui::open(&file);
    (dir, gui)
}

#[test]
fn horizontal_drag_rotates_the_mesh() {
    let (_dir, mut gui) = open_tetrahedron("drag-h.stl");
    let before = gui.capture();
    gui.drag(240, 300, 6, 0, 20);
    let after = gui.capture();
    assert!(
        diff_fraction(&before, &after) > 0.005,
        "a perfectly horizontal drag must rotate the mesh"
    );
}
