//! Rig layouts (`etendue_core::rig`): coverage over a voxel grid, each camera's sharp range, and
//! the cameras and lasers a layout expands to.

use wasm_bindgen::prelude::*;

use etendue_scene::{CameraSpec, LaserSpec, RigLayout};

use crate::{Error, Result, js_error, parse};

/// What `layout_json`'s rig covers over `grid_json` (`etendue_core::rig::Grid`), by
/// `criteria_json` (`etendue_core::rig::Criteria`, `{}` for the defaults): per voxel, x fastest,
/// how many cameras see it, then (after every voxel) how many pairs see their laser line in it.
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for a bad grid or layout.
pub fn rig_coverage(layout_json: &str, grid_json: &str, criteria_json: &str) -> Result<Vec<u8>> {
    let layout: etendue_scene::RigLayout = parse("rig layout", layout_json)?;
    let grid: etendue_core::rig::Grid = parse("coverage grid", grid_json)?;
    let criteria: etendue_core::rig::Criteria = parse("coverage criteria", criteria_json)?;
    let cov = etendue_core::rig::coverage(&layout, &grid, &criteria)
        .map_err(|e| Error::Input(e.to_string()))?;
    let mut out = cov.views;
    out.extend(cov.lit);
    Ok(out)
}

/// See [`rig_coverage`].
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = rigCoverage)]
pub fn rig_coverage_js(
    layout_json: &str,
    grid_json: &str,
    criteria_json: &str,
) -> std::result::Result<Vec<u8>, JsValue> {
    rig_coverage(layout_json, grid_json, criteria_json).map_err(|e| js_error(&e))
}

/// Where each of `layout_json`'s cameras is sharp along its axis by `criteria_json`, as
/// coverage judges it (`etendue_core::rig::sharpness`).
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for a bad layout.
pub fn rig_sharpness(
    layout_json: &str,
    criteria_json: &str,
) -> Result<Vec<etendue_core::rig::Sharpness>> {
    let layout: etendue_scene::RigLayout = parse("rig layout", layout_json)?;
    let criteria: etendue_core::rig::Criteria = parse("coverage criteria", criteria_json)?;
    etendue_core::rig::sharpness(&layout, &criteria).map_err(|e| Error::Input(e.to_string()))
}

/// See [`rig_sharpness`]; JSON text.
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = rigSharpness)]
pub fn rig_sharpness_js(
    layout_json: &str,
    criteria_json: &str,
) -> std::result::Result<String, JsValue> {
    let ranges = rig_sharpness(layout_json, criteria_json).map_err(|e| js_error(&e))?;
    serde_json::to_string(&ranges).map_err(|e| js_error(&Error::Input(e.to_string())))
}

/// A rig layout's cameras and lasers.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ExpandedRig {
    /// `<rig>_cam<i>`.
    pub cameras: Vec<CameraSpec>,
    /// `<rig>_laser<i>`, each linked to its camera.
    pub lasers: Vec<LaserSpec>,
}

/// The cameras and lasers of a rig layout for rig `rig`
/// (`etendue-scene` `RigLayout::expand`).
///
/// # Errors
///
/// [`Error::Parse`] for a malformed layout; [`Error::Invalid`] if it fails
/// validation.
pub fn expand_rig(layout_json: &str, rig: &str) -> Result<ExpandedRig> {
    let layout: RigLayout = parse("layout", layout_json)?;
    layout
        .validate()
        .map_err(|e| Error::invalid("rig layout", e))?;
    let (cameras, lasers) = layout.expand(rig);
    Ok(ExpandedRig { cameras, lasers })
}

/// The cameras and lasers of a rig layout, as JSON text `{cameras,
/// lasers}`. See [`expand_rig`].
///
/// # Errors
///
/// Throws an `Error` with `kind` (and `issues` for validation errors).
#[wasm_bindgen(js_name = expandRig)]
pub fn expand_rig_js(layout_json: &str, rig: &str) -> std::result::Result<String, JsValue> {
    let expanded = expand_rig(layout_json, rig).map_err(|e| js_error(&e))?;
    serde_json::to_string(&expanded).map_err(|e| js_error(&Error::Input(e.to_string())))
}
