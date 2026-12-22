//! A better light for a cell. Only the lights change: the enclosure, its paint and what stands in
//! it stay, because the predictor was not checked for other finishes.
//!
//! What is minimised is what the predictor was checked on: the markers expected to be lost (100
//! for all of them) and the noise of a ring centre (1 for a thousandth of a pixel), with heavy
//! penalties for a mirrored light that puts an edge across a marker, for saturation, and for a
//! light in the cameras', the robot's or another light's way; and mild ones for a high veil and for power over
//! the cap. The search runs on a coarse solve of a part of the markers; the best distinct few are
//! scored in full and moved a little, to show whether they need to be placed exactly.

mod keep_out;
mod minimise;
mod space;

use std::sync::atomic::{AtomicUsize, Ordering};

use etendue_scene::{LightShape, LightSpec};
use nalgebra::Vector3;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::cover::covered;
use crate::error::{Error, Result};
use crate::score::{Score, Sights, aggregate_in, light_up, sights};
use crate::solve::{COARSE, FINE};
use crate::station::Station;
use crate::view::Options;
use keep_out::KeepOut;
use minimise::{Effort, minimise};
use space::Space;

/// The mean share of saturated markers allowed.
const SATURATION_MAX: f64 = 0.01;
/// A marker counts as saturated this factor below full scale, so that a lamp a little stronger
/// than planned does not clip.
const HEADROOM: f64 = 1.1;
/// Mirrored lights are looked for this far beyond the pattern, metres.
const GLARE_MARGIN_M: f64 = 0.010;
/// The veil above which a mild penalty starts, DN.
const VEIL_MAX_DN: f64 = 25.0;
/// Markers judged per view in the search, about.
const MARKERS_PER_VIEW: usize = 40;
/// Mirrored light points checked per view in the search.
const MIRROR_POINTS: usize = 24;
/// A light goes when the set-up costs less than this more without it.
const IDLE_LOSS: f64 = 0.5;
/// Two set-ups whose lights stand within this of each other are one, metres.
const APART_M: f64 = 0.10;
/// The loss a set-up that breaks a rule starts at: above every other's.
const NOT_ALLOWED: f64 = 1e4;
/// The least gain in the share found worth changing the light for: the prediction differed from
/// what a detector found in renders by up to this (`docs/measurements/etendue_light.md`).
const BETTER_SHARE: f64 = 0.03;
/// Small changes tried on each suggestion, and their size.
const NUDGES: usize = 8;
const NUDGE_M: f64 = 0.010;
const NUDGE_POWER: f64 = 0.10;

/// What the search may do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    /// The most lights, 1 to 6.
    pub max_lights: usize,
    /// The lights' radiant power together, W; none: the present lights', or 21 W if that is more.
    pub max_power_w: Option<f64>,
    /// No light comes closer to the rig's axis, metres.
    pub clear_radius_m: f64,
    /// Suggestions returned, at most.
    pub suggestions: usize,
    /// Points sampled over the whole space, before the best are refined.
    pub samples: usize,
    /// Set-ups tried from each of the best samples, to refine it.
    pub refine: usize,
    /// The seed: the same one gives the same suggestions.
    pub seed: u64,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            max_lights: 4,
            max_power_w: None,
            clear_radius_m: 0.15,
            suggestions: 3,
            samples: 512,
            refine: 300,
            seed: 29,
        }
    }
}

/// A light set-up suggested.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestion {
    /// Its lights, in the world: they replace the scene's.
    pub lights: Vec<LightSpec>,
    /// Its score.
    pub score: Score,
    /// The least and the greatest share found when its lights are 1 cm off and 10 % brighter or
    /// darker than planned.
    pub share_range: [f64; 2],
    /// Whether it is worth changing to: three points more markers found (the
    /// prediction is no finer), or a tenth less noise with no fewer.
    pub better: bool,
}

