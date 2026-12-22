//! Where a cell leaves the range the prediction was checked in against renders: a soft light
//! table in an open room, and a closed 1 m white box lit by four narrow strips that face its
//! ceiling, with or without a dark disc on its floor; 6.9 to 40 W of light in all.

use etendue_core::radiometry::mirror::EmitterShape;
use nalgebra::Vector3;

use crate::cell::Cell;

/// The largest veil step among the checked cells, as a share of a marker's contrast.
pub(crate) const STEP_SHARE: f64 = 0.37;

const FACES: [&str; 6] = [
    "wall x−",
    "wall x+",
    "wall y−",
    "wall y+",
    "floor",
    "ceiling",
];

/// What of `cell` the prediction was not checked for, one sentence each (none: within the range).
#[must_use]
pub fn outside_validated(cell: &Cell) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(e) = &cell.enclosure {
        for (rho, name) in e.cavity.reflectance.iter().zip(FACES) {
            match rho {
                None => out.push(format!("the {name} is open")),
                Some(r) if (r - 0.9).abs() > 0.1 => {
                    out.push(format!("the {name} reflects {r:.2}, not about 0.9"));
                }
                Some(_) => {}
            }
        }
    }
    for l in cell.lights.iter().filter(|l| l.power_w > 0.0) {
        let up = (l.emitter.world_se3_light.rotation * Vector3::z()).z;
        match l.emitter.shape {
            EmitterShape::Annulus { .. } if cell.enclosure.is_some() => {
                out.push(format!("`{}` is a light table inside an enclosure", l.id));
            }
            EmitterShape::Annulus { .. } if up < 0.98 => {
                out.push(format!("`{}` is a light table that does not face up", l.id));
            }
            EmitterShape::Rectangle { size_m: [w, h] } => {
                if up < 0.98 || cell.enclosure.is_none() {
                    out.push(format!("`{}` shines on the target, not at a ceiling", l.id));
                }
                if w.min(h) > 0.05 {
                    out.push(format!("`{}` is a wide panel, not a narrow strip", l.id));
                }
            }
            _ => {}
        }
    }
    let power = cell.radiant_power_w();
    if !(5.0..=45.0).contains(&power) {
        out.push(format!("the lights give {power:.1} W, not 7 to 40 W"));
    }
    out
}
