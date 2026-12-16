//! The targets of a render job: each one's surface as triangles of ink or paper, and the optics
//! of that surface when the scene gives them (P24).

use etendue_core::radiometry::lobe::principled_roughness;
use etendue_scene::{CoverFinish, SurfaceSpec, TargetGeometry};
use serde::{Deserialize, Serialize};

use super::TARGET_PASS_INDEX;
use crate::target_mesh::{TargetMesh, geometry_mesh};
use crate::{Error, Result};

/// A target surface, built by the script in its frame from triangles, ink or
/// paper ([`crate::target_mesh`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobTarget {
    /// Object name.
    pub id: String,
    /// Frame it moves with.
    pub frame: String,
    /// Vertex positions in the frame, metres.
    pub positions: Vec<[f64; 3]>,
    /// Triangles (counter-clockwise from outside).
    pub triangles: Vec<[u32; 3]>,
    /// Per triangle: ink (`true`) or paper.
    pub dark: Vec<bool>,
    /// Object-index pass value.
    pub pass_index: u32,
    /// The surface's optics; absent, the script's fixed ink and paper (as before job version 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<JobSurface>,
}

/// A target surface's optics as the renderer takes them: the scene's [`SurfaceSpec`] resolved
/// into material quantities (P24).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSurface {
    /// Diffuse reflectance of the paper (the pattern's light state): the Principled BSDF's base
    /// colour, grey.
    pub white_reflectance: f64,
    /// Diffuse reflectance of the ink (the dark state).
    pub black_reflectance: f64,
    /// The surface's own dielectric front interface; absent, the surface is Lambertian (no
    /// specular layer at all).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<JobSpecular>,
    /// A transparent slab over the pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<JobCover>,
}

/// A dielectric specular interface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSpecular {
    /// Refractive index the material's Fresnel term uses: the surface's own against air, or under
    /// a cover its index relative to the cover's, `max(m, 1/m)` with `m = n_surface / n_cover`
    /// (the same normal-incidence reflectance; the renderer has no exterior medium).
    pub ior: f64,
    /// Principled roughness, `√α` of the lobe's GGX `α`
    /// (`etendue_core::radiometry::lobe`).
    pub roughness: f64,
}

/// A plane-parallel transparent cover on the pattern, from the target frame's `z = 0` to
/// `z = thickness_m`, over `rect_m`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobCover {
    /// Thickness, metres.
    pub thickness_m: f64,
    /// Refractive index.
    pub ior: f64,
    /// Principled roughness of the top face: 0 for a clear (polished) cover, `√α` of an
    /// anti-glare finish's lobe.
    pub roughness: f64,
    /// Its footprint `[x0, y0, x1, y1]` in the target frame, metres: the target's extent.
    pub rect_m: [f64; 4],
}

impl JobSurface {
    /// The render quantities of `surface` on a planar target whose pattern spans `rect_m`
    /// (`None` for a target that is not planar).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a cover on a target that is not planar.
    pub fn new(surface: &SurfaceSpec, rect_m: Option<[f64; 4]>) -> Result<Self> {
        let cover = match &surface.cover {
            None => None,
            Some(c) => Some(JobCover {
                thickness_m: c.thickness_m,
                ior: c.refractive_index,
                roughness: match c.finish {
                    CoverFinish::Clear => 0.0,
                    CoverFinish::AntiGlare { lobe_fwhm_rad } => principled_roughness(lobe_fwhm_rad),
                },
                rect_m: rect_m
                    .ok_or_else(|| Error::InvalidInput("a cover needs a planar target".into()))?,
            }),
        };
        let specular = surface.specular.as_ref().map(|s| {
            let ior = match &cover {
                None => s.refractive_index,
                Some(c) => {
                    let m = s.refractive_index / c.ior;
                    m.max(1.0 / m)
                }
            };
            JobSpecular {
                ior,
                roughness: principled_roughness(s.lobe_fwhm_rad),
            }
        });
        Ok(Self {
            white_reflectance: surface.white_reflectance,
            black_reflectance: surface.black_reflectance,
            specular,
            cover,
        })
    }
}

impl JobTarget {
    /// The job entry of target `id`, drawn at frame `frame`.
    ///
    /// # Errors
    ///
    /// As [`geometry_mesh`].
    pub fn new(id: &str, frame: &str, geometry: &TargetGeometry) -> Result<Self> {
        Ok(Self::from_mesh(id, frame, geometry_mesh(geometry)?))
    }

