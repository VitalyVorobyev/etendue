//! The layout nearest a rig as built: the symmetric design its units are a build of.
//!
//! A library rig holds a [`RigLayout`] (what its editors show); a rig read from a calibration
//! has units instead. The layout fitted here is their mean, in the symmetric frame
//! ([`super::frame`]): the cameras' mean distance from the axis and mean tilt, the first
//! camera's model for every position, the image +X by the closest of the layout's choices, and
//! for lasers the mean emitter radius and trace distance. It describes the rig; the units as
//! built are what the rig expands to.

use etendue_scene::{BuiltCamera, BuiltLaser, CameraTemplate, ImageX, LaserLayout, RigLayout};
use nalgebra::Vector3;

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    if n == 0 { 0.0 } else { sum / n as f64 }
}

/// The layout of `cameras` and `lasers` (in the symmetric rig frame); `mid_range_m` is the
/// working distance of cameras that do not converge.
///
/// # Panics
///
/// Without a camera.
#[must_use]
pub fn nominal(cameras: &[BuiltCamera], lasers: &[BuiltLaser], mid_range_m: f64) -> RigLayout {
    let at = |c: &BuiltCamera| c.rig_se3_camera.translation.vector;
    let count = cameras.len();
    let radius = if count == 1 {
        0.0
    } else {
        mean(cameras.iter().map(|c| at(c).x.hypot(at(c).y)))
    };
    let tilt = mean(cameras.iter().map(|c| {
        (c.rig_se3_camera.rotation * Vector3::z())
            .z
            .clamp(-1.0, 1.0)
            .acos()
    }));
    // Where the axes meet the rig's axis.
    let crossing = radius / tilt.tan();
    let working_distance = if tilt > 1e-3 && crossing.is_finite() && crossing > 0.0 {
        crossing
    } else {
        mid_range_m
    };
    // The image +X against the tangential and the radial directions.
    let (mut tangential, mut radial) = (0.0, 0.0);
    for c in cameras {
        let p = at(c);
        let r = p.x.hypot(p.y);
        if r < 1e-9 {
            continue;
        }
        let x = c.rig_se3_camera.rotation * Vector3::x();
        tangential += (-p.y * x.x + p.x * x.y) / r;
        radial += (p.x * x.x + p.y * x.y) / r;
    }
    let image_x = if tangential.abs() >= radial.abs() {
        if tangential >= 0.0 {
            ImageX::Tangential
        } else {
            ImageX::TangentialCw
        }
    } else {
        ImageX::Radial
    };
    let first = &cameras[0];
    let laser_layout = lasers.first().map(|l0| {
        let trace = |l: &BuiltLaser| {
            let n = l.rig_se3_laser.rotation * Vector3::x();
            let offset = n.dot(&l.rig_se3_laser.translation.vector);
            ((offset - n.z * working_distance) / n.x.hypot(n.y)).abs()
        };
        LaserLayout {
            radius_m: mean(lasers.iter().map(|l| {
                let p = l.rig_se3_laser.translation.vector;
                p.x.hypot(p.y)
            })),
            azimuth_rad: 0.0,
            aim_radius_m: Some(mean(lasers.iter().map(trace))),
            camera_se3_laser: None,
            fan_half_angle: mean(lasers.iter().map(|l| l.fan_half_angle)),
            fan_length: mean(lasers.iter().map(|l| l.fan_length)),
            wavelength_nm: l0.wavelength_nm,
            beam_waist_m: l0.beam_waist_m,
            waist_distance_m: l0.waist_distance_m,
            power_w: l0.power_w,
        }
    });
    RigLayout {
        count: count as u32,
        radius_m: radius,
        phase_rad: if count == 1 {
            0.0
        } else {
            at(first).y.atan2(at(first).x)
        },
        working_distance_m: working_distance,
        tilt_rad: Some(tilt),
        image_x,
        camera: CameraTemplate {
            params: first.params.clone(),
            resolution: first.resolution,
            optics: first.optics.clone(),
        },
        lasers: laser_layout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::{LibraryItem, RigDesign};

    fn example(name: &str) -> RigDesign {
        let path = format!(
            "{}/../../examples/library/rigs/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let item: LibraryItem =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        item.rig.unwrap()
    }

    /// A layout's own units give the layout back.
    #[test]
    fn the_units_of_a_layout_fit_that_layout() {
        for name in ["ring6_laser", "ring6_laser_long", "ring3", "ring3_laser"] {
            let design = example(name);
            let (cameras, lasers) = design.expand("rig");
            let cameras: Vec<BuiltCamera> = cameras
                .into_iter()
                .map(|c| BuiltCamera {
                    rig_se3_camera: c.parent_se3_self,
                    params: c.params,
                    resolution: c.resolution,
                    optics: c.optics,
                })
                .collect();
            let lasers: Vec<BuiltLaser> = lasers
                .into_iter()
                .map(|l| BuiltLaser {
                    rig_se3_laser: l.parent_se3_self,
                    fan_half_angle: l.fan_half_angle,
                    fan_length: l.fan_length,
                    wavelength_nm: l.wavelength_nm,
                    beam_waist_m: l.beam_waist_m,
                    waist_distance_m: l.waist_distance_m,
                    power_w: l.power_w,
                })
                .collect();
            let fitted = nominal(&cameras, &lasers, 0.3);
            let want = &design.layout;
            assert_eq!(fitted.count, want.count, "{name}");
            assert_eq!(fitted.image_x, want.image_x, "{name}");
            assert!((fitted.radius_m - want.radius_m).abs() < 1e-12, "{name}");
            assert!(
                (fitted.tilt_rad.unwrap() - want.tilt()).abs() < 1e-12,
                "{name}"
            );
            assert!(fitted.phase_rad.abs() < 1e-12, "{name}");
            fitted.validate().unwrap();
            match (&fitted.lasers, &want.lasers) {
                (Some(f), Some(w)) => {
                    assert!((f.radius_m - w.radius_m).abs() < 1e-12, "{name}");
                    // A mean of six: 0.4 comes back an ulp short.
                    assert!((f.fan_length - w.fan_length).abs() < 1e-12, "{name}");
                }
                (None, None) => {}
                _ => panic!("{name}: lasers"),
            }
        }
        // The hexagon's lines, where the layout aims them: its working distance is not where the
        // tilted axes meet, so the trace is read at the fitted distance.
        let design = example("ring6_laser");
        let aim = design.layout.lasers.as_ref().unwrap();
        let slope = (aim.radius_m - aim.aim_radius_m.unwrap()) / design.layout.working_distance_m;
        let (_, lasers) = design.expand("rig");
        let n = lasers[0].parent_se3_self.rotation * Vector3::x();
        assert!((n.z.abs() / n.x.hypot(n.y) - slope).abs() < 1e-12);
    }

    #[test]
    fn one_camera_is_a_mono_layout() {
        let mut design = example("ring3");
        design.layout.count = 1;
        design.layout.radius_m = 0.0;
        design.layout.tilt_rad = Some(0.0);
        let (cameras, _) = design.expand("rig");
        let cameras: Vec<BuiltCamera> = cameras
            .into_iter()
            .map(|c| BuiltCamera {
                rig_se3_camera: c.parent_se3_self,
                params: c.params,
                resolution: c.resolution,
                optics: c.optics,
            })
            .collect();
        let fitted = nominal(&cameras, &[], 0.25);
        assert_eq!((fitted.count, fitted.radius_m), (1, 0.0));
        assert_eq!(fitted.working_distance_m, 0.25);
        fitted.validate().unwrap();
    }
}
