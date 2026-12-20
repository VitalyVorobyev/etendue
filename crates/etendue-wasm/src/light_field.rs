//! A cell's light field in the session (P30, `etendue_synth::light_field`): the enclosure solved
//! once per set-up of its box and strips and kept, then per pose the light on each target and
//! what each camera sees of it, for the studio to show while poses and lights change; and the
//! walls' radiance per patch, to draw them.
//!
//! Frames cross as a JSON object of world poses by frame name (`{"cell": {"rotation": […],
//! "translation": […]}, …}`): the enclosure's, every light's, every camera's and target's.

use std::collections::BTreeMap;

use etendue_core::radiometry::radiosity::Face;
use etendue_synth::cell::{CellLight, CellSetup, setup_cell};
use etendue_synth::light_field::{self, LightFieldReport, Options};
use nalgebra::{Isometry3, Point3, Vector3};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::{Error, EtendueScene, Result, Session, js_error, json_text, parse};

/// Patches along each axis of the enclosure by default: G28.2's reference (16³, 1536 patches).
pub const DEFAULT_DIVISIONS: u32 = 16;

/// Frame poses by name.
pub type Frames = BTreeMap<String, Isometry3<f64>>;

/// A solved enclosure and the set-up it was solved for.
pub(crate) struct Solved {
    setup: CellSetup,
    light: CellLight,
}

/// What [`Session::solve_cell`] reports.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CellSolve {
    /// The enclosure solved (the scene's first).
    pub enclosure: String,
    /// The strips it takes (its `area` lights).
    pub strips: Vec<String>,
    /// The lights its walls do not bounce.
    pub left_out: Vec<String>,
    /// Patches along each axis.
    pub divisions: [usize; 3],
    /// Patches in all.
    pub patches: usize,
    /// Jacobi sweeps.
    pub iterations: usize,
    /// The bound on the relative error it stopped at.
    pub error_bound: f64,
    /// The walls' mean radiance, W/(m²·sr).
    pub mean_radiance: f64,
    /// The set-up was the last one solved: nothing was computed.
    pub cached: bool,
}

/// Whether a light field counts the walls.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CellState {
    /// The scene has no enclosure.
    None,
    /// The enclosure's solve matches the scene at these frames: the walls are counted.
    Solved {
        /// Its id.
        enclosure: String,
    },
    /// The enclosure is not solved for the scene at these frames (call `solveCell`): the walls
    /// are left out.
    Unsolved {
        /// Its id.
        enclosure: String,
    },
}

/// The light field of the scene at a pose, with whether the walls are in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LightFieldView {
    /// The walls' state.
    pub cell: CellState,
    /// The light field.
    #[serde(flatten)]
    pub report: LightFieldReport,
}

/// One face's patches: `divisions[0] × divisions[1]` along its in-plane axes (`u`, `v`: of x,
/// y, z the two it is not square to, in that order), `radiance` row by row (`v` then `u`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FacePatches {
    /// `x_min`, `x_max`, `y_min`, `y_max`, `floor` or `ceiling`.
    pub face: &'static str,
    /// Patches along `u` and `v`.
    pub divisions: [usize; 2],
    /// Each patch's radiance, W/(m²·sr) (0 on an open face).
    pub radiance: Vec<f64>,
}

/// The solved walls, for drawing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CellPatches {
    /// The enclosure.
    pub enclosure: String,
    /// The box's interior, m.
    pub size_m: [f64; 3],
    /// Its six faces.
    pub faces: Vec<FacePatches>,
}

const FACE_NAMES: [&str; 6] = ["x_min", "x_max", "y_min", "y_max", "floor", "ceiling"];

impl Session {
    fn setup(&self, frames: &Frames, divisions: [usize; 3]) -> Result<Option<CellSetup>> {
        let Some(enclosure) = self.scene.enclosures.first() else {
            return Ok(None);
        };
        setup_cell(
            &self.scene,
            &enclosure.id,
            |f| frames.get(f).copied(),
            divisions,
        )
        .map(Some)
        .map_err(|e| Error::Input(e.to_string()))
    }

    /// Solve the scene's first enclosure at `frames` (it and its lights' poses) with `divisions`
    /// patches along each axis, and keep it; a set-up equal to the one kept is not solved again.
    /// `None` for a scene without an enclosure.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for a frame without a pose or a box the solver refuses.
    pub fn solve_cell(&mut self, frames: &Frames, divisions: usize) -> Result<Option<CellSolve>> {
        let Some(setup) = self.setup(frames, [divisions; 3])? else {
            return Ok(None);
        };
        let cached = self.cell.as_ref().is_some_and(|s| s.setup == setup);
        if !cached {
            let light = setup.solve().map_err(|e| Error::Input(e.to_string()))?;
            self.cell = Some(Solved { setup, light });
        }
        let light = &self.cell.as_ref().expect("solved above").light;
        let r = &light.radiosity;
        Ok(Some(CellSolve {
            enclosure: light.enclosure.clone(),
            strips: light.strips.clone(),
            left_out: light.left_out.clone(),
            divisions: light.divisions,
            patches: r.len(),
            iterations: r.iterations(),
            error_bound: r.error_bound(),
            mean_radiance: r.mean_radiance(),
            cached,
        }))
    }

