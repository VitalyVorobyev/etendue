//! How a target's surface reflects one light into one viewer, with polarising films on either:
//! the numbers behind the studio's material view.
//!
//! The surface is a scene's [`SurfaceSpec`]: a diffuse print seen through its interface (the
//! cover's top face when it has a cover, else the print's own glossy front), and that face's
//! mirror lobe. The surface lies in the x–y plane facing +z; the light stands in the x–z plane on
//! the +x side, so its mirror direction is on the −x side; angles from the normal are signed
//! towards +x.
//!
//! **Diffuse.** `ρ/π` times the print's transfer ([`PrintTransfer`]), whose way in is for diffuse
//! light; for one direction it is `(1 − R(θᵢ))` in place of the mean, which keeps the BRDF
//! reciprocal.
//!
//! **Specular.** The GGX lobe of the face between the films. A light of some apparent size
//! widens it: the lobe's width and the light's add in quadrature. This is an approximation, and
//! what gives a polished face a lobe at all.
//!
//! **Films.** A film's angle is measured about the ray, 0 with its axis across the plane of
//! incidence (s) and a right angle in it (p). Two films at the same angle are parallel, at a right
//! angle apart crossed. Values are per unit irradiance of unpolarised light before its film.

use etendue_radiometry::{
    Film, PrintTransfer, cover_refraction_shift, film_diffuse_transmission, film_reflectance,
    fresnel_hemispherical_reflectance, fresnel_reflectance, ggx_alpha, ggx_film_reflection,
};
use etendue_scene::{CoverFinish, SurfaceSpec};
use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// A linear polariser on the light or on the camera.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilmSpec {
    /// Its axis about the ray, radians from the direction across the plane of incidence.
    pub angle_rad: f64,
    /// Transmittance along its axis, in `(0, 1]`.
    pub transmittance: f64,
    /// Extinction ratio, `≥ 1`: transmittance along the axis over that across it.
    pub extinction: f64,
}

/// What a surface is lit and seen by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// The light's direction from the normal, radians, in `[0, π/2)`.
    pub light_rad: f64,
    /// The viewer's, in the plane of incidence, radians, in `(−π/2, π/2)`; negative on the
    /// mirror side.
    pub view_rad: f64,
    /// The light's apparent size, full width, radians, in `(0, π)`.
    pub light_size_rad: f64,
    /// Share of the diffuse light whose polarisation the print scrambles, in `[0, 1]`.
    pub depolarisation: f64,
    /// The film on the light.
    #[serde(default)]
    pub light_film: Option<FilmSpec>,
    /// The film on the camera.
    #[serde(default)]
    pub camera_film: Option<FilmSpec>,
}

/// The surface seen from one direction. BRDFs in sr⁻¹.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Seen {
    /// The direction, radians from the normal in the plane of incidence.
    pub view_rad: f64,
    /// Diffuse BRDF of the pattern's light state.
    pub white: f64,
    /// Diffuse BRDF of its dark state.
    pub black: f64,
    /// BRDF of the interface's mirror lobe, the same over both.
    pub mirrored: f64,
    /// Michelson contrast of light to dark, the mirror lobe over both; 0 without light.
    pub contrast: f64,
    /// Degree of linear polarisation of the light coming off the light state, before the
    /// camera's film.
    pub polarised: f64,
}

/// One set of films at the asked geometry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Films {
    /// Without films.
    pub none: Seen,
    /// The films parallel.
    pub parallel: Seen,
    /// The films crossed.
    pub crossed: Seen,
}

/// The two lobes over the hemisphere, for a 3-D plot: row by row, polar angle by azimuth.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lobes {
    /// Polar angles from the normal, radians.
    pub polar_rad: Vec<f64>,
    /// Azimuths from +x, radians, the full turn without its end.
    pub azimuth_rad: Vec<f64>,
    /// Diffuse BRDF of the light state.
    pub white: Vec<f64>,
    /// BRDF of the mirror lobe.
    pub mirrored: Vec<f64>,
}

/// A surface's reflection (module docs).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MaterialReport {
    /// At the asked direction.
    pub seen: Seen,
    /// Over the plane of incidence.
    pub curve: Vec<Seen>,
    /// Over the hemisphere.
    pub lobes: Lobes,
    /// The asked geometry under no films, parallel ones and crossed ones: the light's film as
    /// asked (an ideal one across the plane of incidence when there is none), the camera's turned.
    pub films: Films,
    /// Share of the light the face mirrors at the light's angle, through the films.
    pub mirror_reflectance: f64,
    /// How far the cover's refraction shifts the pattern at the asked direction, metres; 0
    /// without a cover.
    pub shift_m: f64,
}

