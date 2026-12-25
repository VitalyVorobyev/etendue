//! Ring-grid prints (P24c): a scene's `board` ring grids as the `ringgrid` crate prints them.
//!
//! Only `ringgrid` knows a ring grid's marker positions and codewords, and it runs on the
//! detectors' nalgebra (ADR 0001 amendment of 2026-10-19), which only this crate may reach. This
//! module builds the [`TargetLayout`] exactly as calibration-rs's detector does
//! (`vision-calibration-detect`'s `RinggridConfig::board_layout`: metres to `f32` millimetres,
//! `(m · 1000) as f32`, the same constructor per lattice and coding), and hands etendue-synth a
//! plain-data [`RingPrint`] to draw and take its ground truth from.
//!
//! The codewords come from ringgrid's public decoder: [`decode_word`] reports the stored
//! codeword of the id it matches, and every stored codeword matches its own id at distance 0.
//! A scan of the 16-bit words therefore finds every id's codeword, and nothing is restated here.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};
use etendue_scene::{SceneSpec, TargetGeometry};
use etendue_synth::ringgrid::{RingMarker, RingPrint, TargetPrints};
use ringgrid::codebook::decode_word;
use ringgrid::{CodebookProfile, MarkerCoding, OriginDots, TargetLayout};
use vision_calibration_dataset::{RinggridCodingSpec, RinggridLatticeSpec, TargetSpec};

/// The prints of `scene`'s ring-grid targets, by target id.
///
/// # Errors
///
/// If a ring grid is one ringgrid refuses (calibration-rs's detector would refuse it too), or a
/// plain one without origin dots.
pub fn of_scene(scene: &SceneSpec) -> Result<TargetPrints> {
    let mut prints = TargetPrints::new();
    for target in &scene.targets {
        if let TargetGeometry::Board { board } = &target.geometry
            && let Some(print) = ring_print(board)?
        {
            prints.insert(target.id.clone(), print);
        }
    }
    Ok(prints)
}

/// The print of a `board` ring grid; `None` for another board.
///
/// # Errors
///
/// As [`of_scene`].
pub fn ring_print(board: &TargetSpec) -> Result<Option<RingPrint>> {
    let TargetSpec::Ringgrid {
        pitch_m,
        rows,
        long_row_cols,
        marker_outer_radius_m,
        marker_inner_radius_m,
        marker_ring_width_m,
        lattice,
        coding,
        ..
    } = board
    else {
        return Ok(None);
    };
    // calibration-rs's conversion, verbatim.
    let mm = |m: f64| (m * 1000.0) as f32;
    let (pitch, outer, inner, width) = (
        mm(*pitch_m),
        mm(*marker_outer_radius_m),
        mm(*marker_inner_radius_m),
        mm(*marker_ring_width_m),
    );
    let (rows, cols) = (*rows as usize, *long_row_cols as usize);
    let layout = match (lattice, coding) {
        (RinggridLatticeSpec::Hex, RinggridCodingSpec::Coded) => {
            TargetLayout::coded_hex(pitch, rows, cols, outer, inner, width)
        }
        (RinggridLatticeSpec::Rect, RinggridCodingSpec::Coded) => {
            TargetLayout::coded_rect(pitch, rows, cols, outer, inner, width)
        }
        (RinggridLatticeSpec::Hex, RinggridCodingSpec::Plain { origin_dots: true }) => {
            TargetLayout::plain_hex(pitch, rows, cols, outer, inner, OriginDots::Auto)
        }
        (RinggridLatticeSpec::Rect, RinggridCodingSpec::Plain { origin_dots: true }) => {
            TargetLayout::plain_rect(pitch, rows, cols, outer, inner, OriginDots::Auto)
        }
        (_, RinggridCodingSpec::Plain { origin_dots: false }) => {
            bail!("a plain ring grid without origin dots carries no board coordinates")
        }
        _ => bail!("a ring grid this version of etendue does not know"),
    }
    .map_err(|e| anyhow!("invalid ring grid: {e}"))?;
    Ok(Some(print_of(&layout, f64::from(pitch))?))
}

