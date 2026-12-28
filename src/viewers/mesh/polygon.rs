// SPDX-License-Identifier: GPL-3.0-only

//! Polygon faces to triangles, shared by the loaders whose files store
//! faces with any number of corners (OBJ, PLY).

/// Appends the fan `p0 p1 p2`, `p0 p2 p3`, ... of the polygon `corners` (indices
/// into `verts`) to `tris`, stopping once `tris` holds `max` triangles.
/// Returns `false` when it stopped for that reason. A polygon with an index
/// outside `verts` adds nothing.
pub fn fan(corners: &[u32], verts: &[[f32; 3]], tris: &mut Vec<[[f32; 3]; 3]>, max: usize) -> bool {
    let Some(pts) = corners
        .iter()
        .map(|&i| verts.get(i as usize).copied())
        .collect::<Option<Vec<_>>>()
    else {
        return true;
    };
    for k in 1..pts.len().saturating_sub(1) {
        if tris.len() >= max {
            return false;
        }
        tris.push([pts[0], pts[k], pts[k + 1]]);
    }
    true
}
