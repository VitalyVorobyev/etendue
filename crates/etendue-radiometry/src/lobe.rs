//! A specular interface's reflection: its Fresnel reflectance at normal incidence, and the GGX
//! roughness of a lobe of given width (P24, target surface optics).
//!
//! # GGX from a lobe's FWHM
//!
//! The GGX (Trowbridge–Reitz) distribution of microfacet normals, `θ` from the macro normal,
//! `D(θ) = α² / (π cos⁴θ (α² + tan²θ)²)`, falls from its peak as
//!
//! ```text
//! D(θ) / D(0) = (α² / (α² cos²θ + sin²θ))².
//! ```
//!
//! It is half its peak where `α² / (α² cos²θ + sin²θ) = 1/√2`, i.e. at `sin θ = s` with
//! `α² = s² / (√2 − 1 + s²)`. [`ggx_alpha`] takes `s = sin(FWHM/4)`: the **facet-normal
//! distribution** is at half maximum at `θ = FWHM/4` from the normal. A facet tilted `θ` mirrors a
//! ray by `2θ`, so at normal incidence the reflected lobe is at half maximum `FWHM/2` from the
//! mirror direction, a full width of `FWHM`. That holds for the facet distribution alone: the
//! reflected radiance also carries the BRDF's `1/(4 cos θᵢ cos θₒ)`, masking–shadowing and the
//! Fresnel term's variation across the lobe. At normal incidence it goes as `D(θ)/cos 2θ`, 3.5 %
//! above half its peak at the half-width of a 30° lobe; those factors, and the lobe's shape off
//! normal incidence, are not in the mapping.
//!
//! Blender's Principled BSDF takes `roughness = √α` (it squares its roughness into `α`):
//! [`principled_roughness`].
//!
//! # The reflected lobe
//!
//! [`ggx_reflection`] is the microfacet BRDF of that interface, the one the renderer gives a
//! rough glass face: with `h` the half vector of the unit directions `l` (to the light) and
//! `v` (to the viewer),
//!
//! ```text
//! f = F(l·h) · D(h) · G₁(l) · G₁(v) / (4 (n·l)(n·v)),    G₁(x) = 2 / (1 + √(1 + α² tan²θₓ)),
//! ```
//!
//! `F` the unpolarised Fresnel reflectance and `G₁` Smith's masking for GGX. A surface under
//! irradiance `E` has the radiance `f·E` towards `v`. A polished face (`α = 0`) reflects into
//! the mirror direction alone: its BRDF away from it is zero.

use nalgebra::Vector3;

/// The normal-incidence Fresnel reflectance of an interface between air and a medium of index
/// `n`: `F0 = ((n − 1)/(n + 1))²` (0.04 for `n = 1.5`).
#[must_use]
pub fn fresnel_f0(n: f64) -> f64 {
    let r = (n - 1.0) / (n + 1.0);
    r * r
}

/// The GGX `α` of a specular lobe of full width at half maximum `fwhm_rad` (module docs):
/// `α² = s² / (√2 − 1 + s²)`, `s = sin(FWHM/4)`.
#[must_use]
pub fn ggx_alpha(fwhm_rad: f64) -> f64 {
    let s = libm::sin(0.25 * fwhm_rad);
    let s2 = s * s;
    (s2 / (core::f64::consts::SQRT_2 - 1.0 + s2)).sqrt()
}

/// Blender's Principled BSDF roughness for a lobe of `fwhm_rad`: `√α`, `α` from [`ggx_alpha`].
#[must_use]
pub fn principled_roughness(fwhm_rad: f64) -> f64 {
    ggx_alpha(fwhm_rad).sqrt()
}

/// The GGX reflection BRDF (sr⁻¹) of an interface of index `index` and GGX `alpha`, lit from
/// the unit direction `to_light` and seen from the unit direction `to_viewer`, `normal` its
/// unit normal on their side (module docs). Zero for a polished face (`alpha = 0`), and when
/// either direction is below the surface.
///
/// Only `+ − × ÷` and `sqrt`: the same bits natively and in wasm.
#[must_use]
pub fn ggx_reflection(
    alpha: f64,
    index: f64,
    to_light: &Vector3<f64>,
    to_viewer: &Vector3<f64>,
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
    let d = ggx_ndf(cos_h, alpha);
    let fresnel = crate::fresnel::fresnel_reflectance(to_light.dot(&half), index);
    fresnel * d * smith_g1(cos_l, alpha) * smith_g1(cos_v, alpha) / (4.0 * cos_l * cos_v)
}