/// What a search found.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestions {
    /// The present light's score.
    pub present: Score,
    /// Best first; empty when nothing allowed was found.
    pub suggestions: Vec<Suggestion>,
    /// Light set-ups tried.
    pub tried: usize,
}

/// How far a search is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Light set-ups tried.
    pub tried: usize,
    /// Of about this many.
    pub planned: usize,
}

fn near_hard(share: f64) -> f64 {
    if share > 0.0 {
        50.0 + 1000.0 * share
    } else {
        0.0
    }
}

/// What a set-up costs, beside the `present` one's share found.
fn loss(s: &Score, present: f64, max_power_w: f64) -> f64 {
    let steps = s.veil_step_views as f64 / s.views.max(1) as f64;
    // A pattern too dark to measure has no noise to count, so darkness has its own cost.
    let dark = (1.0 - s.share / (0.5 * present).max(0.01)).max(0.0);
    100.0 * (1.0 - s.share)
        + 1000.0 * s.noise_px
        + 400.0 * dark
        + near_hard(steps)
        + near_hard((s.saturated - SATURATION_MAX).max(0.0))
        + 20.0 * (s.veil_dn / VEIL_MAX_DN - 1.0).max(0.0)
        + 200.0 * (s.radiant_power_w / max_power_w - 1.0).max(0.0)
}

fn score_in(
    station: &Station,
    cells: &[Cell],
    sights: &Sights,
    divisions: usize,
    options: &Options,
) -> Result<Score> {
    let views = light_up(station, cells, sights, divisions, options)?;
    Ok(aggregate_in(station, &cells[0], &views))
}

/// `lights` moved by up to 1 cm along each axis and up to 10 % brighter or darker.
fn nudged(lights: &[LightSpec], rng: &mut ChaCha8Rng) -> Vec<LightSpec> {
    let mut either = |x: f64| x * (2.0 * rng.random::<f64>() - 1.0);
    lights
        .iter()
        .map(|l| {
            let mut l = l.clone();
            l.parent_se3_self.translation.vector +=
                Vector3::new(either(NUDGE_M), either(NUDGE_M), either(NUDGE_M));
            l.power_w *= 1.0 + either(NUDGE_POWER);
            l
        })
        .collect()
}

/// `lights`, which cost `loss`, without those that do nothing.
fn needed(
    mut lights: Vec<LightSpec>,
    loss: f64,
    judge: &dyn Fn(&[LightSpec]) -> f64,
) -> Vec<LightSpec> {
    // The weakest first.
    lights.sort_by(|a, b| b.power_w.total_cmp(&a.power_w));
    for k in (0..lights.len()).rev() {
        let mut fewer = lights.clone();
        fewer.remove(k);
        if !fewer.is_empty() && judge(&fewer) < loss + IDLE_LOSS {
            lights = fewer;
        }
    }
    for (k, l) in lights.iter_mut().enumerate() {
        l.id = format!("light_{}", k + 1);
    }
    lights
}

/// Whether two set-ups are one, but for sizes and powers: as many lights, each of one's beside
/// one of the other's of its kind that faces the same way.
fn alike(a: &[LightSpec], b: &[LightSpec]) -> bool {
    let mate = |x: &LightSpec, y: &LightSpec| {
        let (p, q) = (&x.parent_se3_self, &y.parent_se3_self);
        let facing = (p.rotation * Vector3::z()).dot(&(q.rotation * Vector3::z()));
        let same_shape = match (&x.shape, &y.shape) {
            (
                LightShape::Annulus {
                    inner_radius_m: a, ..
                },
                LightShape::Annulus {
                    inner_radius_m: b, ..
                },
            ) => (a - b).abs() < 0.5 * APART_M,
            (LightShape::Area { .. }, LightShape::Area { .. }) => true,
            _ => false,
        };
        same_shape
            && facing > 0.87
            && (p.translation.vector - q.translation.vector).norm() < APART_M
    };
    a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| mate(x, y)))
}

