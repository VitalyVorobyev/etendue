//! The mirror footprint (P27): where a camera sees a light mirrored in a target's clear cover, and
//! what the veil does to the print's contrast.
//!
//! The criterion is `etendue-radiometry`'s (`evaluate_glare`; its documentation gives the
//! construction, the three tiers, the ambient light and the surroundings). It sees through a
//! camera's pixel rays; this module gives them from calibration-rs's model: a [`View`] is a
//! `CameraModel` at a pose, and [`evaluate`] and [`evaluate_in`] hand the criterion its
//! back-projection ([`footprint::pixel_ray`]), distortion and sensor tilt included. Every other
//! item is the crate's, re-exported under the paths etendue has always used.

use nalgebra::Isometry3;
// The tests below take these through `use super::*`, as they did when the criterion lived here.
#[cfg(test)]
use nalgebra::{Point3, Vector3};
use vision_calibration_core::CameraModel;

pub use etendue_radiometry::{
    Emitter, EmitterShape, Glare, GlareCriteria as Criteria, GlareOptions as Options,
    GlareTiers as Tiers, Interface, Pattern, Print, RayView, Surround, VeilGrid,
};

/// A flat emitter in its own frame: where it emits and how much, the area a footprint shares with
/// it, where its hard edges are, and the irradiance it puts on a point (`etendue-radiometry`).
pub mod emitter {
    pub use etendue_radiometry::{EmitterShape, azimuth_arc};
}

/// Fresnel reflection of unpolarised light, and what a clear cover in optical contact with a
/// diffuse print does to the print's radiance (Saunderson; `etendue-radiometry`).
pub mod fresnel {
    pub use etendue_radiometry::{
        PrintTransfer, cover_refraction_shift, fresnel_amplitudes_sp, fresnel_conductor_sp,
        fresnel_hemispherical_reflectance as hemispherical_reflectance,
        fresnel_internal_reflectance as internal_reflectance, fresnel_reflectance as reflectance,
        fresnel_reflectance_sp,
    };
}

/// Plane polygons for the mirror footprint: area, clipping, the area shared with a disc, the
/// distance range from the origin (`etendue-radiometry`).
pub mod polygon {
    pub use etendue_radiometry::{
        Pt, clip_convex, clip_half_plane, polygon_area as area, polygon_contains as contains,
        polygon_disc_area as disc_area, polygon_radius_range as radius_range,
    };
}

/// The geometry of the mirror footprint (`etendue-radiometry`'s [`Plane`](footprint::Plane) and
/// [`MirrorMap`](footprint::MirrorMap)), and a camera's pixel rays from calibration-rs's model.
pub mod footprint {
    use nalgebra::{Isometry3, Point2, Vector3};
    use vision_calibration_core::CameraModel;

    pub use etendue_radiometry::{MirrorMap, Plane, Pt};

    /// The world direction of pixel `px`'s ray (calibration-rs's back-projection, distortion and
    /// sensor tilt included) from a camera at `world_se3_camera`, its projection frame.
    #[must_use]
    pub fn pixel_ray(
        model: &CameraModel,
        world_se3_camera: &Isometry3<f64>,
        px: Pt,
    ) -> Vector3<f64> {
        world_se3_camera.rotation
            * model
                .backproject_pixel(&Point2::new(px[0], px[1]))
                .direction
    }

    /// The image's border, `per_side` samples along each side (pixel edges, integer pixel
    /// centres), back-projected onto `plane`: plane coordinates, in order around the image
    /// (`etendue_radiometry::field_on_plane` with [`pixel_ray`]).
    #[must_use]
    pub fn field_on_plane(
        model: &CameraModel,
        resolution: [u32; 2],
        world_se3_camera: &Isometry3<f64>,
        plane: &Plane,
        per_side: u32,
    ) -> Vec<Pt> {
        let ray = |px: Pt| pixel_ray(model, world_se3_camera, px);
        etendue_radiometry::field_on_plane(&ray, resolution, world_se3_camera, plane, per_side)
    }
}

/// A camera at a pose: calibration-rs's model, its image size, its projection frame (the
/// entrance pupil) in the world.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    /// The camera model.
    pub model: &'a CameraModel,
    /// Image size, pixels.
    pub resolution: [u32; 2],
    /// The projection frame's pose (`from_scene::resolve`'s).
    pub world_se3_camera: Isometry3<f64>,
}

/// The glare criterion of `view` on `pattern`'s `print` under `emitter`
/// (`etendue_radiometry::evaluate_glare`).
#[must_use]
pub fn evaluate(
    view: &View<'_>,
    pattern: &Pattern,
    print: &Print,
    emitter: &Emitter,
    options: &Options,
) -> Glare {
    evaluate_in(view, pattern, print, emitter, options, None)
}

/// [`evaluate`] with the light of the surroundings `surround` in tier 3
/// (`etendue_radiometry::evaluate_glare_in`).
#[must_use]
pub fn evaluate_in(
    view: &View<'_>,
    pattern: &Pattern,
    print: &Print,
    emitter: &Emitter,
    options: &Options,
    surround: Option<&dyn Surround>,
) -> Glare {
    let ray = |px: footprint::Pt| footprint::pixel_ray(view.model, &view.world_se3_camera, px);
    let rays = RayView {
        pixel_ray: &ray,
        resolution: view.resolution,
        world_se3_camera: view.world_se3_camera,
    };
    etendue_radiometry::evaluate_glare_in(&rays, pattern, print, emitter, options, surround)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ambient;
#[cfg(test)]
mod tests_surround;
