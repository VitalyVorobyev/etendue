//! A flat light read at a point and along a ray, through `etendue-radiometry`'s closed forms.

use etendue_core::radiometry::mirror::Emitter;
use nalgebra::{Point3, Vector3};

/// Irradiance (W/m²) of `e` on an element at `p` with unit `normal`.
pub(crate) fn irradiance(e: &Emitter, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
    let inv = e.world_se3_light.inverse();
    e.shape
        .irradiance(e.radiance, &(inv * p), &(inv.rotation * normal))
}

/// What a ray from `origin` along unit `dir` meets of `e`: the distance and the radiance it sees.
/// A light is seen from its emitting side only, and only where it emits (an annulus's hole lets
/// the ray through).
pub(crate) fn hit(e: &Emitter, origin: &Point3<f64>, dir: &Vector3<f64>) -> Option<(f64, f64)> {
    let o = e.world_se3_light.inverse_transform_point(origin);
    let d = e.world_se3_light.inverse_transform_vector(dir);
    if d.z >= 0.0 || o.z <= 0.0 {
        return None;
    }
    let t = -o.z / d.z;
    let relative = e.shape.relative_radiance([o.x + t * d.x, o.y + t * d.y]);
    (relative > 0.0).then_some((t, e.radiance * relative))
}
