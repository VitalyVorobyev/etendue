//! The ring grid a station looks at.

use etendue_core::radiometry::mirror::{Interface, Print};
use etendue_scene::{CoverFinish, TargetSpec};
use etendue_synth::ringgrid::RingPrint;
use nalgebra::{Isometry3, Point3};
use vision_calibration_core::TargetCover;

use crate::error::{Error, Result};
use crate::marker::Rings;

/// A coded ring grid and its surface.
#[derive(Debug, Clone)]
pub struct RingTarget {
    /// Its id in the scene.
    pub id: String,
    /// Marker centres in the target frame, in the print's order, metres.
    pub markers: Vec<[f64; 2]>,
    pub(crate) rings: Rings,
    pub(crate) print: Print,
    cover: Option<TargetCover>,
}

impl RingTarget {
    pub(super) fn new(target: &TargetSpec, print: &RingPrint) -> Result<Self> {
        let bad = |what: &str| Error::Unsupported(format!("target `{}`: {what}", target.id));
        if !print.coded {
            return Err(bad(
                "its rings carry no codes, and the prediction was fitted on coded ones",
            ));
        }
        let markers: Vec<[f64; 2]> = print
            .layout(0.0)
            .points
            .iter()
            .map(|p| p.position_m)
            .collect();
        if markers.is_empty() {
            return Err(bad("it has no markers"));
        }
        let surface = etendue_synth::glare::print(target.surface.as_ref());
        let cover = match surface.interface {
            Interface::Cover {
                index, thickness_m, ..
            } => Some(TargetCover::new(thickness_m, index).map_err(|e| bad(&e.to_string()))?),
            _ => None,
        };
        Ok(Self {
            id: target.id.clone(),
            markers,
            rings: Rings {
                pitch_m: print.pitch_mm * 1e-3,
                edges_m: print.ink_radii_mm.map(|r| r * 1e-3),
            },
            print: surface,
            cover,
        })
    }

    /// The least rectangle around the marker centres, `[x0, y0, x1, y1]`.
    pub(crate) fn extent(&self) -> [f64; 4] {
        self.markers.iter().fold(
            [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
            |[x0, y0, x1, y1], &[x, y]| [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
        )
    }

    /// The corners of its plate in the world: the pattern and a pitch around it.
    pub(crate) fn plate(&self, world_se3_target: &Isometry3<f64>) -> [Point3<f64>; 4] {
        let pad = self.rings.outer_ink_m() + self.rings.pitch_m;
        let [x0, y0, x1, y1] = self.extent();
        [
            [x0 - pad, y0 - pad],
            [x1 + pad, y0 - pad],
            [x1 + pad, y1 + pad],
            [x0 - pad, y1 + pad],
        ]
        .map(|[x, y]| world_se3_target * Point3::new(x, y, 0.0))
    }

    /// Where a camera centred at `eye` (target frame) sees the print point `[x, y]`: at the point
    /// of the cover's top its refracted ray leaves by.
    pub(crate) fn seen_at(&self, eye: &Point3<f64>, [x, y]: [f64; 2]) -> Point3<f64> {
        let p = Point3::new(x, y, 0.0);
        match &self.cover {
            Some(cover) if eye.z > cover.thickness_m() => cover.exit_point(eye, &p),
            _ => p,
        }
    }
}

/// Whether `target`'s cover is one the model does not take as it is (it takes every cover as
/// clear).
pub(super) fn has_matte_cover(target: &TargetSpec) -> bool {
    target
        .surface
        .as_ref()
        .and_then(|s| s.cover.as_ref())
        .is_some_and(|c| !matches!(c.finish, CoverFinish::Clear))
}
