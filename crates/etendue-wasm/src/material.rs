//! How a target's surface reflects light, with polarising films on the light and the camera, for
//! the studio's material view (`etendue_core::radiometry::material`).

use etendue_core::radiometry::material::{Geometry, MaterialReport, evaluate};
use wasm_bindgen::prelude::*;

use crate::{Error, Result, js_error, json_text, parse};

/// The reflection of a surface (a scene's `SurfaceSpec`) at a geometry.
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for a geometry out of range.
pub fn surface_reflection(surface_json: &str, geometry_json: &str) -> Result<MaterialReport> {
    let surface: etendue_scene::SurfaceSpec = parse("surface", surface_json)?;
    let geometry: Geometry = parse("geometry", geometry_json)?;
    evaluate(&surface, &geometry).map_err(|e| Error::Input(e.to_string()))
}

/// The reflection of a surface, as JSON text. See [`surface_reflection`].
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = surfaceReflection)]
pub fn surface_reflection_js(
    surface_json: &str,
    geometry_json: &str,
) -> std::result::Result<String, JsValue> {
    json_text(&surface_reflection(surface_json, geometry_json).map_err(|e| js_error(&e))?)
}
