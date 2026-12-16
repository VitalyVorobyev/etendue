//! A pattern as a one-bit pixel display shows it (P27): an e-paper reader's pixels in place of
//! the print's exact outlines.
//!
//! The display's grid ([`TargetDisplay`]) is centred on the target frame's origin, its pixels
//! along the frame's x and y. A pixel is ink when its **centre** lies in the pattern's ink (the
//! layout's cells, then its disks in paint order, then its ring sectors), paper otherwise: what
//! a rasteriser without anti-aliasing puts on a one-bit panel. A ring's edge becomes a staircase
//! of the pixel pitch, and a ring whose centre is not on a pixel centre is not symmetric about
//! it. The ground truth keeps the pattern's own points; the difference is the display's.
//!
//! The mesh is the paper, one quad over the layout's extent (the print's own paper) [`PAPER_DROP_M`] below the surface,
//! and the ink on the surface: one quad per run of ink pixels along a row. Ink that would need
//! a pixel outside the display is an error (the pattern does not fit it).

use etendue_scene::TargetDisplay;

use crate::board::{BoardLayout, Surface};
use crate::target_mesh::{PAPER_DROP_M, TargetMesh};
use crate::{Error, Result};

/// The display's pixels: `ink[j * w + i]` is pixel `i` along +x of row `j`, rows from −y up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayPixels {
    /// Pixels along x and y.
    pub resolution_px: [u32; 2],
    /// Per pixel: ink (`true`) or paper.
    pub ink: Vec<bool>,
}

/// Centre of pixel `k` of `n` at `pitch`, metres from the grid's centre.
fn centre(k: usize, n: u32, pitch: f64) -> f64 {
    (k as f64 + 0.5 - 0.5 * f64::from(n)) * pitch
}

/// The pixel indices of `n` whose centres lie in `[lo, hi]`, as a range that may reach outside
/// `0..n` (the caller decides what ink out there means).
fn span(lo: f64, hi: f64, n: u32, pitch: f64) -> (i64, i64) {
    let half = 0.5 * f64::from(n);
    // Centre k is at (k + 1/2 − n/2)·pitch.
    let first = (lo / pitch + half - 0.5).ceil() as i64;
    let last = (hi / pitch + half - 0.5).floor() as i64;
    (first, last)
}

/// `layout` on the pixels of `display` (module docs).
///
/// # Errors
///
/// If the layout is not planar, or its ink needs a pixel the display does not have.
pub fn pixels(layout: &BoardLayout, display: &TargetDisplay) -> Result<DisplayPixels> {
    if !matches!(layout.surface, Surface::Plane) {
        return Err(Error::InvalidInput(
            "a display shows a planar pattern only".into(),
        ));
    }
    let [w, h] = display.resolution_px;
    let pitch = display.pixel_pitch_m;
    let mut ink = vec![false; w as usize * h as usize];
    let mut outside = false;
    // Paint the pixels whose centres are in `[x0, x1] × [y0, y1]` and pass `inside`.
    let mut paint = |rect: [f64; 4], dark: bool, inside: &dyn Fn(f64, f64) -> bool| {
        let (i0, i1) = span(rect[0], rect[2], w, pitch);
        let (j0, j1) = span(rect[1], rect[3], h, pitch);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let on_display = (0..i64::from(w)).contains(&i) && (0..i64::from(h)).contains(&j);
                let (x, y) = if on_display {
                    (centre(i as usize, w, pitch), centre(j as usize, h, pitch))
                } else {
                    let at = |k: i64, n: u32| (k as f64 + 0.5 - 0.5 * f64::from(n)) * pitch;
                    (at(i, w), at(j, h))
                };
                if !inside(x, y) {
                    continue;
                }
                if on_display {
                    ink[j as usize * w as usize + i as usize] = dark;
                } else if dark {
                    outside = true;
                }
            }
        }
    };
    for cell in layout.cells.iter().filter(|c| c.dark) {
        paint(cell.rect, true, &|_, _| true);
    }
    for disc in &layout.discs {
        let ([cx, cy], r) = (disc.center, disc.radius);
        paint([cx - r, cy - r, cx + r, cy + r], disc.dark, &|x, y| {
            (x - cx).powi(2) + (y - cy).powi(2) <= r * r
        });
    }
    for ring in &layout.rings {
        let ([cx, cy], [r0, r1], [a0, a1]) = (ring.center, ring.radii, ring.angles);
        let full = a1 - a0 >= std::f64::consts::TAU - 1e-12;
        paint([cx - r1, cy - r1, cx + r1, cy + r1], ring.dark, &|x, y| {
            let d2 = (x - cx).powi(2) + (y - cy).powi(2);
            if d2 < r0 * r0 || d2 > r1 * r1 {
                return false;
            }
            // The angle from the sector's start, in [0, 2π).
            full || (libm::atan2(y - cy, x - cx) - a0).rem_euclid(std::f64::consts::TAU) < a1 - a0
        });
    }
    if outside {
        return Err(Error::InvalidInput(format!(
            "the pattern's ink does not fit the display ({w} × {h} px at {:.4} mm): {:.1} × {:.1} mm",
            pitch * 1e3,
            f64::from(w) * pitch * 1e3,
            f64::from(h) * pitch * 1e3
        )));
    }
    Ok(DisplayPixels {
        resolution_px: [w, h],
        ink,
    })
}

