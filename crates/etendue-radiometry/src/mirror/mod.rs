//! The mirror footprint (P27): a fast geometric criterion for the glare a light puts on a covered
//! target, where a camera sees the light mirrored in the target's clear cover.
//!
//! # The construction
//!
//! The cover's top face is a weak plane mirror Π (Fresnel `R(θ)`, about 4 % near normal for
//! `n ≈ 1.5`, [`crate::fresnel_reflectance`]). Mirror the camera's entrance pupil `C` in Π to `C′`. A point `S` of an
//! emitter is seen mirrored at the point `P` of Π where the segment `C′S` crosses it, so a target
//! point `P` shows a reflection of the light exactly when the ray from `C′` through `P` goes on to
//! hit the emitter. The **mirror footprint** of a camera at a pose is the set of points of the
//! emitter's plane hit by the rays from `C′` through the part of the target's pattern the camera
//! sees: its image border back-projected onto Π (distortion and sensor tilt included, by the
//! view's pixel rays, [`RayView`]; etendue-core gives calibration-rs's model) and cut to the
//! pattern's rectangle. Lines map to lines under the
//! central projection from `C′`, so the footprint of that polygon is the polygon of its
//! vertices' images ([`footprint::MirrorMap`]).
//!
//! For a level target at height `h` above a pupil in the emitter's plane, `C′` is `2h` above the
//! pupil and the footprint is the visible patch scaled ×2 about the pupil (`S = 2P − C`). A tilt
//! `α` of the target turns the mirrored axis by `2α`: the point above the pupil mirrors the
//! emitter's point `h·tan 2α` from it.
//!
//! # Three tiers
//!
//! Per camera and pose, [`evaluate_glare`] gives:
//!
//! 1. **Dark field**: the footprint shares nothing with the emitter, so the light is not mirrored
//!    at all. `overlap_fraction` is the shared area over the footprint's (0 is ideal).
//! 2. **Edge-free veil**: where they share, does an edge of the emitter's radiance cross the
//!    footprint? The mirrored radiance `Lₘ(P) = R(θ_P)·L_e(S(P))` is sampled over the visible
//!    pattern, and its change across one feature pitch of the target, relative to the white's
//!    radiance with the veil on it, `|ΔLₘ| / (L_w + Lₘ)`, is reported at its maximum; a hard edge
//!    (a step, an annulus without its taper) inside the footprint is flagged. A uniform veil is
//!    harmless to detection; an edge across the pattern is not.
//! 3. **Veil contrast**: the print's white and black under the light's irradiance `E` (exact at
//!    the target's true normal, the part of the light below its horizon cut off: Lambert's
//!    contour around an annulus's circles, [`super::tilted`]; his polygon formula for a
//!    rectangle, [`super::polygon_irradiance`]), through the
//!    cover as [`PrintTransfer`] has it, give `L_w` and `L_b`; with the veil the contrast
//!    is `(L_w + Lₘ) / (L_b + Lₘ)`, its minimum and median over the visible pattern against the
//!    contrast without it. Both radiances scale with the light's power: the ratio does not
//!    depend on it.
//!
//! # Ambient light
//!
//! [`GlareOptions::ambient_radiance`] `L_a` is a uniform radiance over the sphere (the scene's
//! `ambient`). It adds the irradiance `π L_a` to the target, so the print's white and black each
//! gain `ρ·L_a`, through the cover's transfer as the light's do, and the cover's top face mirrors
//! it uniformly, `R(θ)·L_a`, into the veil of tier 3: `(L_w + Lₘ + …)/(L_b + Lₘ + …)`. A uniform
//! veil has no edge: tier 2's gradient is the emitter's alone, and the ambient light enters it
//! only through the denominator `L_w + Lₘ`. Tier 1 (dark field) is about the flat emitters and
//! does not change. The ambient light is mirrored wherever the pattern is seen, also when the
//! emitter is not (the mirrored pupil below its plane). A bare print (no interface) mirrors
//! nothing and its contrast is the ratio of its reflectances, ambient or not. With
//! `L_a = 0` every result is bit-identical to a criterion without it.
//!
//! # The surroundings
//!
//! [`evaluate_glare_in`] takes a [`Surround`]: light the criterion does not model itself, an
//! enclosure's walls (`etendue_synth::light_field`). It enters as the ambient light does: its
//! irradiance adds to the print's white and black, and the radiance it sends along the mirrored
//! ray, times `R(θ)`, adds to the veil of tier 3. Tier 2's gradient stays the emitter's (the walls'
//! light is smooth on the scale of a pitch), and tier 1 does not change. Without one
//! ([`evaluate_glare`]) every result is bit-identical to the criterion before it.
//!
//! A geometric criterion on a clear cover: it ignores the light the cover's interreflections and
//! the lens's flare add, an anti-glare finish's spread (it reports the finish), the rig or the
//! target shading the light, and the refraction that moves the pattern under the cover (about
//! `t·tan θ`). Transcendentals go through `libm` (wasm parity).

