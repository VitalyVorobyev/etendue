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

#[cfg(test)]
mod tests {
    use super::*;

    fn ggx(alpha: f64, theta: f64) -> f64 {
        let (c, t) = (theta.cos(), theta.tan());
        let a2 = alpha * alpha;
        a2 / (core::f64::consts::PI * c.powi(4) * (a2 + t * t).powi(2))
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
