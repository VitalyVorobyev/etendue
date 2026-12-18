//! An enclosure in a render job (P28): its matte walls, and the diffuse bounces a cell needs.
//!
//! In a closed cell of wall reflectance `ρ` the light that has been reflected `n` times carries
//! `ρⁿ` of the first bounce's power, so a path tracer that ends a path after `N` diffuse bounces
//! loses the share `ρ^(N+1)` of the walls' light: 63 % at `ρ = 0.95` with the 8 bounces of the
//! photometric settings (measured, gate G28.2). A job with an enclosure therefore asks for the
//! `N` that leaves [`BOUNCE_RESIDUAL`]; Cycles' own limit, [`MAX_DIFFUSE_BOUNCES`], is reached at
//! `ρ ≈ 0.991`, above which a render reads low.

use etendue_scene::SceneSpec;
use serde::{Deserialize, Serialize};

/// The share of the walls' light a render of a cell may lose to its bounce limit.
pub const BOUNCE_RESIDUAL: f64 = 1e-4;
/// The diffuse bounces of a photometric render without an enclosure, and the least of one with.
pub const MIN_DIFFUSE_BOUNCES: u32 = 8;
/// The most bounces Cycles follows.
pub const MAX_DIFFUSE_BOUNCES: u32 = 1024;

/// An enclosure's walls, in its frame (the origin at the centre of the floor, `z` up).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobEnclosure {
    /// Object name.
    pub id: String,
    /// Frame it moves with.
    pub frame: String,
    /// Interior extent `[x, y, z]`, metres.
    pub size_m: [f64; 3],
    /// The diffuse reflectance of each face, in the order `x_min`, `x_max`, `y_min`, `y_max`,
    /// `floor`, `ceiling` (`etendue_scene::ENCLOSURE_FACES`); `null` is an open face.
    pub reflectance: [Option<f64>; 6],
}

/// The diffuse bounces that leave [`BOUNCE_RESIDUAL`] of the light of walls of `reflectance`:
/// the least `N` with `ρ^(N+1) ≤ residual`, within [`MIN_DIFFUSE_BOUNCES`] and
/// [`MAX_DIFFUSE_BOUNCES`] (15 at 0.56, 87 at 0.9, 179 at 0.95).
#[must_use]
pub fn diffuse_bounces(reflectance: f64) -> u32 {
    if reflectance.is_nan() || reflectance <= 0.0 {
        return MIN_DIFFUSE_BOUNCES;
    }
    if reflectance >= 1.0 {
        return MAX_DIFFUSE_BOUNCES;
    }
    let n = (libm::log(BOUNCE_RESIDUAL) / libm::log(reflectance)).ceil() - 1.0;
    n.clamp(
        f64::from(MIN_DIFFUSE_BOUNCES),
        f64::from(MAX_DIFFUSE_BOUNCES),
    ) as u32
}

/// The share of the walls' light a render with `bounces` diffuse bounces loses in a closed cell
/// of `reflectance`: `ρ^(N+1)`.
#[must_use]
pub fn bounce_residual(reflectance: f64, bounces: u32) -> f64 {
    libm::pow(reflectance, f64::from(bounces) + 1.0)
}

/// The scene's enclosures as the job carries them.
#[must_use]
pub fn job_enclosures(scene: &SceneSpec) -> Vec<JobEnclosure> {
    scene
        .enclosures
        .iter()
        .map(|e| JobEnclosure {
            id: e.id.clone(),
            frame: e.id.clone(),
            size_m: e.size_m,
            reflectance: e.face_reflectances(),
        })
        .collect()
}

/// The diffuse bounces a render of `scene` needs: [`diffuse_bounces`] of its brightest wall, or
/// `None` without an enclosure (the script's own setting).
#[must_use]
pub fn scene_diffuse_bounces(scene: &SceneSpec) -> Option<u32> {
    scene
        .enclosures
        .iter()
        .map(|e| diffuse_bounces(e.max_reflectance()))
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bounces_leave_the_residual() {
        for (rho, n) in [(0.56, 15), (0.9, 87), (0.95, 179)] {
            assert_eq!(diffuse_bounces(rho), n, "{rho}");
            assert!(bounce_residual(rho, n) <= BOUNCE_RESIDUAL);
            assert!(bounce_residual(rho, n - 1) > BOUNCE_RESIDUAL);
        }
        // Dark walls keep the photometric settings' bounces; near 1 Cycles' limit is all there is.
        assert_eq!(diffuse_bounces(0.0), MIN_DIFFUSE_BOUNCES);
        assert_eq!(diffuse_bounces(0.2), MIN_DIFFUSE_BOUNCES);
        assert_eq!(diffuse_bounces(0.995), MAX_DIFFUSE_BOUNCES);
        assert!(bounce_residual(0.995, MAX_DIFFUSE_BOUNCES) > 5e-3);
        // What the 8 bounces of a render without an enclosure would lose at 0.95.
        assert!((bounce_residual(0.95, 8) - 0.630).abs() < 1e-3);
    }
}
