//! A laser's stripe on a target as a camera sees it ([`Session::laser_stripe`]): the studio's
//! live overlay.

use etendue_synth::gt::{VisibilitySpec, project_points};
use etendue_synth::laser::{StripeSurface, stripe};
use etendue_synth::laser_cover::LaserCover;
use nalgebra::{Isometry3, Point3};
use wasm_bindgen::prelude::*;

use crate::{Error, EtendueScene, Result, Session, iso3_from_wire, js_error};

impl Session {
    /// Laser `laser_id`'s stripe on target `target_id` as camera `camera_id`
    /// sees it, all three placed in the world: flat `[u0, v0, …]` along the
    /// stripe (1 mm apart on the target), `NaN, NaN` where the camera does not
    /// see it or the stripe breaks (a PuzzlePole's two arcs). Empty if the
    /// laser misses the target or the target has no printed surface.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for an unknown camera, laser or target, or a laser
    /// out of range.
    pub fn laser_stripe(
        &self,
        camera_id: &str,
        world_se3_camera: &Isometry3<f64>,
        laser_id: &str,
        world_se3_laser: &Isometry3<f64>,
        target_id: &str,
        world_se3_target: &Isometry3<f64>,
    ) -> Result<Vec<f64>> {
        const SPACING_M: f64 = 1e-3;
        let index = self.camera_index(camera_id)?;
        let laser = self
            .scene
            .lasers
            .iter()
            .find(|l| l.id == laser_id)
            .ok_or_else(|| Error::Input(format!("no laser `{laser_id}`")))?;
        let target = self.target(target_id)?;
        let Some(surface) = StripeSurface::of(&target.geometry) else {
            return Ok(Vec::new());
        };
        let input = |e: etendue_synth::Error| Error::Input(e.to_string());
        // Under a cover the line is where the cover scatters it (its top face, or the pattern
        // seen through the glass), as the ground truth has it.
        let cover = match surface {
            StripeSurface::Plane(extent) => {
                LaserCover::of(target).map_err(input)?.map(|c| (c, extent))
            }
            StripeSurface::Cylinder { .. } => None,
        };
        let (points, seen) = match cover {
            Some((cover, extent)) => {
                let points = cover
                    .stripe(laser, world_se3_laser, world_se3_target, extent, SPACING_M)
                    .map_err(input)?
                    .points;
                let eye =
                    world_se3_target.inverse() * Point3::from(world_se3_camera.translation.vector);
                let seen = cover.seen(&eye, &points).map_err(input)?;
                (points, seen)
            }
            None => {
                let points = stripe(laser, world_se3_laser, world_se3_target, surface, SPACING_M)
                    .map_err(input)?;
                (points.clone(), points)
            }
        };
        let projected = project_points(
            &self.cameras[index],
            self.scene.cameras[index].resolution,
            world_se3_camera,
            world_se3_target,
            &seen,
            &VisibilitySpec { margin_px: 0.0 },
            -0.5,
        );
        let mut out = Vec::with_capacity(2 * projected.len());
        for (i, p) in projected.iter().enumerate() {
            if i > 0 && (points[i].xyz() - points[i - 1].xyz()).norm() > 2.5 * SPACING_M {
                out.extend([f64::NAN, f64::NAN]);
            }
            match (p.visible(), p.pixel) {
                (true, Some([u, v])) => out.extend([u, v]),
                _ => out.extend([f64::NAN, f64::NAN]),
            }
        }
        Ok(out)
    }
}

