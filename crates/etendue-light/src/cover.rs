//! Lights in each other's way. A light is an opaque plate, but the predictor lets the others'
//! light through it: a set-up in which one stands before another is predicted far too bright.

use etendue_core::radiometry::mirror::{Emitter, EmitterShape};
use nalgebra::{Point3, Vector3};

use crate::cell::Light;

/// Points per ring of an annulus, and per side of a rectangle.
const AROUND: usize = 12;
const ACROSS: usize = 5;

/// Points over the emitting face of `e`, in the world.
fn face(e: &Emitter) -> Vec<Point3<f64>> {
    let local: Vec<Point3<f64>> = match e.shape {
        EmitterShape::Annulus {
            inner_m, outer_m, ..
        } => (0..AROUND)
            .flat_map(|i| {
                let (sin, cos) =
                    libm::sincos(2.0 * std::f64::consts::PI * i as f64 / AROUND as f64);
                [0.02, 0.5, 0.98].map(|t| {
                    let r = inner_m + t * (outer_m - inner_m);
                    Point3::new(r * cos, r * sin, 0.0)
                })
            })
            .collect(),
        EmitterShape::Rectangle { size_m: [w, h] } => (0..ACROSS * ACROSS)
            .map(|i| {
                let f = |k: usize| 0.98 * (k as f64 / (ACROSS - 1) as f64 - 0.5);
                Point3::new(f(i % ACROSS) * w, f(i / ACROSS) * h, 0.0)
            })
            .collect(),
        // `station` makes no other.
        _ => Vec::new(),
    };
    local.iter().map(|p| e.world_se3_light * p).collect()
}

/// Whether the way from `p` along `d` (`t` in `[0, 1]`) meets the plate of `e`, widened by
/// `margin_m`.
fn meets(e: &Emitter, p: &Point3<f64>, d: &Vector3<f64>, margin_m: f64) -> bool {
    let o = e.world_se3_light.inverse_transform_point(p);
    let d = e.world_se3_light.inverse_transform_vector(d);
    if d.z.abs() < 1e-12 {
        return false;
    }
    let t = -o.z / d.z;
    // From a hair behind the face: two lights in one plane are in each other's way too.
    if !(-1e-6..=1.0).contains(&t) {
        return false;
    }
    let (x, y) = (o.x + t * d.x, o.y + t * d.y);
    match e.shape {
        EmitterShape::Annulus {
            inner_m, outer_m, ..
        } => (inner_m - margin_m..=outer_m + margin_m).contains(&libm::hypot(x, y)),
        EmitterShape::Rectangle { size_m: [w, h] } => {
            x.abs() <= 0.5 * w + margin_m && y.abs() <= 0.5 * h + margin_m
        }
        _ => false,
    }
}

/// How far in front of a light nothing may stand, metres.
const CLEAR_M: f64 = 0.1;

/// The share of the ways out of `light` that `other` blocks: straight ahead, and to every one of
/// the `targets` in front of it.
pub(crate) fn blocked(light: &Light, other: &Light, targets: &[Point3<f64>], margin_m: f64) -> f64 {
    let normal = light.emitter.world_se3_light.rotation * Vector3::z();
    let (mut met, mut ways) = (0_usize, 0_usize);
    for p in face(&light.emitter) {
        let ahead = std::iter::once(normal * CLEAR_M);
        let to_targets = targets
            .iter()
            .map(|q| q - p)
            .filter(|d| d.dot(&normal) > 0.0);
        for d in ahead.chain(to_targets) {
            ways += 1;
            met += usize::from(meets(&other.emitter, &p, &d, margin_m));
        }
    }
    met as f64 / ways.max(1) as f64
}

/// The lights that emit of `lights`, two by two: which stands in which one's way, and the share
/// of its ways out that it blocks.
pub(crate) fn covered<'a>(
    lights: &'a [Light],
    targets: &[Point3<f64>],
    margin_m: f64,
) -> Vec<(&'a Light, &'a Light, f64)> {
    let mut out = Vec::new();
    for (i, light) in lights.iter().enumerate().filter(|(_, l)| l.power_w > 0.0) {
        for (_, other) in lights.iter().enumerate().filter(|(j, _)| *j != i) {
            let share = blocked(light, other, targets, margin_m);
            if share > 0.0 {
                out.push((other, light, share));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use nalgebra::Isometry3;

    use super::*;

    fn ring(id: &str, z: f64, inner: f64, outer: f64) -> Light {
        Light {
            id: id.into(),
            power_w: 1.0,
            emitter: Emitter::new(
                Isometry3::translation(0.0, 0.0, z),
                1.0,
                EmitterShape::annulus(inner, outer, [0.0; 2]),
            ),
        }
    }

    #[test]
    fn a_ring_above_another_covers_it_and_not_the_other_way_round() {
        // As a search once suggested: the render was black.
        let low = ring("low", 0.0095, 0.197, 0.263);
        let high = ring("high", 0.027, 0.169, 0.349);
        let targets = [Point3::new(0.0, 0.0, 0.12), Point3::new(0.1, 0.05, 0.12)];
        assert!(blocked(&low, &high, &targets, 0.0) > 0.3);
        assert_eq!(blocked(&high, &low, &targets, 0.0), 0.0);
        let lights = [low, high];
        let found = covered(&lights, &targets, 0.0);
        assert_eq!(found.len(), 1);
        assert_eq!((&*found[0].0.id, &*found[0].1.id), ("high", "low"));
    }

    #[test]
    fn rings_in_one_plane_must_not_overlap() {
        let a = ring("a", 0.0, 0.15, 0.20);
        assert!(blocked(&a, &ring("b", 0.0, 0.18, 0.30), &[], 0.0) > 0.0);
        assert_eq!(blocked(&a, &ring("b", 0.0, 0.22, 0.30), &[], 0.0), 0.0);
        assert!(blocked(&a, &ring("b", 0.0, 0.205, 0.30), &[], 0.01) > 0.0);
    }

    #[test]
    fn a_light_low_beside_the_way_to_the_target_blocks_it() {
        let wide = ring("wide", 0.0, 0.30, 0.35);
        let near = ring("near", 0.05, 0.15, 0.25);
        let target = [Point3::new(0.0, 0.0, 0.1)];
        assert!(blocked(&wide, &near, &target, 0.0) > 0.0);
        assert_eq!(blocked(&wide, &near, &[], 0.0), 0.0);
    }
}
