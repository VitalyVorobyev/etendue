//! Linear polarisation: a film across a ray, and what a dielectric face reflects between two of
//! them (ADR 0013, C3).
//!
//! A [`Film`] lies across a ray and passes the share `along` of the light whose field lies along
//! its `axis`, `across` of the light at right angles to it. Unpolarised light is half of each. A
//! face turns a field: it reflects the components across (s) and in (p) the plane of incidence
//! with different amplitudes ([`fresnel_amplitudes_sp`]), so between crossed films a mirror
//! image stays dark only at normal incidence, or with a film along s or p; elsewhere some leaks
//! through. [`film_reflectance`] keeps the field as a vector in space, so films and faces of any
//! orientation need no reference plane.
//!
//! Circular polarisation is not described: a clear dielectric in air makes none from linear
//! light at an outer reflection, a metal does.
//!
//! Only `+ − × ÷` and `sqrt`: the same bits natively and in wasm.

use nalgebra::Vector3;

use crate::fresnel::fresnel_amplitudes_sp;
use crate::lobe::{ggx_ndf, smith_g1};

/// A linear polariser across a ray (module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Film {
    /// The unit direction of the field it passes, at right angles to the ray.
    pub axis: Vector3<f64>,
    /// Transmittance of light polarised along the axis, in `[0, 1]`.
    pub along: f64,
    /// Transmittance of light polarised at right angles to it, in `[0, 1]`.
    pub across: f64,
}

impl Film {
    /// A flat film that absorbs along the direction `absorbing` of its plane, as the ray
    /// `direction` meets it: it passes the field at right angles to both, so a ray that crosses it
    /// obliquely leaves with its polarisation turned from the film's own axis.
    #[must_use]
    pub fn sheet(
        direction: &Vector3<f64>,
        absorbing: &Vector3<f64>,
        [along, across]: [f64; 2],
    ) -> Self {
        let axis = direction.cross(absorbing);
        let length = axis.norm();
        Self {
            axis: if length > 1e-9 {
                axis / length
            } else {
                Self::none(direction).axis
            },
            along,
            across,
        }
    }

    /// No film on the ray `direction`: all light passes, whatever its polarisation.
    #[must_use]
    pub fn none(direction: &Vector3<f64>) -> Self {
        let other = if direction.x.abs() < 0.9 {
            Vector3::x()
        } else {
            Vector3::y()
        };
        Self {
            axis: direction.cross(&other).normalize(),
            along: 1.0,
            across: 1.0,
        }
    }
}

/// The field a face of relative index `index` and unit `normal` (towards the light) reflects,
/// for the field `field` of light travelling along the unit `ray` onto it.
#[must_use]
pub fn reflected_field(
    field: &Vector3<f64>,
    ray: &Vector3<f64>,
    normal: &Vector3<f64>,
    index: f64,
) -> Vector3<f64> {
    let cos_i = (-ray.dot(normal)).clamp(0.0, 1.0);
    // Total reflection happens only from the denser side (`index < 1`); there is no phase here.
    let [rs, rp] = fresnel_amplitudes_sp(cos_i, index).unwrap_or([-1.0, 1.0]);
    let s = ray.cross(normal);
    let length = s.norm();
    if length < 1e-9 {
        // Normal incidence: every direction is s.
        return field * rs;
    }
    let s = s / length;
    let out = ray - normal * (2.0 * ray.dot(normal));
    s * (rs * field.dot(&s)) + s.cross(&out) * (rp * field.dot(&s.cross(ray)))
}

/// The share of unpolarised light that arrives along the unit `ray` through the film `source`,
/// is mirrored by a face of relative index `index` and unit `normal`, and passes the film
/// `analyser`. Without films it is the unpolarised Fresnel reflectance.
#[must_use]
pub fn film_reflectance(
    index: f64,
    ray: &Vector3<f64>,
    normal: &Vector3<f64>,
    source: &Film,
    analyser: &Film,
) -> f64 {
    let through = |field: &Vector3<f64>| {
        let r = reflected_field(field, ray, normal, index);
        let along = r.dot(&analyser.axis);
        let along = along * along;
        analyser.along * along + analyser.across * (r.dot(&r) - along).max(0.0)
    };
    0.5 * (source.along * through(&source.axis) + source.across * through(&ray.cross(&source.axis)))
}

/// The share of unpolarised light that passes the films `source` and `analyser` on its way to and
/// from a scatterer that depolarises the fraction `depolarisation` of it. The rest keeps its
/// polarisation, and meets an analyser whose axis is turned from the source's by the angle of
/// cosine squared `cos2`.
#[must_use]
pub fn film_diffuse_transmission(
    source: &Film,
    analyser: &Film,
    cos2: f64,
    depolarisation: f64,
) -> f64 {
    let lost = 0.25 * (source.along + source.across) * (analyser.along + analyser.across);
    let straight = source.along * analyser.along + source.across * analyser.across;
    let turned = source.along * analyser.across + source.across * analyser.along;
    let kept = 0.5 * (cos2 * straight + (1.0 - cos2) * turned);
    depolarisation * lost + (1.0 - depolarisation) * kept
}

/// [`crate::ggx_reflection`] between two films: the BRDF (sr⁻¹) of a rough face for unpolarised
/// light through the film `source`, seen through the film `analyser`. Each facet mirrors as
/// [`film_reflectance`] says; without films it is `ggx_reflection`.
#[must_use]
pub fn ggx_film_reflection(
    alpha: f64,
    index: f64,
    (to_light, source): (&Vector3<f64>, &Film),
    (to_viewer, analyser): (&Vector3<f64>, &Film),
    normal: &Vector3<f64>,
) -> f64 {
    let (cos_l, cos_v) = (normal.dot(to_light), normal.dot(to_viewer));
    let half = to_light + to_viewer;
    let length = half.norm();
    if !(alpha > 0.0 && cos_l > 0.0 && cos_v > 0.0 && length > 0.0) {
        return 0.0;
    }
    let half = half / length;
    let cos_h = normal.dot(&half);
    if cos_h <= 0.0 {
        return 0.0;
    }
    let mirrored = film_reflectance(index, &-to_light, &half, source, analyser);
    mirrored * ggx_ndf(cos_h, alpha) * smith_g1(cos_l, alpha) * smith_g1(cos_v, alpha)
        / (4.0 * cos_l * cos_v)
}

#[cfg(test)]
#[path = "polarization_tests.rs"]
mod tests;