    /// The job entry of target `id` drawn from `mesh`, at frame `frame`.
    #[must_use]
    pub fn from_mesh(id: &str, frame: &str, mesh: TargetMesh) -> Self {
        Self {
            id: id.to_owned(),
            frame: frame.to_owned(),
            positions: mesh.positions,
            triangles: mesh.triangles,
            dark: mesh.dark,
            pass_index: TARGET_PASS_INDEX,
            surface: None,
        }
    }

    /// This target with the optics of `surface`.
    ///
    /// # Errors
    ///
    /// As [`JobSurface::new`].
    pub fn with_surface(mut self, surface: &SurfaceSpec) -> Result<Self> {
        self.surface = Some(JobSurface::new(surface, self.planar_rect())?);
        Ok(self)
    }

    /// The footprint `[x0, y0, x1, y1]` of the target's surface when it is planar (every vertex
    /// within a disk lift of `z = 0`), else `None`.
    fn planar_rect(&self) -> Option<[f64; 4]> {
        let lift = 2.0 * crate::target_mesh::DISC_LIFT_M;
        if self.positions.iter().any(|p| p[2].abs() > lift) {
            return None;
        }
        Some(self.positions.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |r, p| {
                [
                    r[0].min(p[0]),
                    r[1].min(p[1]),
                    r[2].max(p[0]),
                    r[3].max(p[1]),
                ]
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::{CoverSpec, SpecularSpec};

    fn eink() -> SurfaceSpec {
        SurfaceSpec {
            white_reflectance: 0.6,
            black_reflectance: 0.05,
            specular: Some(SpecularSpec {
                refractive_index: 1.57,
                lobe_fwhm_rad: 15f64.to_radians(),
            }),
            cover: Some(CoverSpec {
                thickness_m: 0.0016,
                refractive_index: 1.5,
                finish: CoverFinish::Clear,
                laser_scatter: None,
            }),
        }
    }

    fn rectangle() -> JobTarget {
        JobTarget::new(
            "t",
            "t",
            &TargetGeometry::Rectangle {
                width: 0.2,
                height: 0.1,
            },
        )
        .unwrap()
    }

    #[test]
    fn a_target_without_a_surface_serialises_as_before() {
        let json = serde_json::to_value(rectangle()).unwrap();
        assert!(json.get("surface").is_none());
    }

    #[test]
    fn a_surface_resolves_into_material_quantities() {
        let t = rectangle().with_surface(&eink()).unwrap();
        let s = t.surface.unwrap();
        assert_eq!((s.white_reflectance, s.black_reflectance), (0.6, 0.05));
        let cover = s.cover.unwrap();
        assert_eq!(
            (cover.thickness_m, cover.ior, cover.roughness),
            (0.0016, 1.5, 0.0)
        );
        assert_eq!(cover.rect_m, [-0.1, -0.05, 0.1, 0.05]);
        // Under the cover, the surface's interface is relative to the glass.
        let spec = s.specular.unwrap();
        assert!((spec.ior - 1.57 / 1.5).abs() < 1e-15);
        assert!((spec.roughness - principled_roughness(15f64.to_radians())).abs() < 1e-15);
        // Uncovered, it is against air; an index below the cover's is mirrored above 1.
        let mut bare = eink();
        bare.cover = None;
        let s = rectangle().with_surface(&bare).unwrap().surface.unwrap();
        assert_eq!(s.specular.unwrap().ior, 1.57);
        let mut low = eink();
        low.specular.as_mut().unwrap().refractive_index = 1.2;
        let s = rectangle().with_surface(&low).unwrap().surface.unwrap();
        assert!((s.specular.unwrap().ior - 1.5 / 1.2).abs() < 1e-15);
        // An anti-glare finish roughens the cover's top face.
        let mut glare = eink();
        glare.cover.as_mut().unwrap().finish = CoverFinish::AntiGlare { lobe_fwhm_rad: 0.2 };
        let s = rectangle().with_surface(&glare).unwrap().surface.unwrap();
        assert_eq!(s.cover.unwrap().roughness, principled_roughness(0.2));
    }

    #[test]
    fn a_cover_needs_a_planar_target() {
        let mut pole = rectangle();
        pole.positions[0][2] = 0.01;
        assert!(pole.clone().with_surface(&eink()).is_err());
        let mut uncovered = eink();
        uncovered.cover = None;
        assert!(pole.with_surface(&uncovered).is_ok());
    }
}