/// A step of the in-plane curve and of the lobes' polar angle, degrees.
const STEP_DEG: f64 = 1.0;
/// The curve's and the lobes' largest angle, degrees.
const LAST_DEG: i32 = 88;
/// Azimuths of the lobes.
const AZIMUTHS: usize = 72;

/// The interface and the print under it.
struct Surface {
    white: f64,
    black: f64,
    transfer: PrintTransfer,
    /// The face's index and the lobe's width.
    face: Option<(f64, f64)>,
    /// `1 − r̄ₑ` of the face.
    diffuse_in: f64,
}

impl Surface {
    fn new(s: &SurfaceSpec) -> Self {
        let (transfer, face) = match (&s.cover, &s.specular) {
            (Some(c), _) => {
                let lobe = match c.finish {
                    CoverFinish::Clear => 0.0,
                    CoverFinish::AntiGlare { lobe_fwhm_rad } => lobe_fwhm_rad,
                };
                let n = c.refractive_index;
                (PrintTransfer::covered(n), Some((n, lobe)))
            }
            (None, Some(f)) => {
                let n = f.refractive_index;
                (PrintTransfer::front(n), Some((n, f.lobe_fwhm_rad)))
            }
            (None, None) => (PrintTransfer::bare(), None),
        };
        Self {
            white: s.white_reflectance,
            black: s.black_reflectance,
            transfer,
            face,
            diffuse_in: face.map_or(1.0, |(n, _)| 1.0 - fresnel_hemispherical_reflectance(n)),
        }
    }

    /// `[white, black, mirrored]` for light from `l` seen from `v` between the films.
    fn brdf(&self, g: &Geometry, l: &Ray, v: &Ray) -> [f64; 3] {
        if l.to.z <= 0.0 || v.to.z <= 0.0 {
            return [0.0; 3];
        }
        let way_in = self.face.map_or(1.0, |(n, _)| {
            (1.0 - fresnel_reflectance(l.to.z, n)) / self.diffuse_in
        });
        let cos = l.film.axis.dot(&v.film.axis);
        let cos2 = (cos * cos).min(1.0);
        let films = film_diffuse_transmission(&l.film, &v.film, cos2, g.depolarisation);
        let diffuse = |rho: f64| {
            rho * core::f64::consts::FRAC_1_PI * self.transfer.factor(rho, v.to.z) * way_in * films
        };
        let mirrored = self.face.map_or(0.0, |(n, lobe)| {
            let width = (lobe * lobe + g.light_size_rad * g.light_size_rad).sqrt();
            // The mapping's lobe is at most a half turn wide.
            let alpha = ggx_alpha(width.min(core::f64::consts::PI));
            let normal = Vector3::z();
            ggx_film_reflection(alpha, n, (&l.to, &l.film), (&v.to, &v.film), &normal)
        });
        [diffuse(self.white), diffuse(self.black), mirrored]
    }

    fn seen(&self, g: &Geometry, view_rad: f64) -> Seen {
        let l = Ray::new(in_plane(g.light_rad), g.light_film);
        let to = in_plane(view_rad);
        let [white, black, mirrored] = self.brdf(g, &l, &Ray::new(to, g.camera_film));
        let total = white + black + 2.0 * mirrored;
        // The Stokes parameters of the light state's light, by four ideal analysers.
        let through = |deg: f64| {
            let film = FilmSpec {
                angle_rad: deg.to_radians(),
                transmittance: 1.0,
                extinction: f64::INFINITY,
            };
            let [w, _, m] = self.brdf(g, &l, &Ray::new(to, Some(film)));
            w + m
        };
        let [a, b, c, d] = [0.0, 45.0, 90.0, 135.0].map(through);
        let (all, s1, s2) = (a + c, a - c, b - d);
        Seen {
            view_rad,
            white,
            black,
            mirrored,
            contrast: ratio(white - black, total),
            polarised: ratio((s1 * s1 + s2 * s2).sqrt(), all),
        }
    }
}

fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

/// A direction from the surface, and the film across it.
struct Ray {
    to: Vector3<f64>,
    film: Film,
}