fn is_better(present: &Score, s: &Score) -> bool {
    s.share >= present.share + BETTER_SHARE
        || (s.share >= present.share && s.noise_px <= 0.9 * present.noise_px)
}

/// Search lights for `station`. `progress` hears of every few dozen set-ups tried; `stop` ends
/// the search with what it has.
///
/// # Errors
///
/// [`Error::Unsupported`] for cameras that move or look sideways, a tilted enclosure or a request
/// out of range; [`Error::Light`] when the present light does not solve.
pub fn suggest(
    station: &Station,
    request: &Request,
    progress: &(dyn Fn(Progress) + Sync),
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<Suggestions> {
    if !(1..=6).contains(&request.max_lights) {
        return Err(Error::Unsupported("1 to 6 lights can be suggested".into()));
    }
    let all: Vec<usize> = (0..station.captures.len()).collect();
    let every = sights(station, &all, 1);
    let present = score_in(station, &station.cells, &every, FINE, &Options::default())?;
    let keep = KeepOut::new(station, request.clear_radius_m)?;
    let space = Space {
        max_lights: request.max_lights,
        keep: &keep,
        walls: station.cell().enclosure.is_some(),
        color: station
            .lights
            .iter()
            .find(|l| l.power_w > 0.0)
            .map_or([1.0; 3], |l| l.color),
    };
    let max_power_w = request
        .max_power_w
        .unwrap_or_else(|| present.radiant_power_w.max(21.0));
    let stride = (present.whole / present.views.max(1) / MARKERS_PER_VIEW).max(1);
    let some = sights(station, &all, stride);
    let judged = Options {
        headroom: HEADROOM,
        margin_m: GLARE_MARGIN_M,
        mirror_points: MIRROR_POINTS,
        ..Options::default()
    };
    let effort = Effort {
        samples: request.samples,
        polishes: 6,
        polish_evals: request.refine,
        seed: request.seed,
    };
    let planned = effort.samples + effort.polishes * effort.polish_evals;
    let tried = AtomicUsize::new(0);
    let targets = station.target_points();
    // A light may not stand in another one's way, a nudge off its place either.
    let in_the_way = |lights: &[LightSpec]| -> f64 {
        let cells = station.cells_lit_by(lights);
        covered(&cells[0].lights, &targets, NUDGE_M)
            .iter()
            .map(|(_, _, share)| share)
            .sum()
    };
    let judge = |lights: &[LightSpec]| {
        let cells = station.cells_lit_by(lights);
        score_in(station, &cells, &some, COARSE, &judged)
            .map_or(f64::INFINITY, |s| loss(&s, present.share, max_power_w))
    };
    let f = |u: &[f64]| {
        let d = space.decode(u);
        // What is not allowed is not worth solving: the way back is all that counts.
        let broken = if d.violation > 0.0 {
            1.0 + d.violation
        } else {
            in_the_way(&d.lights)
        };
        if broken > 0.0 {
            return NOT_ALLOWED + near_hard(broken);
        }
        let n = tried.fetch_add(1, Ordering::Relaxed) + 1;
        if n.is_multiple_of(32) {
            progress(Progress { tried: n, planned });
        }
        judge(&d.lights)
    };
    let starts: Vec<Vec<f64>> = space.encode(&station.lights).into_iter().collect();
    let allowed = |u: &[f64]| {
        let d = space.decode(u);
        d.violation == 0.0 && in_the_way(&d.lights) == 0.0
    };
    let evaluated = minimise(&f, &allowed, space.dim(), &effort, &starts, stop);
    let mut picked: Vec<Vec<LightSpec>> = Vec::new();
    // Distinct set-ups near the best, not the search's leftovers.
    let reach = evaluated.first().map_or(0.0, |b| 2.0 * b.loss + 10.0);
    for e in &evaluated {
        if picked.len() >= request.suggestions || e.loss > reach.min(NOT_ALLOWED) {
            break;
        }
        let lights = needed(space.decode(&e.u).lights, e.loss, &judge);
        if !picked.iter().any(|p| alike(p, &lights)) {
            picked.push(lights);
        }
    }
    let mut suggestions = picked
        .into_iter()
        .map(|lights| {
            let full = |lights: &[LightSpec]| {
                let cells = station.cells_lit_by(lights);
                score_in(station, &cells, &every, FINE, &Options::default())
            };
            let score = full(&lights)?;
            let mut rng = ChaCha8Rng::seed_from_u64(request.seed ^ 0x5eed);
            let nudges: Vec<Vec<LightSpec>> =
                (0..NUDGES).map(|_| nudged(&lights, &mut rng)).collect();
            let shares = nudges
                .par_iter()
                .map(|l| full(l).map(|s| s.share))
                .collect::<Result<Vec<f64>>>()?;
            let share_range = shares
                .iter()
                .fold([score.share; 2], |[a, b], &s| [a.min(s), b.max(s)]);
            Ok(Suggestion {
                better: is_better(&present, &score),
                lights,
                score,
                share_range,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    suggestions.sort_by(|a, b| {
        loss(&a.score, present.share, max_power_w).total_cmp(&loss(
            &b.score,
            present.share,
            max_power_w,
        ))
    });
    Ok(Suggestions {
        present,
        suggestions,
        tried: tried.load(Ordering::Relaxed),
    })
}

#[cfg(test)]
mod tests {
    use etendue_scene::FrameRef;
    use nalgebra::Isometry3;

    use super::*;

    fn panel(x: f64) -> LightSpec {
        LightSpec {
            film: None,
            id: "light_1".into(),
            parent: FrameRef::world(),
            parent_se3_self: Isometry3::translation(x, 0.0, 0.0),
            power_w: 5.0,
            color: [1.0; 3],
            shape: LightShape::Area { size_m: [0.1, 0.1] },
        }
    }

    #[test]
    fn darkness_costs_more_than_a_poor_light() {
        let dark = Score::default();
        let poor = Score {
            share: 0.3,
            noise_px: 0.03,
            veil_step_views: 1,
            views: 10,
            ..Score::default()
        };
        assert!(loss(&dark, 0.6, 20.0) > loss(&poor, 0.6, 20.0));
    }

    #[test]
    fn set_ups_are_told_apart_by_where_their_lights_stand() {
        assert!(alike(&[panel(0.0)], &[panel(0.05)]));
        assert!(!alike(&[panel(0.0)], &[panel(0.3)]));
        assert!(!alike(&[panel(0.0)], &[panel(0.0), panel(0.3)]));
    }

    #[test]
    fn an_idle_light_goes() {
        let lit = |lights: &[LightSpec]| {
            let power: f64 = lights.iter().map(|l| l.power_w).sum();
            100.0 - 10.0 * power.min(5.0)
        };
        let mut idle = panel(1.0);
        idle.power_w = 0.2;
        let left = needed(vec![idle, panel(0.0)], 50.0, &lit);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].power_w, 5.0);
        assert_eq!(left[0].id, "light_1");
    }

    #[test]
    fn better_is_more_than_the_prediction_is_good_for() {
        let present = Score {
            share: 0.95,
            noise_px: 0.01,
            ..Score::default()
        };
        let with = |share, noise_px| Score {
            share,
            noise_px,
            ..Score::default()
        };
        assert!(!is_better(&present, &with(0.97, 0.01)));
        assert!(is_better(&present, &with(0.985, 0.012)));
        assert!(is_better(&present, &with(0.95, 0.008)));
        assert!(!is_better(&present, &with(0.94, 0.008)));
    }

    #[test]
    fn nudges_are_small() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        for l in (0..8).flat_map(|_| nudged(&[panel(0.0)], &mut rng)) {
            assert!(l.parent_se3_self.translation.vector.amax() <= NUDGE_M + 1e-12);
            assert!((l.power_w - 5.0).abs() <= 0.5 + 1e-12);
        }
    }
}
