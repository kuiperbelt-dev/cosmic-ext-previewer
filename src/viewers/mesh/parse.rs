// SPDX-License-Identifier: GPL-3.0-only
// Ported from cosmic-files src/stl.rs (GPL-3.0-only, same project family).

use std::fs;
use std::io::Read;
use std::path::Path;

/// Radius of the sphere a normalized mesh is scaled to fit. With the default
/// camera (distance 4, 45 degree field of view over the short side) the sphere
/// spans about 90% of the window.
pub const FIT_RADIUS: f32 = 1.5;
pub const MAX_TRIANGLES: usize = 1_500_000;
pub const MAX_FILE_BYTES: u64 = 100 * 1000 * 1000;

#[derive(Clone, Debug)]
pub struct Mesh {
    pub tris: Vec<[[f32; 3]; 3]>,
}

/// Per-axis (min, max) over `points`; `([f32::MAX; N], [f32::MIN; N])` when
/// there are none. NaN coordinates are passed over.
pub fn bounds<const N: usize>(points: impl IntoIterator<Item = [f32; N]>) -> ([f32; N], [f32; N]) {
    points
        .into_iter()
        .fold(([f32::MAX; N], [f32::MIN; N]), |(mut lo, mut hi), p| {
            for i in 0..N {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
            (lo, hi)
        })
}

impl Mesh {
    pub fn from_stl(path: &Path) -> Result<Mesh, String> {
        let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
        if metadata.len() > MAX_FILE_BYTES {
            return Err(format!("file too large: {}", metadata.len()));
        }
        let mut data = Vec::new();
        fs::File::open(path)
            .and_then(|mut f| f.read_to_end(&mut data))
            .map_err(|e| e.to_string())?;
        if data.len() >= 84 {
            let count = u32::from_le_bytes(data[80..84].try_into().unwrap()) as usize;
            // `>=`: some exporters pad after the last facet. An ASCII file
            // read as a count is at least 0x20202020, far past any length.
            if count > 0 && data.len() >= 84 + count * 50 {
                return Ok(Mesh {
                    tris: parse_binary(&data[84..], count)?,
                });
            }
        }
        Ok(Mesh {
            tris: parse_ascii(&data)?,
        })
    }

    /// Per-axis (min, max) over every vertex.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        bounds(self.tris.iter().flatten().copied())
    }

    pub fn normalized(&self) -> Mesh {
        // In f64: one far vertex (|c| past ~1.8e19) would overflow the f32
        // squares and give an infinite radius, scaling the model to nothing.
        let (min, max) = self.bounds();
        let center: [f64; 3] =
            std::array::from_fn(|i| (f64::from(min[i]) + f64::from(max[i])) * 0.5);
        let offset =
            |v: [f32; 3]| -> [f64; 3] { std::array::from_fn(|i| f64::from(v[i]) - center[i]) };
        // Fit the bounding sphere (not the longest side): a thin long model
        // fills the view along its length, and no orientation leaves the view.
        let radius = self
            .tris
            .iter()
            .flatten()
            .map(|v| offset(*v).iter().map(|d| d * d).sum::<f64>().sqrt())
            .fold(0.0f64, f64::max)
            .max(1e-6);
        let scale = f64::from(FIT_RADIUS) / radius;
        Mesh {
            tris: self
                .tris
                .iter()
                .map(|tri| tri.map(|v| offset(v).map(|d| (d * scale) as f32)))
                .collect(),
        }
    }
}

fn parse_binary(body: &[u8], count: usize) -> Result<Vec<[[f32; 3]; 3]>, String> {
    if count > MAX_TRIANGLES {
        return Err(format!("too many triangles: {count}"));
    }
    let mut verts = Vec::with_capacity(count);
    for tri in 0..count {
        let base = tri * 50 + 12; // skip normal
        let mut tri_verts = [[0f32; 3]; 3];
        for (v, slot) in tri_verts.iter_mut().enumerate() {
            let off = base + v * 12;
            *slot = [
                f32::from_le_bytes(body[off..off + 4].try_into().unwrap()),
                f32::from_le_bytes(body[off + 4..off + 8].try_into().unwrap()),
                f32::from_le_bytes(body[off + 8..off + 12].try_into().unwrap()),
            ];
        }
        // Drop degenerate triangles (zero area)
        let e1 = sub(tri_verts[1], tri_verts[0]);
        let e2 = sub(tri_verts[2], tri_verts[0]);
        if cross(e1, e2) != [0.0, 0.0, 0.0] {
            verts.push(tri_verts);
        }
    }
    if verts.is_empty() {
        return Err("no triangles".to_string());
    }
    Ok(verts)
}

