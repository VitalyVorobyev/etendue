//! The paper a target is drawn on past its ink (P24c): ring grids, and covered targets, whose
//! cover spans their paper.

use etendue_scene::TargetSpec;

use crate::board::{BoardLayout, Cell, Surface};
use crate::ringgrid::RingPrint;

/// How much paper a target needs past its ink on every side, metres.
///
/// - A ring grid (`print`): half its pitch, so the outer markers border paper (the `ringgrid`
///   crate prints none around them, and the scene's extent includes it); under a cover, at least
///   three cover thicknesses.
/// - Another covered target: three cover thicknesses. Its cover's footprint is its paper's, so
///   the slab's polished sides stay that far from the pattern: a ray at 60° in the glass (past
///   the critical angle) travels under two thicknesses across a slab, and calibration-rs's
///   `TargetCover` takes the slab as unbounded. A print with that much paper already is drawn
///   as it is ([`framed`]).
/// - Any other target: none.
#[must_use]
pub fn paper_margin_m(target: &TargetSpec, print: Option<&RingPrint>) -> f64 {
    let cover = target
        .surface
        .as_ref()
        .and_then(|s| s.cover.as_ref())
        .map_or(0.0, |c| 3.0 * c.thickness_m);
    match print {
        Some(p) => (0.5e-3 * p.pitch_mm).max(cover),
        None => cover,
    }
}

/// Half the extent of the paper a flat target is drawn on, along its frame's x and y (the print
/// is centred on the frame's origin in its `z = 0` plane, facing +Z), m: the paper the render
/// draws ([`paper_margin_m`]). `None` for a target drawn on another surface (a pole) or drawn
/// from its geometry alone.
///
/// # Errors
///
/// As [`crate::board::layout`].
pub fn flat_half_size_m(
    target: &TargetSpec,
    print: Option<&RingPrint>,
) -> crate::Result<Option<[f64; 2]>> {
    let margin = paper_margin_m(target, print);
    let layout = match print {
        Some(p) => Some(p.layout(margin)),
        None => crate::board::layout(&target.geometry)?.map(|l| framed(l, margin)),
    };
    Ok(layout
        .filter(|l| matches!(l.surface, Surface::Plane))
        .map(|l| [l.size_m[0] / 2.0, l.size_m[1] / 2.0]))
}

/// `layout` with paper added around its cells so that at least `margin_m` of it lies past its
/// ink on every side: a frame as wide as the narrowest side falls short. A layout with enough
/// paper, none to frame (no ink), or that is not planar is returned as it is.
#[must_use]
pub fn framed(mut layout: BoardLayout, margin_m: f64) -> BoardLayout {
    if !matches!(layout.surface, Surface::Plane) {
        return layout;
    }
    let grow = |r: [f64; 4], q: [f64; 4]| {
        [
            r[0].min(q[0]),
            r[1].min(q[1]),
            r[2].max(q[2]),
            r[3].max(q[3]),
        ]
    };
    let empty = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let paper = layout.cells.iter().fold(empty, |r, c| grow(r, c.rect));
    let ink = layout
        .cells
        .iter()
        .filter(|c| c.dark)
        .map(|c| c.rect)
        .chain(layout.discs.iter().map(|d| {
            let ([x, y], r) = (d.center, d.radius);
            [x - r, y - r, x + r, y + r]
        }))
        .chain(layout.rings.iter().map(|g| {
            let ([x, y], r) = (g.center, g.radii[1]);
            [x - r, y - r, x + r, y + r]
        }))
        .fold(empty, grow);
    if ink[0] > ink[2] {
        return layout;
    }
    let have = (ink[0] - paper[0])
        .min(ink[1] - paper[1])
        .min(paper[2] - ink[2])
        .min(paper[3] - ink[3]);
    let m = margin_m - have;
    if m <= 0.0 {
        return layout;
    }
    let [x0, y0, x1, y1] = paper;
    for rect in [
        [x0 - m, y0 - m, x0, y1 + m],
        [x1, y0 - m, x1 + m, y1 + m],
        [x0, y0 - m, x1, y0],
        [x0, y1, x1, y1 + m],
    ] {
        layout.cells.push(Cell { rect, dark: false });
    }
    layout.size_m = [layout.size_m[0] + 2.0 * m, layout.size_m[1] + 2.0 * m];
    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::{CoverFinish, CoverSpec, SurfaceSpec, TargetGeometry};

    #[test]
    fn paper_is_added_only_where_the_ink_comes_too_close() {
        let ink = |rect| Cell { rect, dark: true };
        let layout = BoardLayout {
            surface: crate::board::Surface::Plane,
            size_m: [0.1, 0.06],
            cells: vec![
                Cell {
                    rect: [-0.05, -0.03, 0.05, 0.03],
                    dark: false,
                },
                ink([-0.048, -0.02, 0.0, 0.0]),
            ],
            discs: Vec::new(),
            rings: Vec::new(),
            points: Vec::new(),
        };
        // 2 mm of paper on the left: a 5 mm margin adds 3 mm all round.
        let wide = framed(layout.clone(), 0.005);
        assert_eq!(wide.cells.len(), 6);
        assert!((wide.size_m[0] - 0.106).abs() < 1e-15 && (wide.size_m[1] - 0.066).abs() < 1e-15);
        let rects: Vec<[f64; 4]> = wide.cells[2..].iter().map(|c| c.rect).collect();
        assert!(
            rects
                .iter()
                .all(|r| r[0] >= -0.053 - 1e-15 && r[2] <= 0.053 + 1e-15)
        );
        assert!(wide.cells[2..].iter().all(|c| !c.dark));
        // Enough paper already, or no ink: unchanged.
        assert_eq!(framed(layout.clone(), 0.002).cells.len(), 2);
        let mut blank = layout;
        blank.cells.truncate(1);
        assert_eq!(framed(blank, 0.005).cells.len(), 1);
    }

    #[test]
    fn a_covered_target_keeps_three_thicknesses_of_paper() {
        let mut target = TargetSpec {
            id: "t".into(),
            parent: etendue_scene::FrameRef::from(etendue_scene::WORLD),
            parent_se3_self: nalgebra::Isometry3::identity(),
            geometry: TargetGeometry::Rectangle {
                width: 0.2,
                height: 0.1,
            },
            surface: None,
            housing: None,
            display: None,
        };
        assert_eq!(paper_margin_m(&target, None), 0.0);
        target.surface = Some(SurfaceSpec {
            white_reflectance: 0.6,
            black_reflectance: 0.05,
            specular: None,
            cover: Some(CoverSpec {
                thickness_m: 0.0016,
                refractive_index: 1.5,
                finish: CoverFinish::Clear,
                laser_scatter: None,
            }),
        });
        assert!((paper_margin_m(&target, None) - 0.0048).abs() < 1e-15);
    }
}
