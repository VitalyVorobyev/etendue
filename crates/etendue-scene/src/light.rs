//! Light sources.
//!
//! Directional lights (spot, area, annulus) emit along their local **+Z** axis — the
//! same forward axis as cameras and lasers. Renderer backends convert at
//! their edge (Blender lights emit along local −Z).

use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};

use crate::film::PolariserSpec;
use crate::frame::FrameRef;

/// A light source.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LightSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame.
    pub parent: FrameRef,
    /// Pose of the light in its parent (maps light → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// Radiant power in watts, before its film.
    pub power_w: f64,
    /// Linear RGB colour, each channel in `[0, 1]`.
    pub color: [f64; 3],
    /// Emitter shape.
    pub shape: LightShape,
    /// A polarising film over the emitter (an `area` or an `annulus` light).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub film: Option<PolariserSpec>,
}

impl LightSpec {
    /// The radiant power that leaves the light, watts: `power_w` less what its film takes.
    #[must_use]
    pub fn power_out_w(&self) -> f64 {
        self.film
            .map_or(self.power_w, |f| self.power_w * f.mean_transmittance())
    }
}

/// Emitter shape, tagged on `type`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LightShape {
    /// Isotropic point (or small sphere) light.
    Point {
        /// Emitter radius in metres (`0` = ideal point).
        radius_m: f64,
    },
    /// Cone light along local +Z.
    Spot {
        /// Full cone angle in radians, in `(0, π)`.
        cone_angle: f64,
        /// Soft-edge fraction of the cone, in `[0, 1]`.
        blend: f64,
    },
    /// Rectangular area light in the local `z = 0` plane, emitting along +Z.
    Area {
        /// Extent `[x, y]` in metres.
        size_m: [f64; 2],
    },
    /// A flat ring (a light table) in the local `z = 0` plane, centred on the
    /// origin, emitting along +Z as an ideal Lambertian emitter of uniform
    /// radiance. `power_w` is the total emitted radiant power, so its area is
    /// `A = π (r_out² − r_in²)`, its exitance `M = power_w / A` and its
    /// radiance `L = M / π`.
    ///
    /// With an `edge_taper` the radiance is `L · t(r)`, `t` rising from 0 at
    /// each edge to 1 ([`AnnulusTaper`]); `power_w` is still the total emitted
    /// power, `π L · 2π ∫ t(r) r dr`.
    Annulus {
        /// Inner radius `r_in` in metres, `≥ 0` (`0` = a disc).
        inner_radius_m: f64,
        /// Outer radius `r_out` in metres, `> inner_radius_m`.
        outer_radius_m: f64,
        /// Soft edges: the radiance rolls off towards each edge. Absent = hard
        /// edges, a uniform ring.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge_taper: Option<AnnulusTaper>,
    },
    /// An indirect annular calibration station (`calib-light`'s
    /// `bowl_with_side_wall`): a concave diffuse reflector bowl plus vertical
    /// outer side wall and an inner matte-black baffle collar at `r_in`. A
    /// segmented LED emitter ring recessed behind the baffle illuminates the
    /// reflector bowl (zero direct LED-to-pupil or LED-to-target sightlines).
    IndirectAnnular {
        /// Inner aperture radius `r_in` in metres (`> 0`).
        inner_radius_m: f64,
        /// Outer reflector radius `r_out` in metres (`> inner_radius_m`).
        outer_radius_m: f64,
        /// Concave bowl rise from `r_in` to `r_out`, metres (`≥ 0`).
        bowl_rise_m: f64,
        /// Vertical outer side-wall height above the bowl rim, metres (`≥ 0`).
        side_wall_height_m: f64,
        /// Inner cylindrical matte-black baffle height at `r_in`, metres (`≥ 0`).
        baffle_height_m: f64,
        /// Diffuse reflectance of the bowl and side wall at the operating
        /// wavelength, in `(0, 1]` (e.g. `0.955` for PTFE Spectralon at 405 nm).
        reflector_albedo: f64,
        /// Optional per-sector relative weights (e.g. 16 sectors for 2-shot
        /// complementary illumination). `None` distributes `power_w` uniformly
        /// across 16 sectors.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sector_weights: Option<Vec<f64>>,
    },
}

/// Soft edges of an [`LightShape::Annulus`]: over a width at each edge the
/// radiance rises from zero at the edge to the ring's full radiance as a raised
/// cosine, `t = (1 − cos(π d / w)) / 2` at the distance `d ≤ w` from the edge
/// (`calib-light`'s `edge_taper_m`). The two widths together are at most the
/// ring's own width, so the ramps do not overlap.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AnnulusTaper {
    /// Width of the ramp at the inner edge, metres, `≥ 0` (`0` = a hard edge).
    pub inner_width_m: f64,
    /// Width of the ramp at the outer edge, metres, `≥ 0` (`0` = a hard edge).
    pub outer_width_m: f64,
}

/// A uniform ambient light: the scene sits in an environment of this radiance in every direction
/// (the sky of a world, or the diffuse light of an unmodelled bright room). It is not a light
/// source with a place; it lights every surface that sees the sphere, and it is mirrored by every
/// glossy one.
///
/// An absent `ambient` in a scene is no ambient light (radiance 0).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AmbientSpec {
    /// Radiance in W/(m²·sr), uniform over the sphere, `≥ 0` (a surface that sees all of it is
    /// irradiated by `π` times this).
    pub radiance: f64,
    /// Linear RGB colour, each channel in `[0, 1]` (default white).
    #[serde(default = "AmbientSpec::white")]
    pub color: [f64; 3],
}

impl AmbientSpec {
    /// White: `[1, 1, 1]`.
    #[must_use]
    pub const fn white() -> [f64; 3] {
        [1.0, 1.0, 1.0]
    }

    /// A white ambient light of `radiance` W/(m²·sr).
    #[must_use]
    pub const fn white_of(radiance: f64) -> Self {
        Self {
            radiance,
            color: Self::white(),
        }
    }

    /// The radiance of each channel: `radiance × color`.
    #[must_use]
    pub fn rgb_radiance(&self) -> [f64; 3] {
        self.color.map(|c| c * self.radiance)
    }

    /// Report what is wrong with the radiance and the colour, under `path`.
    pub(crate) fn check(&self, issues: &mut crate::validate::Issues, path: &str) {
        issues.check_non_negative(&format!("{path}.radiance"), self.radiance);
        if !self
            .color
            .iter()
            .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
        {
            issues.push(format!("{path}.color"), "channels must be in [0, 1]");
        }
    }
}