pub mod emitter;
pub mod footprint;
pub mod polygon;
mod sample;
mod types;

use nalgebra::{Point3, Vector3};

use crate::cover::PrintTransfer;
pub use emitter::EmitterShape;
use footprint::{MirrorMap, Plane, field_on_plane};
use polygon::{Pt, clip_convex, clip_half_plane, polygon_area, polygon_radius_range};
pub use types::{
    Emitter, Glare, GlareCriteria, GlareOptions, GlareTiers, Interface, Pattern, Print, RayView,
    VeilGrid,
};

fn to_world(map: &MirrorMap, poly: &[Pt]) -> Vec<[f64; 3]> {
    poly.iter()
        .map(|p| {
            let w = map.emitter_point(*p);
            [w.x, w.y, w.z]
        })
        .collect()
}

/// Light around the target that the criterion does not model itself (module docs): an
/// enclosure's walls. World points and directions.
pub trait Surround {
    /// The irradiance it puts on a surface element at `p` of unit `normal`, W/m².
    fn irradiance(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> f64;
    /// The radiance arriving at `p` from the direction `dir` points to (unit): what is seen from
    /// `p` looking along `dir`, W/(m²·sr).
    fn radiance(&self, p: &Point3<f64>, dir: &Vector3<f64>) -> f64;
}

/// The glare criterion of `view` on `pattern`'s `print` under `emitter` (module docs).
#[must_use]
pub fn evaluate_glare(
    view: &RayView<'_>,
    pattern: &Pattern,
    print: &Print,
    emitter: &Emitter,
    options: &GlareOptions,
) -> Glare {
    evaluate_glare_in(view, pattern, print, emitter, options, None)
}

/// [`evaluate_glare`] with the light of the surroundings `surround` in tier 3 (module docs).
#[must_use]
pub fn evaluate_glare_in(
    view: &RayView<'_>,
    pattern: &Pattern,
    print: &Print,
    emitter: &Emitter,
    options: &GlareOptions,
    surround: Option<&dyn Surround>,
) -> Glare {
    let (index, lift) = match print.interface {
        Interface::None => (1.0, 0.0),
        Interface::Cover {
            index, thickness_m, ..
        } => (index, thickness_m),
        Interface::Front { index } => (index, 0.0),
    };
    let transfer = match print.interface {
        Interface::None => PrintTransfer::bare(),
        Interface::Cover { index, .. } => PrintTransfer::covered(index),
        Interface::Front { index } => PrintTransfer::front(index),
    };
    // The transfer's dependence on the view cancels in the ratio.
    let contrast_unveiled = print.white * transfer.factor(print.white, 1.0)
        / (print.black * transfer.factor(print.black, 1.0));
    let criteria = &options.criteria;
    let plane = Plane::of_frame(&pattern.world_se3_target, lift);
    let pupil = Point3::from(view.world_se3_camera.translation.vector);
    let map = MirrorMap::new(&pupil, plane, &emitter.world_se3_light)
        .filter(|_| !matches!(print.interface, Interface::None));
    let field = field_on_plane(
        view.pixel_ray,
        view.resolution,
        &view.world_se3_camera,
        &plane,
        options.border_samples,
    );
    let [x0, y0, x1, y1] = pattern.rect_m;
    let rect = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let visible = if plane.height(&pupil) > 0.0 {
        clip_convex(&field, &rect)
    } else {
        Vec::new()
    };
    let visible_area = polygon_area(&visible).abs();
    let ambient = if matches!(print.interface, Interface::None) {
        0.0
    } else {
        options.ambient_radiance.max(0.0)
    };
    // A bare print mirrors nothing, and its contrast is its reflectances' ratio whatever lights it.
    let surround = surround.filter(|_| !matches!(print.interface, Interface::None));
    let Some(map) = map.filter(|_| visible_area > 0.0) else {
        let mut none = Glare::none(contrast_unveiled, criteria);
        none.visible_area_m2 = visible_area;
        if visible_area > 0.0 {
            none.contrast_min = Some(contrast_unveiled);
            none.contrast_median = Some(contrast_unveiled);
            if ambient > 0.0 || surround.is_some() {
                // The emitter is not mirrored, but the ambient light and the surroundings are,
                // wherever the pattern is seen.
                let sampled = sample::sample(&sample::Setup {
                    view,
                    pattern,
                    map: None,
                    plane: &plane,
                    ambient,
                    surround,
                    emitter,
                    index,
                    print,
                    transfer: &transfer,
                    options,
                });
                none.contrast_min = sampled.contrast_min.or(none.contrast_min);
                none.contrast_median = sampled.contrast_median.or(none.contrast_median);
                none.tiers.contrast =
                    none.contrast_min.unwrap_or(contrast_unveiled) >= criteria.min_contrast;
            }
        }
        return none;
    };
    // The visible patch whose mirrored rays reach the emitter's plane, and its image there.
    let [front, descend] = map.reach();
    let reaching = clip_half_plane(&clip_half_plane(&visible, front), descend);
    let footprint: Vec<Pt> = reaching.iter().filter_map(|p| map.map(*p)).collect();
    let footprint_area = polygon_area(&footprint).abs();
    let overlap_area = if footprint.len() >= 3 {
        emitter.shape.overlap_area(&footprint)
    } else {
        0.0
    };
    let pieces = if overlap_area > 0.0 {
        emitter.shape.overlap_pieces(&footprint)
    } else {
        Vec::new()
    };
    let radius_range_m = match emitter.shape {
        EmitterShape::Annulus { .. } => polygon_radius_range(&footprint),
        EmitterShape::Rectangle { .. } => None,
    };
    let hard_edge = overlap_area > 0.0
        && emitter.shape.hard_edge_inside(
            radius_range_m.unwrap_or([0.0, f64::INFINITY]),
            overlap_area,
            footprint_area,
        );
    let sampled = sample::sample(&sample::Setup {
        view,
        pattern,
        map: Some(&map),
        plane: &plane,
        ambient,
        surround,
        emitter,
        index,
        print,
        transfer: &transfer,
        options,
    });
    let dark_field = overlap_area <= 0.0;
    let overlap_fraction = if footprint_area > 0.0 {
        (overlap_area / footprint_area).min(1.0)
    } else {
        0.0
    };
    let edge_free = dark_field || (!hard_edge && sampled.max_gradient <= criteria.max_gradient);
    let contrast_min = sampled.contrast_min.unwrap_or(contrast_unveiled);
    Glare {
        reflects: true,
        visible_area_m2: visible_area,
        footprint_area_m2: footprint_area,
        overlap_fraction,
        veiled_fraction: sampled.veiled_fraction,
        radius_range_m,
        azimuth_deg: emitter::azimuth_arc(&pieces),
        hard_edge,
        max_gradient: sampled.max_gradient,
        contrast_min: sampled.contrast_min,
        contrast_median: sampled.contrast_median,
        contrast_unveiled,
        tiers: GlareTiers {
            dark_field,
            edge_free,
            contrast: contrast_min >= criteria.min_contrast,
        },
        footprint: to_world(&map, &footprint),
        overlap: pieces.iter().map(|p| to_world(&map, p)).collect(),
        grid: sampled.grid,
    }
}
