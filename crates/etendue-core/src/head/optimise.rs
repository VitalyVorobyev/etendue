//! The head optimiser: the camera setting with the smallest worst blur over a window.

use serde::Serialize;

use super::{Head, Setting, Window};
use crate::Result;
use crate::solver::nelder_mead::{self, Options};

/// What [`Head::optimise`] found.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Optimum {
    /// The setting it started from (the Scheimpflug condition at the given f-number).
    pub start: Setting,
    pub start_worst_blur_px: f64,
    /// The best setting found.
    pub best: Setting,
    pub worst_blur_px: f64,
    pub iterations: u32,
    pub converged: bool,
}

/// How [`Head::optimise`] searches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    /// Samples across and along the window.
    pub grid: [usize; 2],
    /// The f-numbers it may use; `None` keeps the head's.
    pub f_number_range: Option<[f64; 2]>,
    /// Whether the sensor may tilt; without, it stays square to the axis and only focus (and the
    /// f-number) move.
    pub tilt_free: bool,
}

impl Head {
    /// The worst total blur over `window` sampled on `grid`, and how many samples the camera
    /// does not see.
    fn worst_blur(&self, window: &Window, grid: [usize; 2]) -> (f64, usize) {
        let samples = self.map(window, grid);
        let hidden = samples.iter().filter(|s| !s.visible).count();
        let worst = samples
            .iter()
            .filter(|s| s.visible)
            .map(|s| s.blur_px)
            .fold(0.0, f64::max);
        (worst, hidden)
    }

    /// The camera setting (tilt when free, focus, and f-number when free) that minimises the worst
    /// total blur over `window` while the camera sees all of it. It starts from the Scheimpflug
    /// condition (with the sensor square to the axis when it may not tilt) and never ends worse
    /// than that start.
    ///
    /// Behind a lens whose pupil magnification is not 1, the sensor tilts only about the axes the
    /// Scheimpflug tilt uses: a tilt about both axes has no skew-free pinhole there
    /// ([`PhysicalCamera::new`](crate::optics::camera::PhysicalCamera::new)).
    ///
    /// # Errors
    ///
    /// As [`Head::scheimpflug`], and the camera model's error when the Scheimpflug tilt itself
    /// cannot be modelled.
    pub fn optimise(&self, window: &Window, search: &Search) -> Result<Optimum> {
        let mut hinge = self.scheimpflug()?;
        // A tilt component this small is rounding in the hinge's arc functions, not a tilt.
        for t in &mut hinge.tilt {
            if t.abs() < 1e-12 {
                *t = 0.0;
            }
        }
        let start = if search.tilt_free {
            hinge
        } else {
            Setting {
                tilt: [0.0, 0.0],
                ..hinge
            }
        };
        self.with_setting(&start)?;
        // The tilt components that may move: both, or behind a pupil off H only those the hinge
        // uses (a compound tilt has no skew-free pinhole there).
        let free: Vec<usize> = if !search.tilt_free {
            vec![]
        } else if self.camera.optics().pupil_magnification() == 1.0 {
            vec![0, 1]
        } else {
            (0..2).filter(|&k| start.tilt[k] != 0.0).collect()
        };
        // The variables: the free tilt components, the focus, the f-number (when free).
        let setting = |x: &[f64]| -> Setting {
            let mut tilt = start.tilt;
            for (k, &axis) in free.iter().enumerate() {
                tilt[axis] = x[k];
            }
            let rest = &x[free.len()..];
            Setting {
                tilt,
                focus_distance_m: rest[0],
                f_number: rest.get(1).copied().unwrap_or(start.f_number),
            }
        };
        let cost = |x: &[f64]| -> f64 {
            let setting = setting(x);
            if let Some([lo, hi]) = search.f_number_range
                && !(lo..=hi).contains(&setting.f_number)
            {
                return f64::INFINITY;
            }
            if setting.tilt[0].abs() >= 0.5 || setting.tilt[1].abs() >= 0.5 {
                return f64::INFINITY;
            }
            let Ok(head) = self.with_setting(&setting) else {
                return f64::INFINITY;
            };
            let (worst, hidden) = head.worst_blur(window, search.grid);
            // Anything out of view outweighs any blur.
            if hidden > 0 {
                1e6 + hidden as f64
            } else {
                worst
            }
        };
        let mut x = Vec::new();
        let mut steps = Vec::new();
        for &axis in &free {
            x.push(start.tilt[axis]);
            steps.push(0.01);
        }
        x.push(start.focus_distance_m);
        steps.push(0.02 * start.focus_distance_m);
        if search.f_number_range.is_some() {
            x.push(start.f_number);
            steps.push(0.2 * start.f_number);
        }
        let start_cost = cost(&x);
        let (mut best, mut best_cost) = (x.clone(), start_cost);
        let mut iterations = 0;
        let mut converged = false;
        for _ in 0..8 {
            let mut simplex = vec![best.clone()];
            for (k, step) in steps.iter().enumerate() {
                let mut v = best.clone();
                v[k] += step;
                simplex.push(v);
            }
            let found = nelder_mead::minimise(
                cost,
                simplex,
                Options {
                    cost_tolerance: 1e-9,
                    max_iterations: 400,
                },
            );
            iterations += found.iterations;
            converged = found.converged;
            let improved = found.cost < best_cost - 1e-9 * best_cost.max(1.0);
            if found.cost <= best_cost {
                best = found.point;
                best_cost = found.cost;
            }
            if !improved {
                break;
            }
        }
        Ok(Optimum {
            start,
            start_worst_blur_px: start_cost,
            best: setting(&best),
            worst_blur_px: best_cost,
            iterations,
            converged,
        })
    }
}
