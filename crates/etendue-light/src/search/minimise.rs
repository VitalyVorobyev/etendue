//! A deterministic minimiser on the unit cube: a Latin hypercube, evaluated in parallel, then a
//! bounded Nelder–Mead simplex from each of its best points that lie apart.

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

/// A point and its loss.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Evaluated {
    pub(super) u: Vec<f64>,
    pub(super) loss: f64,
}

/// How much the minimiser does.
#[derive(Debug, Clone, Copy)]
pub(super) struct Effort {
    pub(super) samples: usize,
    /// Simplexes, each from one of the best samples that lie apart.
    pub(super) polishes: usize,
    /// Evaluations of each simplex.
    pub(super) polish_evals: usize,
    pub(super) seed: u64,
}

/// The least distance between two simplexes' starts.
const START_SPACING: f64 = 0.3;

/// A simplex's first step.
const STEP: f64 = 0.12;

fn latin_hypercube(rng: &mut ChaCha8Rng, n: usize, dim: usize) -> Vec<Vec<f64>> {
    let mut out = vec![vec![0.0; dim]; n];
    for d in 0..dim {
        let mut bins: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            bins.swap(i, rng.random_range(0..=i));
        }
        for (point, bin) in out.iter_mut().zip(bins) {
            point[d] = (bin as f64 + rng.random::<f64>()) / n as f64;
        }
    }
    out
}

/// The distance between two points of the cube.
fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt()
}

/// Bounded Nelder–Mead from `start`; every point evaluated.
fn polish(
    f: &(dyn Fn(&[f64]) -> f64 + Sync),
    start: &Evaluated,
    budget: usize,
    stop: &(dyn Fn() -> bool + Sync),
) -> Vec<Evaluated> {
    let dim = start.u.len();
    let mut seen: Vec<Evaluated> = Vec::new();
    let mut eval = |u: Vec<f64>| {
        let e = Evaluated { loss: f(&u), u };
        seen.push(e.clone());
        e
    };
    let mut simplex = vec![start.clone()];
    for d in 0..dim {
        let mut u = start.u.clone();
        u[d] += if u[d] + STEP <= 1.0 { STEP } else { -STEP };
        simplex.push(eval(u));
    }
    let mut spent = dim;
    while spent < budget && !stop() {
        simplex.sort_by(|a, b| a.loss.total_cmp(&b.loss));
        let (best, second, worst) = (simplex[0].loss, simplex[dim - 1].loss, simplex[dim].loss);
        let centroid: Vec<f64> = (0..dim)
            .map(|j| simplex[..dim].iter().map(|p| p.u[j]).sum::<f64>() / dim as f64)
            .collect();
        let along = |t: f64, from: &[f64]| -> Vec<f64> {
            centroid
                .iter()
                .zip(from)
                .map(|(c, x)| (c + t * (x - c)).clamp(0.0, 1.0))
                .collect()
        };
        let reflected = eval(along(-1.0, &simplex[dim].u));
        spent += 1;
        if reflected.loss < best {
            let expanded = eval(along(2.0, &reflected.u));
            spent += 1;
            simplex[dim] = if expanded.loss < reflected.loss {
                expanded
            } else {
                reflected
            };
        } else if reflected.loss < second {
            simplex[dim] = reflected;
        } else {
            let contracted = eval(along(0.5, &simplex[dim].u));
            spent += 1;
            if contracted.loss < worst {
                simplex[dim] = contracted;
            } else {
                let anchor = simplex[0].u.clone();
                for p in simplex.iter_mut().skip(1) {
                    let u = anchor.iter().zip(&p.u).map(|(a, x)| a + 0.5 * (x - a));
                    *p = eval(u.collect());
                }
                spent += dim;
            }
        }
    }
    seen
}

/// Points drawn for each one sampled, so that most samples are allowed ones.
const DRAWS: usize = 32;

/// Minimise `f` on `[0, 1]^dim`, sampled where `allowed`, `starts` evaluated with the samples and always polished: every
/// point evaluated, best first. The same whatever the number of threads, unless `stop` ends it.
pub(super) fn minimise(
    f: &(dyn Fn(&[f64]) -> f64 + Sync),
    allowed: &(dyn Fn(&[f64]) -> bool + Sync),
    dim: usize,
    effort: &Effort,
    starts: &[Vec<f64>],
    stop: &(dyn Fn() -> bool + Sync),
) -> Vec<Evaluated> {
    let mut rng = ChaCha8Rng::seed_from_u64(effort.seed);
    let evaluate = |points: Vec<Vec<f64>>| -> Vec<Evaluated> {
        points
            .into_par_iter()
            .map(|u| Evaluated {
                loss: if stop() { f64::INFINITY } else { f(&u) },
                u,
            })
            .collect()
    };
    let given = evaluate(starts.to_vec());
    let samples = effort.samples.max(1);
    let mut points = latin_hypercube(&mut rng, DRAWS * samples, dim);
    // In the order drawn, which is random: the first allowed ones are spread as all of them are.
    points.retain(|u| allowed(u));
    points.truncate(samples);
    let mut all = evaluate(points);
    all.sort_by(|a, b| a.loss.total_cmp(&b.loss));
    let mut from: Vec<&Evaluated> = given.iter().filter(|e| e.loss.is_finite()).collect();
    for e in &all {
        if from.len() >= effort.polishes || !e.loss.is_finite() {
            break;
        }
        if from.iter().all(|s| distance(&s.u, &e.u) > START_SPACING) {
            from.push(e);
        }
    }
    let polished: Vec<Vec<Evaluated>> = from
        .par_iter()
        .map(|s| polish(f, s, effort.polish_evals, stop))
        .collect();
    all.extend(polished.into_iter().flatten());
    all.extend(given);
    all.sort_by(|a, b| a.loss.total_cmp(&b.loss));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_bottom_of_a_bowl_and_repeats_itself() {
        let f = |u: &[f64]| {
            u.iter()
                .enumerate()
                .map(|(i, v)| (v - 0.1 * (i + 1) as f64).powi(2))
                .sum::<f64>()
        };
        let effort = Effort {
            samples: 64,
            polishes: 2,
            polish_evals: 400,
            seed: 7,
        };
        let a = minimise(&f, &|_| true, 4, &effort, &[], &|| false);
        assert!(a[0].loss < 1e-6, "{}", a[0].loss);
        assert_eq!(a[0], minimise(&f, &|_| true, 4, &effort, &[], &|| false)[0]);
    }
}
