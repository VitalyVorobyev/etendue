//! Ring-grid targets (P24c): a `board` ring grid as the `ringgrid` crate prints it.
//!
//! calibration-rs's ring-grid detector is the `ringgrid` crate, and only that crate knows a ring
//! grid's marker positions and codewords. It runs on a second nalgebra, which only `etendue-cli`
//! may reach (ADR 0001 amendment of 2026-10-19), so `etendue-cli` reads the print there and hands
//! it here as plain data, a [`RingPrint`], the way detected points cross: this module only draws
//! what it is given.
//!
//! The print is in ringgrid's board frame: millimetres, the first marker at the origin, x right,
//! y down (the frame its detector reports board positions in). As for calib-targets' boards
//! ([`crate::board`]), the target frame is centred on the drawn content and faces +Z with the
//! print's down along −Y: `target = ((x − cx)/1000, (cy − y)/1000)`, `(cx, cy)` the centre of
//! [`RingPrint::bounds_mm`]. Each marker is drawn as ringgrid's PNG renderer draws it:
//!
//! - coded: two black rings, `[r₀, r₁]` and `[r₂, r₃]` ([`RingPrint::ink_radii_mm`]), with the
//!   16-sector code band `[r₁, r₂]` between them, sector `k` black where bit `k` of the codeword
//!   is 0. Sector `k` spans the board angles `[−π + kπ/8, −π + (k + 1)π/8]` (`atan2(dy, dx)` with
//!   y down), so the target angles `[π − (k + 1)π/8, π − kπ/8]`;
//! - plain: one filled black annulus `[r₀, r₃]`;
//! - a plain board's origin dots: black disks.
//!
//! The feature points are the marker centres, with their lattice coordinate as the grid label and
//! their codebook id (coded markers) as the id: the drawn rings' centres, exactly.
//!
//! The paper extends past the drawn content by a margin, so the outer markers' rings border
//! paper rather than the background (and, under a cover, the slab's sides stay away from them):
//! [`RingPrint::layout`] takes it, [`crate::job::paper_margin_m`] chooses it.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};
use vision_calibration_dataset::{RinggridCodingSpec, RinggridLatticeSpec, TargetSpec as Board};

use crate::board::{BoardLayout, Cell, Disc, RingSector, Surface};
use crate::gt::BoardPoint;
use crate::{Error, Result};

/// Sectors of a coded marker's band.
pub const CODE_SECTORS: u32 = 16;

/// One marker of a ring grid's print.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingMarker {
    /// Centre in the board frame, millimetres, as ringgrid stores it.
    pub xy_mm: [f32; 2],
    /// Lattice coordinate.
    pub coord: [i32; 2],
    /// Codebook id and codeword of a coded marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<(u32, u16)>,
}

/// A ring grid's print, in ringgrid's board frame (module docs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingPrint {
    /// The markers, in ringgrid's generation order.
    pub markers: Vec<RingMarker>,
    /// Radial ink boundaries `[r₀, r₁, r₂, r₃]`, millimetres: a coded marker's inner ring
    /// `[r₀, r₁]`, code band `[r₁, r₂]` and outer ring `[r₂, r₃]`; a plain marker's annulus
    /// `[r₀, r₃]` (`r₁ = r₂ = r₃`).
    pub ink_radii_mm: [f64; 4],
    /// Whether the markers carry codes.
    pub coded: bool,
    /// Origin dots' centres, millimetres (a plain board).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dots_mm: Vec<[f32; 2]>,
    /// Origin dots' radius, millimetres.
    #[serde(default)]
    pub dot_radius_mm: f64,
    /// The drawn content `[x0, y0, x1, y1]`, millimetres: the markers padded by their outer ink
    /// radius, and the dots.
    pub bounds_mm: [f64; 4],
    /// The lattice pitch (centre to centre of neighbouring markers), millimetres.
    pub pitch_mm: f64,
}

/// Ring prints by scene target id.
pub type TargetPrints = BTreeMap<String, RingPrint>;

