//! Where a camera sees the lights mirrored in the target's front: the points of each light,
//! reflected in the mirroring plane, whose line of sight from the camera crosses the pattern.
//!
//! A mirrored ray traced from each marker alone would miss a narrow light whose image falls
//! between markers.

use etendue_core::radiometry::mirror::EmitterShape;
use nalgebra::{Isometry3, Point3, Vector3};

use crate::cell::Light;

/// Points of a flat light in its frame: its middle, its edges (where a step is) and its ramps'
/// middles.
pub(crate) fn points(shape: &EmitterShape) -> Vec<Point3<f64>> {
    match shape {
        EmitterShape::Rectangle { size_m: [w, h] } => {
            let mut out = vec![Point3::origin()];
            for i in 0..12 {
                let t = f64::from(i) / 12.0 - 0.5;
                out.extend(
                    [(t, -0.5), (0.5, t), (-t, 0.5), (-0.5, -t)]
                        .map(|(a, b)| Point3::new(a * w, b * h, 0.0)),
                );
            }
            out
        }
        EmitterShape::Annulus {
            inner_m,
            outer_m,
            taper_m,
        } => [
            *inner_m,
            inner_m + 0.5 * taper_m[0],
            0.5 * (inner_m + outer_m),
            outer_m - 0.5 * taper_m[1],
            *outer_m,
        ]
        .into_iter()
        .flat_map(|r| {
            (0..24).map(move |k| {
                let (s, c) = libm::sincos(std::f64::consts::TAU * f64::from(k) / 24.0);
                Point3::new(r * c, r * s, 0.0)
            })
        })
        .collect(),
        _ => Vec::new(),
    }
}

/// The points of the mirroring plane (target frame, `z = lift`) at which `eye` sees the points of
/// `lights` mirrored, inside `extent = [x0, y0, x1, y1]` widened by `margin`.
pub(crate) fn mirror_images(
    lights: &[Light],
    eye: &Point3<f64>,
    world_se3_target: &Isometry3<f64>,
    lift: f64,
    [x0, y0, x1, y1]: [f64; 4],
    margin: f64,
) -> Vec<[f64; 2]> {
    let n = world_se3_target.rotation * Vector3::z();
    let top = world_se3_target * Point3::new(0.0, 0.0, lift);
    let height = |p: &Point3<f64>| (p - top).dot(&n);
    if height(eye) <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for light in lights {
        let e = &light.emitter;
        if e.radiance <= 0.0 {
            continue;
        }
        let shines = e.world_se3_light.rotation * Vector3::z();
        for p in points(&e.shape) {
            let p = e.world_se3_light * p;
            let h = height(&p);
            if h <= 0.0 {
                continue;
            }
            let d = p - n * (2.0 * h) - eye;
            let toward = d.dot(&n);
            if toward.abs() < 1e-12 {
                continue;
            }
            let t = -height(eye) / toward;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let hit = eye + d * t;
            let q = world_se3_target.inverse_transform_point(&hit);
            if (x0 - margin..=x1 + margin).contains(&q.x)
                && (y0 - margin..=y1 + margin).contains(&q.y)
                && shines.dot(&(hit - p).normalize()) > 1e-6
            {
                out.push([q.x, q.y]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use etendue_core::radiometry::mirror::Emitter;
    use nalgebra::{Translation3, UnitQuaternion};

    use super::*;

    #[test]
    fn a_panel_is_mirrored_where_its_image_lands_on_the_pattern() {
        // A target 0.2 m above the eye, facing down: the eye sees the plane z = 0 mirrored at
        // half its distance from the axis.
        let target = Isometry3::from_parts(
            Translation3::new(0.0, 0.0, 0.2),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
        );
        let images = |x: f64, margin: f64| {
            let light = Light {
                id: "panel".into(),
                power_w: 1.0,
                emitter: Emitter::new(
                    Isometry3::translation(x, 0.0, 0.0),
                    1.0,
                    EmitterShape::rectangle([0.01, 0.01]),
                ),
            };
            mirror_images(
                &[light],
                &Point3::origin(),
                &target,
                0.0,
                [-0.05, -0.05, 0.05, 0.05],
                margin,
            )
            .len()
        };
        assert_eq!(images(0.08, 0.0), 49);
        assert_eq!(images(0.12, 0.0), 0);
        assert_eq!(images(0.12, 0.02), 49);
    }
}
