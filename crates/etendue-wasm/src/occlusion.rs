//! Self-occlusion in the session (P22a): the meshes that hide target points, as `etendue gt`,
//! `etendue scenario plan` and the sphere generator test them natively (etendue-synth
//! `occlusion`). The host reads each mesh file (a GLB) and hands its bytes in; a session without
//! meshes tests nothing.

use etendue_synth::gt::{Occlusion, VisibilitySpec, project_points};
use etendue_synth::occlusion::Occluder;
use nalgebra::{Isometry3, Point3};
use wasm_bindgen::prelude::*;

use crate::{Error, EtendueScene, Result, Session, iso3_from_wire, js_error};

impl Session {
    /// Attach the mesh `glb` (a binary glTF's bytes) to `frame` (`<robot>/<link>`, or a part's
    /// id), replacing the mesh that frame had. Ground truth ([`Session::observe`]), the pose
    /// generator and the planner then leave out the points it hides.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] if the bytes are not a GLB etendue reads.
    pub fn set_occluder(&mut self, frame: &str, glb: &[u8]) -> Result<()> {
        let occluder = Occluder::from_glb(frame, glb).map_err(|e| Error::Input(e.to_string()))?;
        self.occluders.retain(|o| o.frame() != frame);
        self.occluders.push(occluder);
        Ok(())
    }

    /// Keep only the meshes whose frame is in `frames` (after a scene edit).
    pub(crate) fn retain_occluders(&mut self, frames: &[String]) {
        self.occluders
            .retain(|o| frames.iter().any(|f| f == o.frame()));
    }

    /// The frames of the attached meshes, in the order [`Session::blocked_target`] takes their
    /// poses.
    #[must_use]
    pub fn occluder_frames(&self) -> Vec<String> {
        self.occluders.frames().map(str::to_owned).collect()
    }

    /// Which of target `target_id`'s feature points camera `camera_id` would see (as
    /// [`Session::project_target`]) but a mesh hides, with each mesh's frame at
    /// `world_se3_frames` (in [`Session::occluder_frames`] order): one flag per point.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for an unknown camera or target, or a pose per mesh missing.
    pub fn blocked_target(
        &self,
        camera_id: &str,
        world_se3_camera: &Isometry3<f64>,
        target_id: &str,
        world_se3_target: &Isometry3<f64>,
        world_se3_frames: &[Isometry3<f64>],
    ) -> Result<Vec<bool>> {
        if world_se3_frames.len() != self.occluders.list().len() {
            return Err(Error::Input(format!(
                "{} poses for {} meshes",
                world_se3_frames.len(),
                self.occluders.list().len()
            )));
        }
        let index = self.camera_index(camera_id)?;
        let points = self.target_points(target_id)?;
        let mut seen = project_points(
            &self.cameras[index],
            self.scene.cameras[index].resolution,
            world_se3_camera,
            world_se3_target,
            &points,
            &VisibilitySpec { margin_px: 0.0 },
            -0.5,
        );
        let posed = self
            .occluders
            .posed(|i, _| Ok(world_se3_frames[i]))
            .map_err(|e| Error::Input(e.to_string()))?;
        let eye = Point3::from(world_se3_camera.translation.vector);
        posed.mark(&mut seen, &points, world_se3_target, &[eye]);
        Ok(seen
            .iter()
            .map(|p| p.occluded == Some(Occlusion::Blocked))
            .collect())
    }
}

#[wasm_bindgen]
impl EtendueScene {
    /// Attach a mesh (a GLB's bytes) to a frame. See [`Session::set_occluder`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind: "input"`.
    #[wasm_bindgen(js_name = setOccluder)]
    pub fn set_occluder(&mut self, frame: &str, glb: &[u8]) -> std::result::Result<(), JsValue> {
        self.inner
            .set_occluder(frame, glb)
            .map_err(|e| js_error(&e))
    }

    /// The frames of the attached meshes. See [`Session::occluder_frames`].
    #[wasm_bindgen(js_name = occluderFrames)]
    #[must_use]
    pub fn occluder_frames(&self) -> Vec<String> {
        self.inner.occluder_frames()
    }

    /// One flag per target point: `1` where a mesh hides a point the camera would see. Poses
    /// are `[qx, qy, qz, qw, tx, ty, tz]`; `world_se3_frames` seven values per mesh, in
    /// `occluderFrames()` order. See [`Session::blocked_target`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind: "input"`.
    #[wasm_bindgen(js_name = blockedTarget)]
    pub fn blocked_target(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
        world_se3_frames: &[f64],
    ) -> std::result::Result<Vec<u8>, JsValue> {
        let camera = iso3_from_wire(world_se3_camera).map_err(|e| js_error(&e))?;
        let target = iso3_from_wire(world_se3_target).map_err(|e| js_error(&e))?;
        let frames = world_se3_frames
            .chunks(7)
            .map(iso3_from_wire)
            .collect::<Result<Vec<_>>>()
            .map_err(|e| js_error(&e))?;
        self.inner
            .blocked_target(camera_id, &camera, target_id, &target, &frames)
            .map(|flags| flags.into_iter().map(u8::from).collect())
            .map_err(|e| js_error(&e))
    }
}
