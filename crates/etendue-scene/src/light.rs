//! Light sources.
//!
//! Directional lights (spot, area, annulus) emit along their local **+Z** axis — the
//! same forward axis as cameras and lasers. Renderer backends convert at
//! their edge (Blender lights emit along local −Z).

use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};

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
    /// Radiant power in watts.
    pub power_w: f64,
    /// Linear RGB colour, each channel in `[0, 1]`.
    pub color: [f64; 3],
    /// Emitter shape.
    pub shape: LightShape,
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