/// The mesh of `layout` as `display` shows it: its paper, and a quad per run of ink pixels
/// (module docs).
///
/// # Errors
///
/// As [`pixels`].
pub fn display_mesh(layout: &BoardLayout, display: &TargetDisplay) -> Result<TargetMesh> {
    let px = pixels(layout, display)?;
    let [w, h] = display.resolution_px;
    let pitch = display.pixel_pitch_m;
    let mut mesh = TargetMesh::default();
    let quad = |mesh: &mut TargetMesh, [x0, y0, x1, y1]: [f64; 4], z: f64, dark: bool| {
        let base = u32::try_from(mesh.positions.len()).expect("a target mesh has < 2³² vertices");
        for p in [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] {
            mesh.positions.push([p[0], p[1], z]);
            mesh.normals.push([0.0, 0.0, 1.0]);
        }
        mesh.triangles.push([base, base + 1, base + 2]);
        mesh.triangles.push([base, base + 2, base + 3]);
        mesh.dark.extend([dark, dark]);
    };
    // The paper is the layout's, as for a print (a cover spans it, the blur takes its extent).
    let half = [0.5 * layout.size_m[0], 0.5 * layout.size_m[1]];
    quad(
        &mut mesh,
        [-half[0], -half[1], half[0], half[1]],
        -PAPER_DROP_M,
        false,
    );
    mesh.base_triangles = mesh.triangles.len();
    let edge = |k: usize, n: u32| (k as f64 - 0.5 * f64::from(n)) * pitch;
    for j in 0..h as usize {
        let row = &px.ink[j * w as usize..(j + 1) * w as usize];
        let mut i = 0;
        while i < row.len() {
            if !row[i] {
                i += 1;
                continue;
            }
            let start = i;
            while i < row.len() && row[i] {
                i += 1;
            }
            quad(
                &mut mesh,
                [edge(start, w), edge(j, h), edge(i, w), edge(j + 1, h)],
                0.0,
                true,
            );
        }
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Cell, Disc, RingSector};

    fn layout(rings: Vec<RingSector>, discs: Vec<Disc>) -> BoardLayout {
        BoardLayout {
            surface: Surface::Plane,
            size_m: [0.02, 0.02],
            cells: vec![Cell {
                rect: [-0.01, -0.01, 0.01, 0.01],
                dark: false,
            }],
            discs,
            rings,
            points: Vec::new(),
        }
    }

    fn ring(center: [f64; 2], radii: [f64; 2], angles: [f64; 2]) -> RingSector {
        RingSector {
            center,
            radii,
            angles,
            dark: true,
        }
    }

    const INKPAD: TargetDisplay = TargetDisplay {
        pixel_pitch_m: 0.169e-3,
        resolution_px: [825, 1200],
    };

    fn ink_area(mesh: &TargetMesh) -> f64 {
        (0..mesh.triangles.len())
            .filter(|&t| mesh.dark[t])
            .map(|t| mesh.area(t))
            .sum()
    }

    #[test]
    fn a_ring_becomes_whole_pixels_of_about_its_area() {
        let (r0, r1) = (1.521e-3, 2.366e-3);
        let l = layout(
            vec![ring([0.0, 0.0], [r0, r1], [0.0, std::f64::consts::TAU])],
            vec![],
        );
        let px = pixels(&l, &INKPAD).unwrap();
        let n = px.ink.iter().filter(|&&b| b).count();
        let exact = std::f64::consts::PI * (r1 * r1 - r0 * r0);
        let pixel = INKPAD.pixel_pitch_m.powi(2);
        // Within the pixels its two edges cross (a few per cent of a ring 5 px wide).
        assert!((n as f64 * pixel / exact - 1.0).abs() < 0.03, "{n}");
        let mesh = display_mesh(&l, &INKPAD).unwrap();
        assert!((ink_area(&mesh) / (n as f64 * pixel) - 1.0).abs() < 1e-9);
        // Every ink vertex is on a pixel edge, on the surface; the paper lies below it.
        let edge = |v: f64| {
            let k = v / INKPAD.pixel_pitch_m;
            (k - k.round()).abs() < 1e-6 || (k - k.round()).abs() > 0.5 - 1e-6
        };
        for (t, tri) in mesh.triangles.iter().enumerate() {
            for &v in tri {
                let p = mesh.positions[v as usize];
                if mesh.dark[t] {
                    assert_eq!(p[2], 0.0);
                    // 825 pixels: edges at half-integers of the pitch along x, 1200: integers.
                    assert!(edge(p[0]) && edge(p[1]), "{p:?}");
                } else {
                    assert_eq!(p[2], -PAPER_DROP_M);
                }
            }
        }
        assert_eq!(mesh.base_triangles, 2);
    }

    #[test]
    fn a_pixel_is_ink_by_its_centre() {
        // A disk of 0.6 pixel radius on a pixel's centre covers that centre alone; moved half a
        // pixel along x it covers two.
        let p = INKPAD.pixel_pitch_m;
        let display = TargetDisplay {
            pixel_pitch_m: p,
            resolution_px: [9, 9],
        };
        let disc = |cx: f64| Disc {
            center: [cx, 0.0],
            radius: 0.6 * p,
            dark: true,
        };
        let one = pixels(&layout(vec![], vec![disc(0.0)]), &display).unwrap();
        assert_eq!(one.ink.iter().filter(|&&b| b).count(), 1);
        assert!(one.ink[4 * 9 + 4]);
        let two = pixels(&layout(vec![], vec![disc(0.5 * p)]), &display).unwrap();
        assert_eq!(two.ink.iter().filter(|&&b| b).count(), 2);
        assert!(two.ink[4 * 9 + 4] && two.ink[4 * 9 + 5]);
        // Two pixels in a row are one quad.
        let mesh = display_mesh(&layout(vec![], vec![disc(0.5 * p)]), &display).unwrap();
        assert_eq!(mesh.triangles.len(), 2 + 2);
    }

    #[test]
    fn a_sector_keeps_its_angles() {
        // The upper half of a ring: no ink pixel below the centre line.
        let l = layout(
            vec![ring(
                [0.0, 0.0],
                [1.5e-3, 2.4e-3],
                [0.0, std::f64::consts::PI],
            )],
            vec![],
        );
        let px = pixels(&l, &INKPAD).unwrap();
        let [w, h] = INKPAD.resolution_px;
        let mut n = 0;
        for j in 0..h as usize {
            for i in 0..w as usize {
                if px.ink[j * w as usize + i] {
                    n += 1;
                    assert!(centre(j, h, INKPAD.pixel_pitch_m) >= 0.0);
                }
            }
        }
        assert!(n > 100, "{n}");
    }

    #[test]
    fn ink_outside_the_display_is_refused() {
        let l = layout(
            vec![ring([0.0, 0.0], [0.0, 2e-3], [0.0, std::f64::consts::TAU])],
            vec![],
        );
        let small = TargetDisplay {
            pixel_pitch_m: 0.169e-3,
            resolution_px: [10, 1200],
        };
        let err = pixels(&l, &small).unwrap_err();
        assert!(
            err.to_string().contains("does not fit the display"),
            "{err}"
        );
        let mut pole = l;
        pole.surface = Surface::Cylinder {
            radius_m: 0.05,
            circumference_m: 0.314,
        };
        assert!(pixels(&pole, &INKPAD).is_err());
    }
}