fn parse_ascii(data: &[u8]) -> Result<Vec<[[f32; 3]; 3]>, String> {
    let text = std::str::from_utf8(data).map_err(|e| e.to_string())?;
    if !text
        .trim_start()
        .get(..5)
        .is_some_and(|h| h.eq_ignore_ascii_case("solid"))
    {
        return Err("not an STL file".to_string());
    }
    let mut verts = Vec::new();
    let mut current: Vec<[f32; 3]> = Vec::with_capacity(3);
    // Whitespace-token scan: any mix of LF, CRLF and bare CR line endings,
    // tabs, and keyword case is accepted.
    let mut tokens = text.split_whitespace();
    while let Some(token) = tokens.next() {
        if !token.eq_ignore_ascii_case("vertex") {
            continue;
        }
        let mut coord = || -> Result<f32, String> {
            tokens
                .next()
                .ok_or_else(|| "bad vertex: truncated".to_string())?
                .parse()
                .map_err(|e| format!("bad vertex: {e}"))
        };
        current.push([coord()?, coord()?, coord()?]);
        if current.len() == 3 {
            let e1 = sub(current[1], current[0]);
            let e2 = sub(current[2], current[0]);
            if cross(e1, e2) != [0.0, 0.0, 0.0] {
                verts.push([current[0], current[1], current[2]]);
            }
            current.clear();
        }
        if verts.len() > MAX_TRIANGLES {
            return Err("too many triangles".to_string());
        }
    }
    if verts.is_empty() {
        return Err("no triangles".to_string());
    }
    Ok(verts)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewers::mesh::loader;
    use std::io;

    fn binary_stl(tris: &[[[f32; 3]; 3]]) -> Vec<u8> {
        let mut data = vec![0u8; 80];
        data.extend_from_slice(&(tris.len() as u32).to_le_bytes());
        for tri in tris {
            data.extend_from_slice(
                &[0f32.to_le_bytes(), 0f32.to_le_bytes(), 0f32.to_le_bytes()].concat(),
            );
            for v in tri {
                for c in v {
                    data.extend_from_slice(&c.to_le_bytes());
                }
            }
            data.extend_from_slice(&0u16.to_le_bytes());
        }
        data
    }

    #[test]
    fn parses_binary_stl() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("cube.stl");
        fs::write(
            &path,
            binary_stl(&[
                [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                [[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
            ]),
        )?;
        let mesh = Mesh::from_stl(&path).unwrap();
        assert_eq!(mesh.tris.len(), 2); // 2 triangles × 3 verts
        Ok(())
    }

    #[test]
    fn stl_build_axis_points_up_on_screen() -> io::Result<()> {
        // A 1 wide, 4 tall panel standing in the XZ plane, facing -Y: the
        // front of a printer's bed. Seen in the default view it must be a
        // tall shape, not the thin edge a top-down view would show.
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("panel.stl");
        fs::write(
            &path,
            binary_stl(&[
                [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 4.0]],
                [[0.0, 0.0, 0.0], [1.0, 0.0, 4.0], [0.0, 0.0, 4.0]],
            ]),
        )?;
        let state = crate::viewers::mesh::State::new(loader::load(&path).unwrap());
        let (ink_w, ink_h) =
            crate::viewers::mesh::ink_size(&state, (400.0, 400.0)).expect("panel not drawn at all");
        assert!(
            ink_h > 2 * ink_w,
            "panel drawn {ink_w}x{ink_h}: the Z axis must point up on screen"
        );
        Ok(())
    }

    #[test]
    fn one_stray_vertex_does_not_blank_the_model() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("stray.stl");
        for bad in [f32::INFINITY, f32::NEG_INFINITY, 1e20, -1e20, f32::NAN] {
            fs::write(
                &path,
                binary_stl(&[
                    [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
                    [[bad, 0.0, 0.0], [10.0, 0.0, 5.0], [0.0, 10.0, 5.0]],
                ]),
            )?;
            let state = crate::viewers::mesh::State::new(loader::load(&path).unwrap());
            let ink = crate::viewers::mesh::ink_size(&state, (200.0, 200.0));
            // The good triangle alone spans most of the window.
            assert!(
                ink.is_some_and(|(w, h)| w.max(h) > 100),
                "stray {bad}: drawn {ink:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn parses_ascii_stl() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.stl");
        fs::write(
            &path,
            "solid model\nfacet normal 0 0 1\n outer loop\n  vertex 0 0 0\n  vertex 1 0 0\n  vertex 0 1 0\n endloop\nendfacet\nendsolid model\n",
        )?;
        let mesh = Mesh::from_stl(&path).unwrap();
        assert_eq!(mesh.tris.len(), 1);
        Ok(())
    }

    #[test]
    fn binary_whose_header_starts_with_solid_is_still_binary() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("solid_header.stl");
        let mut data = binary_stl(&[[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]]);
        data[..5].copy_from_slice(b"solid");
        fs::write(&path, data)?;
        assert_eq!(Mesh::from_stl(&path).unwrap().tris.len(), 1);
        Ok(())
    }

    #[test]
    fn truncated_binary_errs() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("cut.stl");
        let data = binary_stl(&[
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            [[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        ]);
        fs::write(&path, &data[..data.len() - 10])?;
        assert!(Mesh::from_stl(&path).is_err());
        Ok(())
    }

    /// Hostile-input regressions: hostile coordinates must never panic the
    /// parser; they may Err or parse to nothing.
    mod hostile {
        use super::*;

        #[test]
        fn infinite_and_extreme_coordinates_do_not_panic() {
            for text in [
                &b"solid m\nfacet normal 0 0 1\n outer loop\n  vertex inf 0 0\n  vertex -inf 0 0\n  vertex 0 1 0\n endloop\nendfacet\nendsolid m\n"[..],
                b"solid m\nfacet normal 0 0 1\n outer loop\n  vertex 3e38 -3e38 3e38\n  vertex -3e38 3e38 -3e38\n  vertex inf 0 0\n endloop\nendfacet\nendsolid m\n",
                b"solid m\nfacet normal 0 0 1\n outer loop\n  vertex -1e30 0 0\n  vertex 1e30 0 0\n  vertex 0 1e30 1e30\n endloop\nendfacet\nendsolid m\n",
            ] {
                let tris = parse_ascii(text).unwrap();
                assert_eq!(tris.len(), 1);
            }
        }

        #[test]
        fn ascii_mesh_over_triangle_cap_errs() {
            // MAX_TRIANGLES + 1 non-degenerate triangles
            let mut text = String::from("solid m\n");
            for i in 0..=MAX_TRIANGLES {
                let a = i as f32;
                text.push_str(&format!(
                    "facet normal 0 0 1\n outer loop\n  vertex {a} 0 0\n  vertex {a} 1 0\n  vertex {a} 0 1\n endloop\nendfacet\n"
                ));
            }
            text.push_str("endsolid m\n");
            match parse_ascii(text.as_bytes()) {
                Err(err) => assert!(err.contains("too many triangles"), "err was: {err}"),
                Ok(_) => panic!("expected Err over triangle cap"),
            }
        }

        #[test]
        fn oversized_file_errs_without_reading() -> io::Result<()> {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join("huge.stl");
            // Sparse file: 50MB + 1 byte, no actual disk writes
            let file = fs::File::create(&path)?;
            file.set_len(MAX_FILE_BYTES + 1)?;
            match Mesh::from_stl(&path) {
                Err(err) => assert!(err.contains("file too large"), "err was: {err}"),
                Ok(_) => panic!("expected Err for oversized file"),
            }
            Ok(())
        }
    }
}