/// `tan²θ` from `cos θ`.
fn tan2(c: f64) -> f64 {
    (1.0 - c * c).max(0.0) / (c * c)
}

/// The GGX (Trowbridge–Reitz) distribution of microfacet normals (sr⁻¹) at `cos_h`, the cosine of
/// the facet normal's angle to the macro normal, for roughness `alpha`:
/// `D = α² / (π cos⁴θ (α² + tan²θ)²)`, normalised so that `∫ D cos θ dω = 1` over the
/// hemisphere (module docs). The same as `α² / (π ((α² − 1) cos²θ + 1)²)`.
#[must_use]
pub fn ggx_ndf(cos_h: f64, alpha: f64) -> f64 {
    let a2 = alpha * alpha;
    let c2 = cos_h * cos_h;
    let lobe = a2 + tan2(cos_h);
    a2 / (core::f64::consts::PI * c2 * c2 * lobe * lobe)
}

/// Smith's masking function for GGX, `G₁ = 2 / (1 + √(1 + α² tan²θ))`, at `cos` = the cosine of
/// the direction's angle to the macro normal, for roughness `alpha` (module docs).
#[must_use]
pub fn smith_g1(cos: f64, alpha: f64) -> f64 {
    2.0 / (1.0 + (1.0 + alpha * alpha * tan2(cos)).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rough face sends back what Fresnel reflects: the BRDF's cosine-weighted integral over
    /// the viewer's hemisphere is `F` (to the percent masking leaves at these widths), by a
    /// midpoint rule in the half vector's angles about the mirror direction.
    #[test]
    fn the_reflected_lobe_carries_the_fresnel_reflectance() {
        let n = Vector3::z();
        for (alpha, incidence) in [(0.02_f64, 0.0_f64), (0.05, 0.5), (0.1, 0.3)] {
            let l = Vector3::new(incidence.sin(), 0.0, incidence.cos());
            let (steps, mut sum) = (600, 0.0);
            // v over the hemisphere: polar angle from the normal and azimuth.
            for i in 0..steps {
                let theta = (i as f64 + 0.5) / steps as f64 * core::f64::consts::FRAC_PI_2;
                for j in 0..steps {
                    let phi = (j as f64 + 0.5) / steps as f64 * core::f64::consts::TAU;
                    let v = Vector3::new(
                        theta.sin() * phi.cos(),
                        theta.sin() * phi.sin(),
                        theta.cos(),
                    );
                    sum += ggx_reflection(alpha, 1.5, &l, &v, &n) * theta.cos() * theta.sin();
                }
            }
            let reflected = sum * core::f64::consts::FRAC_PI_2 * core::f64::consts::TAU
                / (steps * steps) as f64;
            let fresnel = crate::fresnel::fresnel_reflectance(incidence.cos(), 1.5);
            assert!(
                (reflected / fresnel - 1.0).abs() < 0.03,
                "α {alpha}, {incidence} rad: {reflected} against {fresnel}"
            );
        }
        // A polished face has no lobe.
        let l = Vector3::new(0.3_f64.sin(), 0.0, 0.3_f64.cos());
        assert_eq!(ggx_reflection(0.0, 1.5, &l, &l, &n), 0.0);
    }

    fn ggx(alpha: f64, theta: f64) -> f64 {
        let (c, t) = (theta.cos(), theta.tan());
        let a2 = alpha * alpha;
        a2 / (core::f64::consts::PI * c.powi(4) * (a2 + t * t).powi(2))
    }

    #[test]
    fn the_distribution_and_the_masking() {
        // D is normalised, ∫ D cos θ dω = 1 (midpoint in θ), and equals the textbook form.
        for alpha in [0.05_f64, 0.2, 0.6] {
            let steps = 200_000;
            let mut sum = 0.0;
            for i in 0..steps {
                let t = (f64::from(i) + 0.5) / f64::from(steps) * core::f64::consts::FRAC_PI_2;
                sum += ggx_ndf(t.cos(), alpha) * t.cos() * t.sin();
            }
            let total =
                sum * core::f64::consts::TAU * core::f64::consts::FRAC_PI_2 / f64::from(steps);
            assert!((total - 1.0).abs() < 1e-6, "α {alpha}: {total}");
            for c in [1.0_f64, 0.9, 0.5] {
                let a2 = alpha * alpha;
                let textbook = a2 / (core::f64::consts::PI * ((a2 - 1.0) * c * c + 1.0).powi(2));
                assert!((ggx_ndf(c, alpha) / textbook - 1.0).abs() < 1e-12);
            }
            assert!((ggx_ndf(0.7, alpha) - ggx(alpha, 0.7f64.acos())).abs() < 1e-12);
        }
        // G₁: 1 at normal incidence, falling towards grazing; Walter et al. (2007) eq. 34.
        assert_eq!(smith_g1(1.0, 0.3), 1.0);
        let (c, a) = (0.5_f64, 0.3_f64);
        let t = (1.0 - c * c).sqrt() / c;
        assert!((smith_g1(c, a) - 2.0 / (1.0 + (1.0 + a * a * t * t).sqrt())).abs() < 1e-15);
    }

    /// calib-light's lobe takes Schlick's Fresnel and Schlick–GGX shadowing
    /// (`k = (α + 1)²/8`); etendue's the exact Fresnel and Smith's `G₁` (Walter et al. 2007). At
    /// FWHM 15°, n = 1.57, light and viewer at ±30° (the mirror direction) calib-light's BRDF is
    /// 0.93× this one, at ±60° 0.60× (ADR 0013's table).
    #[test]
    fn exact_fresnel_and_smith_against_schlick() {
        let (n, alpha) = (1.57, ggx_alpha(15f64.to_radians()));
        let normal = Vector3::z();
        for (deg, ratio) in [(30.0_f64, 0.93), (60.0, 0.60)] {
            let t = deg.to_radians();
            let (l, v) = (
                Vector3::new(t.sin(), 0.0, t.cos()),
                Vector3::new(-t.sin(), 0.0, t.cos()),
            );
            let exact = ggx_reflection(alpha, n, &l, &v, &normal);
            let (cl, cv) = (t.cos(), t.cos());
            let f0 = fresnel_f0(n);
            let schlick = f0 + (1.0 - f0) * (1.0 - l.dot(&Vector3::z())).powi(5);
            let k = (alpha + 1.0) * (alpha + 1.0) / 8.0;
            let g = cl / (cl * (1.0 - k) + k) * cv / (cv * (1.0 - k) + k);
            let calib_light = ggx_ndf(1.0, alpha) * schlick * g / (4.0 * cl * cv);
            let r = calib_light / exact;
            assert!((r - ratio).abs() < 0.01, "{deg}°: {r}");
        }
    }

    #[test]
    fn f0_of_glass() {
        assert!((fresnel_f0(1.5) - 0.04).abs() < 1e-15);
        assert_eq!(fresnel_f0(1.0), 0.0);
    }

    #[test]
    fn the_distribution_is_half_its_peak_at_a_quarter_of_the_fwhm() {
        for fwhm_deg in [1.0_f64, 5.0, 15.0, 40.0, 90.0] {
            let fwhm = fwhm_deg.to_radians();
            let alpha = ggx_alpha(fwhm);
            let ratio = ggx(alpha, fwhm / 4.0) / ggx(alpha, 0.0);
            assert!((ratio - 0.5).abs() < 1e-12, "{fwhm_deg}°: {ratio}");
        }
    }

    #[test]
    fn narrow_lobes_go_as_their_width() {
        // For small θ: α ≈ s / √(√2 − 1), and Blender's roughness is √α.
        let fwhm = 1e-3;
        let s = (fwhm / 4.0_f64).sin();
        let alpha = s / (core::f64::consts::SQRT_2 - 1.0).sqrt();
        assert!((ggx_alpha(fwhm) / alpha - 1.0).abs() < 1e-6);
        assert!((principled_roughness(fwhm) - ggx_alpha(fwhm).sqrt()).abs() < 1e-15);
    }
}
