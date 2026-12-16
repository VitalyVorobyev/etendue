//! A target's surface optics: how its pattern reflects light, and the transparent cover over it.
//!
//! A [`SurfaceSpec`] describes the pattern's two states (the light squares or rings and the dark
//! ones) as Lambertian reflectances at the cell's working wavelength, an optional specular front
//! interface of the surface itself, and an optional protective cover. A target without one is
//! drawn as it always was: fixed ink and paper.
//!
//! Angles are radians, as everywhere in a scene. The cover's `thickness_m` and
//! `refractive_index` carry the names calibration-rs's dataset `target_cover` uses; a scene's
//! cover is ground truth, so its thickness is always stated.

use serde::{Deserialize, Serialize};

use crate::validate::Issues;

/// The optics of a target's surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SurfaceSpec {
    /// Diffuse (Lambertian) reflectance of the pattern's light state at the cell's wavelength,
    /// in `[0, 1]`.
    pub white_reflectance: f64,
    /// Diffuse (Lambertian) reflectance of the pattern's dark state at the cell's wavelength,
    /// in `[0, 1]` and at most `white_reflectance`.
    pub black_reflectance: f64,
    /// The surface's own front interface (a film, a laminate, glossy ink); absent, the surface
    /// is purely diffuse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<SpecularSpec>,
    /// A transparent protective layer over the pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<CoverSpec>,
}

/// A specular interface: Fresnel reflection with a rough lobe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SpecularSpec {
    /// Refractive index of the interface, `> 1`. Its normal-incidence reflectance is
    /// `F0 = ((n − 1) / (n + 1))²`.
    pub refractive_index: f64,
    /// Full width at half maximum of the specular lobe, radians, in `(0, π)`.
    pub lobe_fwhm_rad: f64,
}

/// A transparent plane-parallel cover over the pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CoverSpec {
    /// Thickness, metres, `> 0`.
    pub thickness_m: f64,
    /// Refractive index, `> 1`; default 1.5 (a typical glass or acrylic).
    #[serde(default = "default_refractive_index")]
    pub refractive_index: f64,
    /// The cover's top surface.
    pub finish: CoverFinish,
    /// Where a laser line on the target scatters; absent, the finish decides
    /// ([`CoverSpec::laser_scatter`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_scatter: Option<LaserScatter>,
}

/// Where a laser line projected on a covered target scatters (calibration-rs's `laser_scatter`,
/// with its names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LaserScatter {
    /// On the cover's top face (a matte or anti-glare top): the line lies the cover's thickness
    /// above the pattern and the cameras see it directly, without refraction.
    CoverTop,
    /// On the pattern under the cover (a clear cover over a diffuse pattern, such as an e-paper
    /// display's front glass): the laser's rays refract entering the cover, scatter on the
    /// pattern, and the cameras see the line through the cover, refracted again.
    Pattern,
}

impl CoverSpec {
    /// Where a laser line scatters: the stated [`CoverSpec::laser_scatter`], else
    /// [`LaserScatter::Pattern`] under a clear cover and [`LaserScatter::CoverTop`] on an
    /// anti-glare one.
    #[must_use]
    pub fn laser_scatter(&self) -> LaserScatter {
        self.laser_scatter.unwrap_or(match self.finish {
            CoverFinish::Clear => LaserScatter::Pattern,
            CoverFinish::AntiGlare { .. } => LaserScatter::CoverTop,
        })
    }
}

/// Serde default of a cover's refractive index.
fn default_refractive_index() -> f64 {
    1.5
}

/// A cover's top surface, tagged on `type`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum CoverFinish {
    /// Polished: a mirror-like Fresnel reflection.
    Clear,
    /// Textured: the Fresnel reflection spread into a lobe.
    AntiGlare {
        /// Full width at half maximum of the reflected lobe, radians, in `(0, π)`.
        lobe_fwhm_rad: f64,
    },
}

impl SurfaceSpec {
    /// Physical-range checks, reported under `path`.
    pub(crate) fn check(&self, issues: &mut Issues, path: &str) {
        for (field, value) in [
            ("white_reflectance", self.white_reflectance),
            ("black_reflectance", self.black_reflectance),
        ] {
            if !(value.is_finite() && (0.0..=1.0).contains(&value)) {
                issues.push(
                    format!("{path}.{field}"),
                    format!("must be in [0, 1], got {value}"),
                );
            }
        }
        if self.black_reflectance > self.white_reflectance {
            issues.push(
                format!("{path}.black_reflectance"),
                format!(
                    "must be at most white_reflectance ({}), got {}",
                    self.white_reflectance, self.black_reflectance
                ),
            );
        }
        if let Some(s) = &self.specular {
            check_index(
                issues,
                &format!("{path}.specular.refractive_index"),
                s.refractive_index,
            );
            check_lobe(
                issues,
                &format!("{path}.specular.lobe_fwhm_rad"),
                s.lobe_fwhm_rad,
            );
        }
        if let Some(c) = &self.cover {
            issues.check_positive(&format!("{path}.cover.thickness_m"), c.thickness_m);
            check_index(
                issues,
                &format!("{path}.cover.refractive_index"),
                c.refractive_index,
            );
            if let CoverFinish::AntiGlare { lobe_fwhm_rad } = c.finish {
                check_lobe(
                    issues,
                    &format!("{path}.cover.finish.lobe_fwhm_rad"),
                    lobe_fwhm_rad,
                );
            }
        }
    }
}

fn check_index(issues: &mut Issues, path: &str, n: f64) {
    if !(n.is_finite() && n > 1.0) {
        issues.push(path, format!("must be finite and > 1, got {n}"));
    }
}