/// The print of a ringgrid layout of lattice pitch `pitch_mm`.
fn print_of(layout: &TargetLayout, pitch_mm: f64) -> Result<RingPrint> {
    let ring = layout.ring();
    let (inner, outer) = (
        f64::from(ring.inner_radius_mm),
        f64::from(ring.outer_radius_mm),
    );
    // ringgrid's ink boundaries (`ink_radii`): stroked rings for coded markers, a filled
    // annulus for plain ones. `outer_draw_radius_mm` and `code_band_bounds_mm` are its own.
    let r3 = f64::from(layout.outer_draw_radius_mm());
    let (ink_radii_mm, words) = match layout.coding() {
        MarkerCoding::Coded16(spec) => {
            let (b, c) = layout
                .code_band_bounds_mm()
                .ok_or_else(|| anyhow!("a coded ring grid has a code band"))?;
            let max_id = layout
                .max_marker_id()
                .ok_or_else(|| anyhow!("a coded ring grid has marker ids"))?;
            let half = 0.5 * f64::from(spec.ring_width_mm);
            (
                [inner - half, f64::from(b), f64::from(c), r3],
                Some(codewords(spec.codebook_profile, max_id)?),
            )
        }
        MarkerCoding::Plain => ([inner, outer, outer, outer], None),
        _ => bail!("a ring grid's marker coding this version of etendue does not know"),
    };
    let markers = layout
        .cells()
        .iter()
        .map(|cell| {
            let code = match (&words, cell.id) {
                (Some(words), Some(id)) => Some((
                    u32::try_from(id)?,
                    *words
                        .get(&id)
                        .ok_or_else(|| anyhow!("no codeword for id {id}"))?,
                )),
                _ => None,
            };
            Ok(RingMarker {
                xy_mm: cell.xy_mm,
                coord: [cell.coord.u, cell.coord.v],
                code,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let dots_mm = layout.fiducial_dots_mm().to_vec();
    let dot_radius_mm = layout
        .fiducials()
        .map_or(0.0, |f| f64::from(f.dot_radius_mm));
    Ok(RingPrint {
        bounds_mm: bounds(&markers, r3, &dots_mm, dot_radius_mm),
        markers,
        ink_radii_mm,
        coded: words.is_some(),
        dots_mm,
        dot_radius_mm,
        pitch_mm,
    })
}

/// The drawn content: every marker to its outer ink, and the dots.
fn bounds(markers: &[RingMarker], r: f64, dots: &[[f32; 2]], dot_r: f64) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let discs = markers
        .iter()
        .map(|m| (m.xy_mm, r))
        .chain(dots.iter().map(|d| (*d, dot_r)));
    for (c, r) in discs {
        let (x, y) = (f64::from(c[0]), f64::from(c[1]));
        b = [
            b[0].min(x - r),
            b[1].min(y - r),
            b[2].max(x + r),
            b[3].max(y + r),
        ];
    }
    b
}

/// The codewords of ids `0..=max_id` of `profile`.
fn codewords(profile: CodebookProfile, max_id: usize) -> Result<BTreeMap<usize, u16>> {
    let mut words = BTreeMap::new();
    for word in 0..=u16::MAX {
        let m = decode_word(word, profile);
        if m.dist == 0
            && m.rotation == 0
            && let Some(codeword) = m.codeword
        {
            words.insert(m.id, codeword);
        }
        if words.len() > max_id && (0..=max_id).all(|id| words.contains_key(&id)) {
            return Ok(words);
        }
    }
    bail!("ringgrid's codebook has no codeword for some id up to {max_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coded_hex_print_is_ringgrids() {
        let board = TargetSpec::ringgrid(0.008, 3, 4, 0.0048, 0.0032, 0.001152);
        let print = ring_print(&board).unwrap().unwrap();
        let layout = TargetLayout::coded_hex(8.0, 3, 4, 4.8, 3.2, 1.152).unwrap();
        assert_eq!(print.markers.len(), layout.n_cells());
        for (m, cell) in print.markers.iter().zip(layout.cells()) {
            assert_eq!(m.xy_mm, cell.xy_mm);
            let (id, word) = m.code.unwrap();
            assert_eq!(Some(id as usize), cell.id);
            // The word decodes back to its id, unrotated.
            let back = decode_word(word, CodebookProfile::Base);
            assert_eq!((back.id, back.dist, back.rotation), (id as usize, 0, 0));
        }
        let r = print.ink_radii_mm;
        assert!((r[0] - (3.2 - 0.576)).abs() < 1e-6 && (r[3] - (4.8 + 0.576)).abs() < 1e-6);
        assert!(r[0] < r[1] && r[1] < r[2] && r[2] < r[3]);
    }

    #[test]
    fn the_print_is_the_scenes_extent() {
        for board in [
            TargetSpec::ringgrid(0.008, 5, 6, 0.0048, 0.0032, 0.001152),
            TargetSpec::ringgrid_rect(0.01, 3, 4, 0.004, 0.002, 0.001),
            TargetSpec::ringgrid_plain(RinggridLatticeSpec::Hex, 0.008, 7, 8, 0.0048, 0.0032),
        ] {
            let print = ring_print(&board).unwrap().unwrap();
            let extent = TargetGeometry::Board { board }.extent_m().unwrap();
            // The scene's extent is the paper: the content and half a pitch on every side.
            let paper = print.size_m().map(|d| d + print.pitch_mm / 1000.0);
            for (a, b) in paper.iter().zip(extent) {
                // ringgrid's millimetres are f32.
                assert!((a - b).abs() < 1e-6, "{a} vs {b}");
            }
        }
    }

    #[test]
    fn a_plain_rect_print_has_its_dots() {
        let board =
            TargetSpec::ringgrid_plain(RinggridLatticeSpec::Rect, 0.014, 6, 6, 0.0056, 0.0028);
        let print = ring_print(&board).unwrap().unwrap();
        assert!(!print.coded);
        assert_eq!(print.dots_mm.len(), 3);
        assert!(print.markers.iter().all(|m| m.code.is_none()));
    }
}