impl Ray {
    fn new(to: Vector3<f64>, film: Option<FilmSpec>) -> Self {
        let Some(f) = film else {
            return Self {
                film: Film::none(&to),
                to,
            };
        };
        // Across the plane of incidence as seen along this ray; along y itself any axis will do.
        let across = Vector3::y() - to * to.y;
        let across = if across.norm() > 1e-9 {
            across.normalize()
        } else {
            Vector3::x()
        };
        let (s, c) = (libm::sin(f.angle_rad), libm::cos(f.angle_rad));
        Self {
            film: Film {
                axis: across * c + across.cross(&to) * s,
                along: f.transmittance,
                across: f.transmittance / f.extinction,
            },
            to,
        }
    }
}

fn in_plane(rad: f64) -> Vector3<f64> {
    Vector3::new(libm::sin(rad), 0.0, libm::cos(rad))
}

/// How `surface` reflects at `g` (module docs).
///
/// # Errors
///
/// [`Error::InvalidInput`] for an angle, a size, a share or a film outside its range.
pub fn evaluate(surface: &SurfaceSpec, g: &Geometry) -> Result<MaterialReport> {
    check(g)?;
    let s = Surface::new(surface);
    let curve = (-LAST_DEG..=LAST_DEG)
        .map(|d| s.seen(g, (f64::from(d) * STEP_DEG).to_radians()))
        .collect();

    let light = Ray::new(in_plane(g.light_rad), g.light_film);
    let polar_rad: Vec<f64> = (0..=LAST_DEG / 2)
        .map(|d| (2.0 * f64::from(d) * STEP_DEG).to_radians())
        .collect();
    let azimuth_rad: Vec<f64> = (0..AZIMUTHS)
        .map(|i| i as f64 / AZIMUTHS as f64 * core::f64::consts::TAU)
        .collect();
    let (mut white, mut mirrored) = (Vec::new(), Vec::new());
    for &t in &polar_rad {
        for &p in &azimuth_rad {
            let r = libm::sin(t);
            let to = Vector3::new(r * libm::cos(p), r * libm::sin(p), libm::cos(t));
            let [w, _, m] = s.brdf(g, &light, &Ray::new(to, g.camera_film));
            white.push(w);
            mirrored.push(m);
        }
    }

    let film = g.light_film.unwrap_or(FilmSpec {
        angle_rad: 0.0,
        transmittance: 1.0,
        extinction: f64::INFINITY,
    });
    let under = |films: Option<f64>| {
        let g = Geometry {
            light_film: films.map(|_| film),
            camera_film: films.map(|turn| FilmSpec {
                angle_rad: film.angle_rad + turn,
                ..g.camera_film.unwrap_or(film)
            }),
            ..*g
        };
        s.seen(&g, g.view_rad)
    };
    let films = Films {
        none: under(None),
        parallel: under(Some(0.0)),
        crossed: under(Some(core::f64::consts::FRAC_PI_2)),
    };

    let mirror_reflectance = s.face.map_or(0.0, |(n, _)| {
        let out = Ray::new(in_plane(-g.light_rad), g.camera_film);
        film_reflectance(n, &-light.to, &Vector3::z(), &light.film, &out.film)
    });
    let shift_m = surface.cover.as_ref().map_or(0.0, |c| {
        cover_refraction_shift(c.thickness_m, c.refractive_index, libm::cos(g.view_rad))
    });
    Ok(MaterialReport {
        seen: s.seen(g, g.view_rad),
        curve,
        lobes: Lobes {
            polar_rad,
            azimuth_rad,
            white,
            mirrored,
        },
        films,
        mirror_reflectance,
        shift_m,
    })
}

fn check(g: &Geometry) -> Result<()> {
    let right = core::f64::consts::FRAC_PI_2;
    let film = |f: &Option<FilmSpec>| {
        f.is_none_or(|f| {
            f.angle_rad.is_finite()
                && f.transmittance > 0.0
                && f.transmittance <= 1.0
                && f.extinction >= 1.0
        })
    };
    let problem = if !(g.light_rad >= 0.0 && g.light_rad < right) {
        "the light's angle must be from 0° to below 90°"
    } else if !(g.view_rad > -right && g.view_rad < right) {
        "the viewer's angle must be within 90° of the normal"
    } else if !(g.light_size_rad > 0.0 && g.light_size_rad < core::f64::consts::PI) {
        "the light's apparent size must be above 0° and below 180°"
    } else if !(0.0..=1.0).contains(&g.depolarisation) {
        "the depolarised share must be from 0 to 1"
    } else if !(film(&g.light_film) && film(&g.camera_film)) {
        "a film needs a transmittance above 0 and up to 1, and an extinction ratio of 1 or more"
    } else {
        return Ok(());
    };
    Err(Error::InvalidInput {
        reason: problem.into(),
    })
}

#[cfg(test)]
#[path = "material_tests.rs"]
mod tests;
