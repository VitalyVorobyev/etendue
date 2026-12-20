//! The mirror-footprint glare criterion in the session (`etendue_synth::glare`, P27): where a
//! camera sees a light mirrored in a target's cover, and the contrast the veil leaves, for the
//! studio to draw while poses and the light change. Given the frames, the walls of an enclosure
//! solved for them (`Session::solve_cell`) enter its contrast tier.

use etendue_core::radiometry::mirror::{Glare, Options};
use nalgebra::Isometry3;
use wasm_bindgen::prelude::*;

use crate::light_field::Frames;
use crate::{Error, EtendueScene, Result, Session, iso3_from_wire, js_error, json_text, parse};

impl Session {
    /// The criterion of camera `camera_id` at `world_se3_camera` (its projection frame, as baked)
    /// on target `target_id` under light `light_id`, each at its world pose; `options` as
    /// `etendue_core::radiometry::mirror::Options`. With `frames` (every frame's world pose by
    /// name), the walls of the kept enclosure solve enter tier 3 when it is the scene's at them
    /// (`etendue_synth::glare::view_in_cell`).
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for an unknown id, a light that is not an annulus or an area light, a
    /// target that is not planar, or a frame without a pose.
    pub fn mirror_glare(
        &self,
        (camera_id, world_se3_camera): (&str, Isometry3<f64>),
        (target_id, world_se3_target): (&str, Isometry3<f64>),
        (light_id, world_se3_light): (&str, Isometry3<f64>),
        options: &Options,
        frames: Option<&Frames>,
    ) -> Result<Glare> {
        let cell = match frames {
            Some(frames) => self.solved_cell(frames)?.1,
            None => None,
        };
        etendue_synth::glare::view_in_cell(
            &self.scene,
            &self.cameras,
            (camera_id, world_se3_camera),
            (target_id, world_se3_target),
            (light_id, world_se3_light),
            options,
            cell,
        )
        .map_err(|e| Error::Input(e.to_string()))
    }
}

#[wasm_bindgen]
impl EtendueScene {
    /// The glare criterion of a camera on a target under a light, as JSON text; poses are
    /// `[qx, qy, qz, qw, tx, ty, tz]`, `options_json` the criterion's options (`{}` for the
    /// defaults), `frames_json` (optional) every frame's world pose by name. See
    /// [`Session::mirror_glare`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind`.
    #[wasm_bindgen(js_name = mirrorGlare)]
    #[allow(clippy::too_many_arguments)]
    pub fn mirror_glare(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
        light_id: &str,
        world_se3_light: &[f64],
        options_json: &str,
        frames_json: Option<String>,
    ) -> std::result::Result<String, JsValue> {
        let run = || -> Result<Glare> {
            let options: Options = parse("glare options", options_json)?;
            let frames: Option<Frames> = frames_json
                .as_deref()
                .map(|f| parse("frames", f))
                .transpose()?;
            self.inner.mirror_glare(
                (camera_id, iso3_from_wire(world_se3_camera)?),
                (target_id, iso3_from_wire(world_se3_target)?),
                (light_id, iso3_from_wire(world_se3_light)?),
                &options,
                frames.as_ref(),
            )
        };
        json_text(&run().map_err(|e| js_error(&e))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = include_str!("../../../examples/eye_in_hand_ur5e/scene.json");
    const MANIFEST: &str = include_str!("../../../assets/robots/ur5e/robot.json");
    const URDF: &str = include_str!("../../../assets/robots/ur5e/robot.urdf");

    /// The example scene with a light table under its target and a cover on it.
    fn session() -> Session {
        let mut scene: serde_json::Value = serde_json::from_str(SCENE).unwrap();
        scene["lights"] = serde_json::json!([{
            "id": "table", "parent": "world",
            "parent_se3_self": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
            "power_w": 4.0, "color": [1.0, 1.0, 1.0],
            "shape": {"type": "annulus", "inner_radius_m": 0.05, "outer_radius_m": 0.35}
        }]);
        scene["targets"][0]["surface"] = serde_json::json!({
            "white_reflectance": 0.8, "black_reflectance": 0.05,
            "cover": {"thickness_m": 0.0016, "finish": {"type": "clear"}}
        });
        let robots = format!(
            r#"[{{"id": "ur5e", "manifest": {MANIFEST}, "urdf": {}}}]"#,
            serde_json::to_string(URDF).unwrap()
        );
        Session::load(&scene.to_string(), &robots).unwrap()
    }

    #[test]
    fn the_scenes_ambient_light_veils_the_cover() {
        let session_with = |ambient: Option<f64>| {
            let s = session();
            let mut doc = serde_json::to_value(s.scene()).unwrap();
            if let Some(radiance) = ambient {
                doc["ambient"] = serde_json::json!({"radiance": radiance});
            }
            let robots = format!(
                r#"[{{"id": "ur5e", "manifest": {MANIFEST}, "urdf": {}}}]"#,
                serde_json::to_string(URDF).unwrap()
            );
            Session::load(&doc.to_string(), &robots).unwrap()
        };
        let contrast = |s: &Session| {
            let camera = s.scene().cameras[0].id.clone();
            let target = s.scene().targets[0].id.clone();
            let tgt = iso3_from_wire(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2]).unwrap();
            s.mirror_glare(
                (&camera, Isometry3::identity()),
                (&target, tgt),
                ("table", Isometry3::identity()),
                &Options::default(),
                None,
            )
            .unwrap()
            .contrast_min
            .unwrap()
        };
        let none = session_with(None);
        let lit = session_with(Some(0.5));
        assert!(lit.scene().ambient.is_some() && none.scene().ambient.is_none());
        assert!(contrast(&lit) != contrast(&none));
    }

    #[test]
    fn the_session_answers_as_the_synth_crate() {
        let s = session();
        let camera = s.scene().cameras[0].id.clone();
        let target = s.scene().targets[0].id.clone();
        // The camera at the table's centre looking up, the target 0.2 m above facing down.
        let cam = Isometry3::identity();
        let tgt = iso3_from_wire(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2]).unwrap();
        let light = Isometry3::identity();
        let options = Options::default();
        let g = s
            .mirror_glare(
                (&camera, cam),
                (&target, tgt),
                ("table", light),
                &options,
                None,
            )
            .unwrap();
        let direct = etendue_synth::glare::view(
            s.scene(),
            &s.cameras,
            (&camera, cam),
            (&target, tgt),
            ("table", light),
            &options,
        )
        .unwrap();
        assert_eq!(g, direct);
        assert!(g.reflects && g.visible_area_m2 > 0.0, "{g:?}");
        assert!(
            s.mirror_glare(
                (&camera, cam),
                (&target, tgt),
                ("nope", light),
                &options,
                None
            )
            .is_err()
        );
    }
}
