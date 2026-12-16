//! Rig layouts (`etendue_core::rig`): coverage over a voxel grid, each camera's sharp range, and
//! the cameras and lasers a layout (or a library design, its units as built) expands to, and how
//! a rig's lasers are assembled with its cameras (`etendue_core::assembly`).

use wasm_bindgen::prelude::*;

use etendue_scene::{CameraSpec, LaserSpec, RigDesign, RigLayout};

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

/// The cameras and lasers of a library rig design for rig `rig`: its units as built when it has
/// them, else its layout's (`etendue-scene` `RigDesign::expand`).
///
/// # Errors
///
/// [`Error::Parse`] for a malformed design; [`Error::Invalid`] if its layout fails validation.
pub fn expand_rig_design(design_json: &str, rig: &str) -> Result<ExpandedRig> {
    let design: RigDesign = parse("rig design", design_json)?;
    design
        .layout
        .validate()
        .map_err(|e| Error::invalid("rig layout", e))?;
    let (cameras, lasers) = design.expand(rig);
    Ok(ExpandedRig { cameras, lasers })
}

/// The cameras and lasers of a library rig design, as JSON text `{cameras, lasers}`. See
/// [`expand_rig_design`].
///
/// # Errors
///
/// Throws an `Error` with `kind` (and `issues` for validation errors).
#[wasm_bindgen(js_name = expandRigDesign)]
pub fn expand_rig_design_js(design_json: &str, rig: &str) -> std::result::Result<String, JsValue> {
    let expanded = expand_rig_design(design_json, rig).map_err(|e| js_error(&e))?;
    serde_json::to_string(&expanded).map_err(|e| js_error(&Error::Input(e.to_string())))
}

/// How a rig's lasers are assembled with its cameras (`etendue_core::assembly::check_units`):
/// `cameras_json` and `lasers_json` are the units in a rig frame named `rig` (a laser's parent
/// is `rig` or one of the cameras), measured on the planes `z = h` of `heights_json` (metres).
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for units that do not pair or build.
pub fn rig_assembly(
    cameras_json: &str,
    lasers_json: &str,
    heights_json: &str,
) -> Result<etendue_core::assembly::Assembly> {
    let cameras: Vec<CameraSpec> = parse("cameras", cameras_json)?;
    let lasers: Vec<LaserSpec> = parse("lasers", lasers_json)?;
    let heights: Vec<f64> = parse("heights", heights_json)?;
    etendue_core::assembly::check_units(&cameras, &lasers, &heights)
        .map_err(|e| Error::Input(e.to_string()))
}

/// See [`rig_assembly`]; JSON text.
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = rigAssembly)]
pub fn rig_assembly_js(
    cameras_json: &str,
    lasers_json: &str,
    heights_json: &str,
) -> std::result::Result<String, JsValue> {
    let assembly =
        rig_assembly(cameras_json, lasers_json, heights_json).map_err(|e| js_error(&e))?;
    serde_json::to_string(&assembly).map_err(|e| js_error(&Error::Input(e.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring6() -> String {
        let item: serde_json::Value = serde_json::from_str(include_str!(
            "../../../examples/library/rigs/ring6_laser.json"
        ))
        .unwrap();
        item["rig"].to_string()
    }

    #[test]
    fn a_design_expands_as_the_scene_crate_expands_it() {
        let text = ring6();
        let design: RigDesign = serde_json::from_str(&text).unwrap();
        let ours = expand_rig_design(&text, "ring").unwrap();
        let (cameras, lasers) = design.expand("ring");
        assert_eq!(
            serde_json::to_value(&ours).unwrap(),
            serde_json::json!({ "cameras": cameras, "lasers": lasers })
        );
        assert_eq!(ours.cameras.len(), 6);
    }

    #[test]
    fn the_assembly_is_the_kernels() {
        let text = ring6();
        let design: RigDesign = serde_json::from_str(&text).unwrap();
        let (cameras, lasers) = design.expand("rig");
        let heights = [0.1, 0.15];
        let ours = rig_assembly(
            &serde_json::to_string(&cameras).unwrap(),
            &serde_json::to_string(&lasers).unwrap(),
            &serde_json::to_string(&heights).unwrap(),
        )
        .unwrap();
        assert_eq!(
            ours,
            etendue_core::assembly::check(&design, &heights).unwrap()
        );
        assert_eq!(ours.polygons.len(), 2);
    }
}