impl RingPrint {
    /// Board millimetres to target metres (module docs).
    fn to_target(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [x0, y0, x1, y1] = self.bounds_mm;
        let (cx, cy) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
        [(x - cx) / 1000.0, (cy - y) / 1000.0]
    }

    /// Extent `[x, y]` of the drawn content, metres.
    #[must_use]
    pub fn size_m(&self) -> [f64; 2] {
        let [x0, y0, x1, y1] = self.bounds_mm;
        [(x1 - x0) / 1000.0, (y1 - y0) / 1000.0]
    }

    /// The print as a board layout, on paper `margin_m` wider than its content on every side
    /// (module docs).
    #[must_use]
    pub fn layout(&self, margin_m: f64) -> BoardLayout {
        let [w, h] = self.size_m().map(|d| d + 2.0 * margin_m);
        let [r0, r1, r2, r3] = self.ink_radii_mm.map(|r| r / 1000.0);
        let mut rings = Vec::new();
        let mut points = Vec::with_capacity(self.markers.len());
        for m in &self.markers {
            let center = self.to_target(m.xy_mm.map(f64::from));
            let annulus = |radii: [f64; 2], angles: [f64; 2]| RingSector {
                center,
                radii,
                angles,
                dark: true,
            };
            match (self.coded, m.code) {
                (true, Some((_, word))) => {
                    for (bit, angles) in arcs(word) {
                        if bit {
                            // Paper in the band: only the two rings are ink.
                            rings.push(annulus([r0, r1], angles));
                            rings.push(annulus([r2, r3], angles));
                        } else {
                            rings.push(annulus([r0, r3], angles));
                        }
                    }
                }
                _ => rings.push(annulus([r0, r3], [0.0, TAU])),
            }
            points.push(BoardPoint::planar(
                center,
                Some(m.coord),
                m.code.map(|(id, _)| id),
            ));
        }
        let discs = self
            .dots_mm
            .iter()
            .map(|d| Disc {
                center: self.to_target(d.map(f64::from)),
                radius: self.dot_radius_mm / 1000.0,
                dark: true,
            })
            .collect();
        BoardLayout {
            surface: Surface::Plane,
            size_m: [w, h],
            cells: vec![Cell {
                rect: [-w / 2.0, -h / 2.0, w / 2.0, h / 2.0],
                dark: false,
            }],
            discs,
            rings,
            points,
        }
    }
}

/// The code band of `word` as runs of equal bits: `(bit, [start, end])` in target angles,
/// covering the full circle once.
fn arcs(word: u16) -> Vec<(bool, [f64; 2])> {
    let step = TAU / f64::from(CODE_SECTORS);
    // Board sector k is target [π − (k + 1)·step, π − k·step]; walk k downwards so the target
    // angle rises, starting from the sector that ends at π.
    let mut out: Vec<(bool, [f64; 2])> = Vec::new();
    for j in 0..CODE_SECTORS {
        let k = CODE_SECTORS - 1 - j;
        let bit = (word >> k) & 1 == 1;
        let start = PI - f64::from(k + 1) * step;
        let end = PI - f64::from(k) * step;
        match out.last_mut() {
            Some((b, span)) if *b == bit => span[1] = end,
            _ => out.push((bit, [start, end])),
        }
    }
    out
}

