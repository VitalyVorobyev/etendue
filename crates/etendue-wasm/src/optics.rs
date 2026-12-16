//! A camera's optics (ADR 0008) as an editor shows and stores them: the equivalent pinhole about
//! the entrance pupil, the projection frame in the body, the cardinal points and the pupils.

use etendue_core::from_scene::physical_camera;
use etendue_core::optics::CardinalPoints;
use nalgebra::Isometry3;
use vision_calibration_core::CameraParams;
use wasm_bindgen::prelude::*;

use crate::{Error, Result, js_error, parse};

/// What a camera's optics give (ADR 0008), for an editor to show and store.
#[derive(Clone, Debug, serde::Serialize)]
pub struct DerivedOptics {
    /// The equivalent pinhole about the entrance pupil: what the camera's `params` must hold.
    pub params: CameraParams,
    /// The projection frame (entrance pupil) in the camera's body frame.
    pub mech_se3_projection: Isometry3<f64>,
    /// The lens's points on the body's axis (m from the image-plane datum).
    pub cardinal_points: CardinalPoints,
    /// H′ to the sensor at this focus (m).
    pub image_distance_m: f64,
    /// H to the plane in focus (m).
    pub object_distance_m: f64,
    /// Lateral magnification at this focus.
    pub magnification: f64,
    /// Exit over entrance pupil diameter.
    pub pupil_magnification: f64,
    /// Entrance pupil diameter (m).
    pub entrance_pupil_diameter_m: f64,
    /// Exit pupil diameter (m).
    pub exit_pupil_diameter_m: f64,
    /// `N · (1 + m / m_p)`.
    pub working_f_number: f64,
}

/// What `optics` give a camera built as `params` (its principal point and distortion are kept;
/// its focal lengths, skew and sensor tilt are derived).
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for optics that are not physical
/// (a focus the lens cannot reach, a pupil beyond the focal point).
pub fn derive_optics(optics_json: &str, params_json: &str) -> Result<DerivedOptics> {
    let optics: etendue_scene::OpticsSpec = parse("optics", optics_json)?;
    let params: CameraParams = parse("camera params", params_json)?;
    let camera = physical_camera(&optics, &params).map_err(|e| Error::Input(e.to_string()))?;
    Ok(DerivedOptics {
        params: camera.pinhole().clone(),
        mech_se3_projection: *camera.optics().mech_se3_projection(),
        cardinal_points: *camera.optics().cardinal_points(),
        image_distance_m: camera.optics().image_distance_m(),
        object_distance_m: camera.optics().object_distance_m(),
        magnification: camera.optics().magnification(),
        pupil_magnification: camera.optics().pupil_magnification(),
        entrance_pupil_diameter_m: camera.optics().entrance_pupil_diameter_m(),
        exit_pupil_diameter_m: camera.optics().exit_pupil_diameter_m(),
        working_f_number: camera.optics().working_f_number(),
    })
}

/// What a camera's optics give, as JSON text. See [`derive_optics`].
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = deriveOptics)]
pub fn derive_optics_js(
    optics_json: &str,
    params_json: &str,
) -> std::result::Result<String, JsValue> {
    let derived = derive_optics(optics_json, params_json).map_err(|e| js_error(&e))?;
    serde_json::to_string(&derived).map_err(|e| js_error(&Error::Input(e.to_string())))
}
