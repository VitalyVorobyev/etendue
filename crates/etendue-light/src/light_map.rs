//! Where on the target the light falls: its irradiance over the print, capture by capture.

use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};

use crate::solve::SolvedCell;
use crate::station::Station;

/// Points along the print's longer side.
const LONG_SIDE: usize = 24;

/// The irradiance over the print at one capture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LightMap {
    /// Points along the print's x and y.
    pub size: [usize; 2],
    /// The print's width and height, metres.
    pub extent_m: [f64; 2],
    /// Irradiance at the cells' centres, W/m²: row by row from the print's top, left to right as
    /// one looks at it.
    pub irradiance: Vec<f64>,
}

/// The maps of `station`, `solved` holding its cells (one, or one per capture).
pub(crate) fn light_maps(station: &Station, solved: &[SolvedCell]) -> Vec<LightMap> {
    let pad = station.target.rings.outer_ink_m();
    let [x0, y0, x1, y1] = station.target.extent();
    let (left, top) = (x0 - pad, y1 + pad);
    let extent_m = [x1 - x0 + 2.0 * pad, y1 - y0 + 2.0 * pad];
    let step = extent_m[0].max(extent_m[1]) / LONG_SIDE as f64;
    let size = extent_m.map(|e| ((e / step).round() as usize).max(1));
    station
        .captures
        .iter()
        .enumerate()
        .map(|(k, capture)| {
            let cell = solved.get(k).unwrap_or(&solved[0]);
            let pose = &capture.world_se3_target;
            let normal = pose.rotation * Vector3::z();
            let shade = cell.disc_shading(&station.target.plate(pose));
            let irradiance = (0..size[0] * size[1])
                .map(|i| {
                    let at = |n: usize, axis: usize| {
                        (n as f64 + 0.5) / size[axis] as f64 * extent_m[axis]
                    };
                    let (x, y) = (left + at(i % size[0], 0), top - at(i / size[0], 1));
                    let p = pose * Point3::new(x, y, 0.0);
                    cell.direct(&p, &normal) + cell.returned(&p, &normal, &shade)
                })
                .collect();
            LightMap {
                size,
                extent_m,
                irradiance,
            }
        })
        .collect()
}