/// Preview [`BoardLayout`] for a `ringgrid` board using the same lattice coordinates,
/// ink boundaries, and half-pitch margin as `ringgrid`, without pulling `ringgrid` into
/// `etendue-synth` (keeping WASM free of a second `nalgebra` version).
///
/// Coded markers receive uniform two-ring preview bands (codewords still come from
/// `etendue_cli::prints::ring_print` during CLI Blender rendering and detection).
///
/// # Errors
///
/// [`Error::InvalidInput`] if rows, columns, pitch, or radii are non-positive or ordered wrong.
pub fn preview_layout(board: &Board) -> Result<Option<BoardLayout>> {
    let Board::Ringgrid {
        lattice,
        rows,
        long_row_cols,
        pitch_m,
        marker_outer_radius_m,
        marker_inner_radius_m,
        marker_ring_width_m,
        coding,
        ..
    } = board
    else {
        return Ok(None);
    };
    let mm = |m: f64| (m * 1000.0) as f32;
    let (pitch, outer, inner, width) = (
        mm(*pitch_m),
        mm(*marker_outer_radius_m),
        mm(*marker_inner_radius_m),
        mm(*marker_ring_width_m),
    );
    let (rows, cols) = (*rows as usize, *long_row_cols as usize);
    if rows == 0 || cols == 0 || pitch <= 0.0 || inner <= 0.0 || outer <= inner {
        return Err(Error::InvalidInput(
            "invalid ring grid geometry: positive rows, cols, pitch and radii required".into(),
        ));
    }

    let mut cells: Vec<([i32; 2], [f32; 2])> = Vec::new();
    match lattice {
        RinggridLatticeSpec::Hex => {
            if rows > 1 && cols < 2 {
                return Err(Error::InvalidInput(
                    "hex ring grid with multiple rows requires long_row_cols >= 2".into(),
                ));
            }
            let row_mid = (rows as i32) / 2;
            let s3 = 3.0_f64.sqrt();
            for row_idx in 0..rows {
                let r = row_idx as i32 - row_mid;
                let n_cols = if rows == 1 || ((r + cols as i32 - 1) & 1) == 0 {
                    cols
                } else {
                    cols.saturating_sub(1)
                };
                let q_start = -((r + n_cols as i32 - 1) / 2);
                for col_idx in 0..n_cols {
                    let q = q_start + col_idx as i32;
                    let x = f64::from(pitch) * (s3 * f64::from(q) + 0.5 * s3 * f64::from(r));
                    let y = f64::from(pitch) * (1.5 * f64::from(r));
                    cells.push(([q, r], [x as f32, y as f32]));
                }
            }
        }
        RinggridLatticeSpec::Rect => {
            let col_mid = (cols as i32 - 1) / 2;
            let row_mid = (rows as i32 - 1) / 2;
            for row in 0..rows {
                for col in 0..cols {
                    let x = (f64::from(pitch) * col as f64) as f32;
                    let y = (f64::from(pitch) * row as f64) as f32;
                    cells.push(([col as i32 - col_mid, row as i32 - row_mid], [x, y]));
                }
            }
        }
        _ => {
            return Err(Error::InvalidInput(
                "unsupported ring grid lattice variant".into(),
            ));
        }
    }

    if let Some(&(_, origin)) = cells.first() {
        for (_, xy) in &mut cells {
            xy[0] -= origin[0];
            xy[1] -= origin[1];
        }
    }

    let (coded, ink_radii_mm) = match coding {
        RinggridCodingSpec::Coded => {
            let half = 0.5 * f64::from(width);
            let (i, o) = (f64::from(inner), f64::from(outer));
            (true, [i - half, i + half, o - half, o + half])
        }
        RinggridCodingSpec::Plain { .. } => {
            let (i, o) = (f64::from(inner), f64::from(outer));
            (false, [i, o, o, o])
        }
        _ => {
            return Err(Error::InvalidInput(
                "unsupported ring grid coding variant".into(),
            ));
        }
    };
    let r3 = ink_radii_mm[3];

    let markers: Vec<RingMarker> = cells
        .into_iter()
        .enumerate()
        .map(|(idx, (coord, xy_mm))| RingMarker {
            xy_mm,
            coord,
            code: coded.then_some((idx as u32, 0xffff)),
        })
        .collect();

    let mut bounds_mm = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for m in &markers {
        let (x, y) = (f64::from(m.xy_mm[0]), f64::from(m.xy_mm[1]));
        bounds_mm = [
            bounds_mm[0].min(x - r3),
            bounds_mm[1].min(y - r3),
            bounds_mm[2].max(x + r3),
            bounds_mm[3].max(y + r3),
        ];
    }

    let pitch_mm = f64::from(pitch);
    let print = RingPrint {
        markers,
        ink_radii_mm,
        coded,
        dots_mm: vec![],
        dot_radius_mm: 0.0,
        bounds_mm,
        pitch_mm,
    };
    Ok(Some(print.layout(0.5e-3 * pitch_mm)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn print(coded: bool) -> RingPrint {
        RingPrint {
            markers: vec![
                RingMarker {
                    xy_mm: [0.0, 0.0],
                    coord: [0, -1],
                    code: coded.then_some((0, 0b1010_0000_1111_0011)),
                },
                RingMarker {
                    xy_mm: [20.0, 0.0],
                    coord: [1, -1],
                    code: coded.then_some((1, 0xffff)),
                },
                RingMarker {
                    xy_mm: [10.0, 15.0],
                    coord: [0, 0],
                    code: coded.then_some((2, 0)),
                },
            ],
            ink_radii_mm: if coded {
                [2.5, 3.5, 5.5, 6.5]
            } else {
                [3.0, 6.0, 6.0, 6.0]
            },
            coded,
            dots_mm: if coded { vec![] } else { vec![[10.0, 5.0]] },
            dot_radius_mm: 1.0,
            bounds_mm: [-6.5, -6.5, 26.5, 21.5],
            pitch_mm: 20.0,
        }
    }

    #[test]
    fn the_runs_cover_the_band_once_and_read_back_the_word() {
        for word in [0u16, 0xffff, 0b1010_0000_1111_0011, 0x8001] {
            let runs = arcs(word);
            assert!((runs[0].1[0] + PI).abs() < 1e-12);
            assert!((runs.last().unwrap().1[1] - PI).abs() < 1e-12);
            for w in runs.windows(2) {
                assert_eq!(w[0].1[1], w[1].1[0]);
                assert_ne!(w[0].0, w[1].0);
            }
            // Sample each board sector's middle: board angle α is target angle −α.
            for k in 0..CODE_SECTORS {
                let alpha = -PI + (f64::from(k) + 0.5) * TAU / f64::from(CODE_SECTORS);
                let theta = -alpha;
                let (bit, _) = runs
                    .iter()
                    .find(|(_, [a, b])| *a <= theta && theta < *b)
                    .unwrap();
                assert_eq!(*bit, (word >> k) & 1 == 1, "word {word:#x} sector {k}");
            }
        }
    }

    #[test]
    fn markers_are_centred_and_read_from_the_front() {
        let l = print(true).layout(0.0);
        assert_eq!(l.size_m, [0.033, 0.028]);
        // A margin widens the paper, not the content.
        let wide = print(true).layout(0.01);
        let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-15);
        assert!(near(&wide.size_m, &[0.053, 0.048]));
        assert!(near(&wide.cells[0].rect, &[-0.0265, -0.024, 0.0265, 0.024]));
        assert_eq!(wide.points, l.points);
        // The content's centre is board (10, 7.5) mm: the first marker is up and to the left.
        let p = &l.points;
        assert_eq!(p[0].position_m, [-0.01, 0.0075]);
        assert_eq!(p[1].position_m, [0.01, 0.0075]);
        assert_eq!(p[2].position_m, [0.0, -0.0075]);
        assert_eq!((p[2].grid, p[2].id), (Some([0, 0]), Some(2)));
        // Every ring is centred on its marker's point.
        for r in &l.rings {
            assert!(p.iter().any(|q| q.position_m == r.center));
        }
        // An all-ones word leaves the band paper: two full rings; all zeros, one wide one.
        let of = |i: usize| -> Vec<&RingSector> {
            l.rings
                .iter()
                .filter(|r| r.center == p[i].position_m)
                .collect()
        };
        assert_eq!(of(1).len(), 2);
        assert_eq!(of(2).len(), 1);
        assert_eq!(of(2)[0].radii, [0.0025, 0.0065]);
    }

    #[test]
    fn a_plain_board_draws_annuli_and_its_dots() {
        let l = print(false).layout(0.0);
        assert_eq!(l.rings.len(), 3);
        assert!(l.rings.iter().all(|r| r.radii == [0.003, 0.006]));
        assert_eq!(l.discs.len(), 1);
        assert_eq!(l.discs[0].center, [0.0, 0.0025]);
        assert!(l.points.iter().all(|p| p.id.is_none()));
    }
}