    /// The enclosure's state at `frames`, and its kept solve when that is the scene's at them.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for a frame without a pose.
    pub fn solved_cell(&self, frames: &Frames) -> Result<(CellState, Option<&CellLight>)> {
        let Some(enclosure) = self.scene.enclosures.first().map(|e| e.id.clone()) else {
            return Ok((CellState::None, None));
        };
        let Some(solved) = self.cell.as_ref() else {
            return Ok((CellState::Unsolved { enclosure }, None));
        };
        let setup = self.setup(frames, solved.setup.divisions)?;
        Ok(if setup.as_ref() == Some(&solved.setup) {
            (CellState::Solved { enclosure }, Some(&solved.light))
        } else {
            (CellState::Unsolved { enclosure }, None)
        })
    }

    /// The light field of every camera on every planar target at `frames`, with the walls when
    /// the kept solve is the scene's there (`etendue_synth::light_field::views`).
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for a frame without a pose.
    pub fn light_field(&self, frames: &Frames, options: &Options) -> Result<LightFieldView> {
        let (cell, light) = self.solved_cell(frames)?;
        let report = light_field::views(
            &self.scene,
            &self.cameras,
            &|f| frames.get(f).copied(),
            light,
            options,
        )
        .map_err(|e| Error::Input(e.to_string()))?;
        Ok(LightFieldView { cell, report })
    }

    /// The kept solve's walls, patch by patch; `None` before a solve.
    #[must_use]
    pub fn cell_patches(&self) -> Option<CellPatches> {
        let light = &self.cell.as_ref()?.light;
        let r = &light.radiosity;
        let faces = Face::ALL
            .iter()
            .map(|&face| {
                let [u, v] = face.in_plane();
                let (nu, nv) = (light.divisions[u], light.divisions[v]);
                let mut radiance = Vec::with_capacity(nu * nv);
                for iv in 0..nv {
                    for iu in 0..nu {
                        radiance.push(r.radiance(r.index(face, iu, iv)));
                    }
                }
                FacePatches {
                    face: FACE_NAMES[face.index()],
                    divisions: [nu, nv],
                    radiance,
                }
            })
            .collect();
        Some(CellPatches {
            enclosure: light.enclosure.clone(),
            size_m: light.cavity.size_m,
            faces,
        })
    }

    /// The irradiance at world points `points` (`[x, y, z, nx, ny, nz]` each) from the strips
    /// directly and from the walls, `[direct, walls]` each, when the kept solve is the scene's at
    /// `frames`; `None` otherwise (`CellLight::irradiance`: a point on a wall's plane takes
    /// nothing from that wall, one outside the box nothing at all).
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for a frame without a pose or a length not a multiple of 6.
    pub fn cell_irradiance(&self, frames: &Frames, points: &[f64]) -> Result<Option<Vec<f64>>> {
        if !points.len().is_multiple_of(6) {
            return Err(Error::Input(
                "points are [x, y, z, nx, ny, nz] each".to_owned(),
            ));
        }
        let (_, Some(light)) = self.solved_cell(frames)? else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(points.len() / 3);
        for p in points.chunks(6) {
            let e = light.irradiance(
                &Point3::new(p[0], p[1], p[2]),
                &Vector3::new(p[3], p[4], p[5]).normalize(),
            );
            out.extend([e.direct, e.walls]);
        }
        Ok(Some(out))
    }
}

#[wasm_bindgen]
impl EtendueScene {
    /// Solve the scene's first enclosure at `frames_json` (frame poses by name) with
    /// `divisions` patches along each axis (16, G28.2's, when absent) and keep it; returns its
    /// summary as JSON text (`null` without an enclosure). See [`Session::solve_cell`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind: "input"`.
    #[wasm_bindgen(js_name = solveCell)]
    pub fn solve_cell(
        &mut self,
        frames_json: &str,
        divisions: Option<u32>,
    ) -> std::result::Result<String, JsValue> {
        let mut run = || -> Result<Option<CellSolve>> {
            let frames: Frames = parse("frames", frames_json)?;
            let divisions = divisions.unwrap_or(DEFAULT_DIVISIONS).max(1) as usize;
            self.inner.solve_cell(&frames, divisions)
        };
        json_text(&run().map_err(|e| js_error(&e))?)
    }

    /// The light field at `frames_json` as JSON text, `options_json` the light field's options
    /// (`{}` for the defaults). See [`Session::light_field`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind`.
    #[wasm_bindgen(js_name = lightField)]
    pub fn light_field(
        &self,
        frames_json: &str,
        options_json: &str,
    ) -> std::result::Result<String, JsValue> {
        let run = || -> Result<LightFieldView> {
            let frames: Frames = parse("frames", frames_json)?;
            let options: Options = parse("light field options", options_json)?;
            self.inner.light_field(&frames, &options)
        };
        json_text(&run().map_err(|e| js_error(&e))?)
    }

    /// The kept solve's walls as JSON text (`null` before a solve). See
    /// [`Session::cell_patches`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` if it does not serialise.
    #[wasm_bindgen(js_name = cellPatches)]
    pub fn cell_patches(&self) -> std::result::Result<String, JsValue> {
        json_text(&self.inner.cell_patches())
    }

    /// The strips' and the walls' irradiance at world points; `undefined` when the enclosure is
    /// not solved for the scene at `frames_json`. See [`Session::cell_irradiance`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind: "input"`.
    #[wasm_bindgen(js_name = cellIrradiance)]
    pub fn cell_irradiance(
        &self,
        frames_json: &str,
        points: &[f64],
    ) -> std::result::Result<Option<Vec<f64>>, JsValue> {
        let run = || -> Result<Option<Vec<f64>>> {
            let frames: Frames = parse("frames", frames_json)?;
            self.inner.cell_irradiance(&frames, points)
        };
        run().map_err(|e| js_error(&e))
    }
}

#[cfg(test)]
mod tests;