#[wasm_bindgen]
impl EtendueScene {
    /// A laser's stripe on a target seen by a camera (`NaN` where not seen
    /// or broken). Poses are `[qx, qy, qz, qw, tx, ty, tz]`. See
    /// [`Session::laser_stripe`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind: "input"`.
    #[wasm_bindgen(js_name = laserStripe)]
    pub fn laser_stripe(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        laser_id: &str,
        world_se3_laser: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
    ) -> std::result::Result<Vec<f64>, JsValue> {
        let camera = iso3_from_wire(world_se3_camera).map_err(|e| js_error(&e))?;
        let laser = iso3_from_wire(world_se3_laser).map_err(|e| js_error(&e))?;
        let target = iso3_from_wire(world_se3_target).map_err(|e| js_error(&e))?;
        self.inner
            .laser_stripe(camera_id, &camera, laser_id, &laser, target_id, &target)
            .map_err(|e| js_error(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::robots_json;

    #[test]
    fn each_camera_sees_its_lasers_stripe() {
        let s = Session::load(
            include_str!("../../../examples/rig3_laser_ur5e/scene.json"),
            &robots_json("ur5e"),
        )
        .unwrap();
        let baked = s
            .bake(include_str!(
                "../../../examples/rig3_laser_ur5e/scenario.json"
            ))
            .unwrap();
        let k = baked.capture_indices().next().unwrap();
        let at = |f: &str| {
            baked.samples[k].world_se3_frame[baked.frames.iter().position(|x| x == f).unwrap()]
        };
        for i in 0..3 {
            let (camera, laser) = (format!("rig_cam{i}"), format!("rig_laser{i}"));
            let uv = s
                .laser_stripe(
                    &camera,
                    &at(&camera),
                    &laser,
                    &at(&laser),
                    "board",
                    &at("board"),
                )
                .unwrap();
            let seen = uv.chunks(2).filter(|p| p[0].is_finite()).count();
            // The board is 200 mm wide; the stripe crosses it at 1 mm spacing.
            assert!(seen > 100, "{camera}: {seen} stripe points");
        }
        assert!(matches!(
            s.laser_stripe(
                "rig_cam0",
                &at("rig_cam0"),
                "nope",
                &at("rig_cam0"),
                "board",
                &at("board")
            ),
            Err(Error::Input(_))
        ));
    }

    /// Under a clear cover the overlay is the line on the pattern, seen through the glass:
    /// the ground truth's pixels, off the top-face model's.
    #[test]
    fn a_covered_target_s_stripe_is_the_ground_truth_s() {
        let scene = |finish: &str| {
            let mut v: serde_json::Value =
                serde_json::from_str(include_str!("../../../examples/laser_ur5e/scene.json"))
                    .unwrap();
            v["targets"][0]["surface"] = serde_json::json!({
                "white_reflectance": 0.8, "black_reflectance": 0.05,
                "cover": {"thickness_m": 0.00155, "finish": {"type": finish}}
            });
            if finish == "anti_glare" {
                v["targets"][0]["surface"]["cover"]["finish"]["lobe_fwhm_rad"] = 0.2.into();
            }
            Session::load(&v.to_string(), &robots_json("ur5e")).unwrap()
        };
        let (clear, matte) = (scene("clear"), scene("anti_glare"));
        let baked = clear
            .bake(include_str!("../../../examples/laser_ur5e/scenario.json"))
            .unwrap();
        let k = baked.capture_indices().next().unwrap();
        let at = |f: &str| {
            baked.samples[k].world_se3_frame[baked.frames.iter().position(|x| x == f).unwrap()]
        };
        let (camera, laser, target) = (
            clear.scene().cameras[0].id.clone(),
            clear.scene().lasers[0].id.clone(),
            clear.scene().targets[0].id.clone(),
        );
        let overlay = |s: &Session| {
            s.laser_stripe(
                &camera,
                &at(&camera),
                &laser,
                &at(&laser),
                &target,
                &at(&target),
            )
            .unwrap()
        };
        // The ground truth of the same capture, at the overlay's 1 mm spacing and
        // pixel-centre convention.
        let cover = LaserCover::of(&clear.scene().targets[0]).unwrap().unwrap();
        let extent = clear.scene().targets[0].geometry.extent_m().unwrap();
        let points = cover
            .stripe(
                &clear.scene().lasers[0],
                &at(&laser),
                &at(&target),
                extent,
                1e-3,
            )
            .unwrap()
            .points;
        let eye = at(&target).inverse() * Point3::from(at(&camera).translation.vector);
        let model = clear.scene().cameras[0].params.build().unwrap();
        let truth: Vec<[f64; 2]> = cover
            .seen(&eye, &points)
            .unwrap()
            .iter()
            .map(|p| {
                let px = model
                    .project_point(&(at(&camera).inverse() * at(&target) * p.xyz()))
                    .unwrap();
                [px.x, px.y]
            })
            .collect();
        let (on_pattern, on_top) = (overlay(&clear), overlay(&matte));
        let mut seen = 0;
        for (uv, t) in on_pattern.chunks(2).zip(&truth) {
            if uv[0].is_finite() {
                assert!((uv[0] - t[0]).abs() < 1e-9 && (uv[1] - t[1]).abs() < 1e-9);
                seen += 1;
            }
        }
        assert!(seen > 50, "{seen} stripe points");
        let finite = |uv: &[f64]| -> Vec<[f64; 2]> {
            uv.chunks(2)
                .filter(|p| p[0].is_finite())
                .map(|p| [p[0], p[1]])
                .collect()
        };
        let (a, b) = (finite(&on_pattern), finite(&on_top));
        let (s, e, p) = (b[0], b[b.len() - 1], a[a.len() / 2]);
        let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
        let off = ((p[0] - s[0]) * dy - (p[1] - s[1]) * dx).abs() / dx.hypot(dy);
        assert!(
            off > 0.05,
            "the line moved {off} px off the top-face model's"
        );
    }
}