fn check_lobe(issues: &mut Issues, path: &str, fwhm: f64) {
    if !(fwhm.is_finite() && fwhm > 0.0 && fwhm < std::f64::consts::PI) {
        issues.push(path, format!("must be in (0, π), got {fwhm}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eink() -> SurfaceSpec {
        SurfaceSpec {
            white_reflectance: 0.2,
            black_reflectance: 0.025,
            specular: Some(SpecularSpec {
                refractive_index: 1.57,
                lobe_fwhm_rad: 15f64.to_radians(),
            }),
            cover: Some(CoverSpec {
                thickness_m: 0.002,
                refractive_index: 1.5,
                finish: CoverFinish::AntiGlare { lobe_fwhm_rad: 0.2 },
                laser_scatter: None,
            }),
        }
    }

    /// The paths of the issues `surface` has.
    fn issues(surface: &SurfaceSpec) -> Vec<String> {
        let mut issues = Issues::default();
        surface.check(&mut issues, "s");
        issues
            .into_error()
            .issues
            .into_iter()
            .map(|i| i.path)
            .collect()
    }

    #[test]
    fn a_physical_surface_passes() {
        assert!(issues(&eink()).is_empty());
        let plain = SurfaceSpec {
            specular: None,
            cover: None,
            ..eink()
        };
        assert!(issues(&plain).is_empty());
    }

    #[test]
    fn reflectances_are_fractions_and_black_is_darker() {
        let mut s = eink();
        s.white_reflectance = 1.2;
        s.black_reflectance = -0.1;
        assert_eq!(issues(&s), ["s.white_reflectance", "s.black_reflectance"]);
        s.white_reflectance = f64::NAN;
        s.black_reflectance = 0.1;
        assert_eq!(issues(&s), ["s.white_reflectance"]);
        s.white_reflectance = 0.3;
        s.black_reflectance = 0.4;
        assert_eq!(issues(&s), ["s.black_reflectance"]);
    }

    #[test]
    fn the_specular_interface_needs_an_index_above_one_and_a_lobe() {
        let mut s = eink();
        s.specular = Some(SpecularSpec {
            refractive_index: 1.0,
            lobe_fwhm_rad: 0.0,
        });
        assert_eq!(
            issues(&s),
            ["s.specular.refractive_index", "s.specular.lobe_fwhm_rad"]
        );
        s.specular = Some(SpecularSpec {
            refractive_index: f64::INFINITY,
            lobe_fwhm_rad: std::f64::consts::PI,
        });
        assert_eq!(
            issues(&s),
            ["s.specular.refractive_index", "s.specular.lobe_fwhm_rad"]
        );
    }

    #[test]
    fn the_cover_needs_a_thickness_an_index_and_a_lobe() {
        let mut s = eink();
        s.cover = Some(CoverSpec {
            thickness_m: 0.0,
            refractive_index: 0.9,
            finish: CoverFinish::AntiGlare {
                lobe_fwhm_rad: -0.1,
            },
            laser_scatter: None,
        });
        assert_eq!(
            issues(&s),
            [
                "s.cover.thickness_m",
                "s.cover.refractive_index",
                "s.cover.finish.lobe_fwhm_rad"
            ]
        );
        s.cover = Some(CoverSpec {
            thickness_m: 0.001,
            refractive_index: 1.5,
            finish: CoverFinish::Clear,
            laser_scatter: None,
        });
        assert!(issues(&s).is_empty());
    }

    #[test]
    fn it_round_trips_and_the_cover_index_defaults() {
        let s = eink();
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<SurfaceSpec>(&text).unwrap(), s);
        let cover: CoverSpec =
            serde_json::from_str(r#"{"thickness_m": 0.001, "finish": {"type": "clear"}}"#).unwrap();
        assert_eq!(cover.refractive_index, 1.5);
        assert_eq!(cover.laser_scatter, None);
        // A clear cover passes the line to the pattern, an anti-glare one scatters it on top,
        // and a stated scatter overrides either.
        assert_eq!(cover.laser_scatter(), LaserScatter::Pattern);
        let matte: CoverSpec = serde_json::from_str(
            r#"{"thickness_m": 0.001, "finish": {"type": "anti_glare", "lobe_fwhm_rad": 0.2}}"#,
        )
        .unwrap();
        assert_eq!(matte.laser_scatter(), LaserScatter::CoverTop);
        let stated: CoverSpec = serde_json::from_str(
            r#"{"thickness_m": 0.001, "finish": {"type": "clear"}, "laser_scatter": "cover_top"}"#,
        )
        .unwrap();
        assert_eq!(stated.laser_scatter(), LaserScatter::CoverTop);
        assert_eq!(
            serde_json::to_value(&stated).unwrap()["laser_scatter"],
            "cover_top"
        );
        assert!(
            serde_json::from_str::<CoverSpec>(
                r#"{"thickness_m": 0.001, "finish": {"type": "clear"}, "laser_scatter": "ink"}"#
            )
            .is_err()
        );
        let glare: CoverFinish =
            serde_json::from_str(r#"{"type": "anti_glare", "lobe_fwhm_rad": 0.3}"#).unwrap();
        assert_eq!(glare, CoverFinish::AntiGlare { lobe_fwhm_rad: 0.3 });
        let extra = r#"{"white_reflectance": 0.7, "black_reflectance": 0.05, "gloss": 1}"#;
        assert!(serde_json::from_str::<SurfaceSpec>(extra).is_err());
    }
}
