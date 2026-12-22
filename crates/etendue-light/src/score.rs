//! A cell's score: every camera at every capture, and their aggregate.
//!
//! - **Found**: the share of the markers wholly in view that are expected to be found.
//! - **Centre noise** (px, per axis): what the sensor's noise does to a ring centre, the RMS over
//!   the whole markers of the Cramér–Rao bound times the detector's measured efficiency against
//!   it, one number for every set-up.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::cover::covered;
use crate::error::Result;
use crate::light_map::{LightMap, light_maps};
use crate::solve::{FINE, SolvedCell};
use crate::station::Station;
use crate::validated::{STEP_SHARE, outside_validated};
use crate::view::{Options, Sight, VEIL_STEP_MAX_SHARE, View, ViewPrediction};

/// The detector's noise over the Cramér–Rao bound, measured on renders.
pub const DETECTOR_EFFICIENCY: f64 = 1.18;

/// A view counts as lost when fewer than this share of its whole markers are expected to be found.
const LOST_SHARE: f64 = 0.8;

/// The least whole markers a view needs to count as lost.
const LOST_MARKERS: usize = 20;

/// A light that blocks less than this share of another's ways out is not worth a word.
const COVERED_MIN: f64 = 0.02;

/// One view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredView {
    /// The capture's index.
    pub capture: usize,
    /// The camera's index.
    pub camera: usize,
    /// What is seen.
    #[serde(flatten)]
    pub view: ViewPrediction,
}

/// Markers wholly in view and expected to be found, of one capture or one camera.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Share {
    /// The capture's or the camera's id.
    pub id: String,
    /// Markers wholly in view.
    pub whole: usize,
    /// Of them, expected to be found.
    pub found: f64,
}

/// One view in short.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewShare {
    /// The capture's index.
    pub capture: usize,
    /// The camera's index.
    pub camera: usize,
    /// Markers wholly in view.
    pub whole: usize,
    /// Of them, expected to be found.
    pub found: f64,
    /// The paper's and the ink's level around a marker and the veil above black, medians, DN.
    pub white_dn: f64,
    /// See `white_dn`.
    pub black_dn: f64,
    /// See `white_dn`.
    pub veil_dn: f64,
    /// The median blur σ, px.
    pub blur_px: f64,
}

/// The aggregate over the views.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    /// Markers wholly in view, over every view.
    pub whole: usize,
    /// Of them, expected to be found.
    pub found: f64,
    /// `found / whole` (0 without a whole marker).
    pub share: f64,
    /// Views that see the target.
    pub views: usize,
    /// Views expected to lose more than a fifth of their markers.
    pub views_lost: usize,
    /// The sensor noise's effect on a ring centre, per axis, px.
    pub noise_px: f64,
    /// Medians over the views, DN: around a marker, and the veil above black.
    pub white_dn: f64,
    /// See `white_dn`.
    pub black_dn: f64,
    /// See `white_dn`.
    pub veil_dn: f64,
    /// The median contrast, `(white − black)/(white + black)`.
    pub contrast: f64,
    /// The median blur σ, px.
    pub blur_px: f64,
    /// The mean share of markers whose paper reaches full scale.
    pub saturated: f64,
    /// Views in which a light is mirrored over the pattern.
    pub mirrored_views: usize,
    /// Views in which a mirrored light puts a harmful edge across a marker.
    pub veil_step_views: usize,
    /// The largest such edge, as a share of a marker's white–black difference.
    pub veil_step_share: f64,
    /// The lights' radiant power, W.
    pub radiant_power_w: f64,
    /// By capture, in the scenario's order.
    pub captures: Vec<Share>,
    /// By camera, in the scene's order.
    pub cameras: Vec<Share>,
    /// Every view that sees the target.
    pub by_view: Vec<ViewShare>,
    /// Where the light falls on the target, capture by capture (only [`score`] fills it).
    #[serde(default)]
    pub light_maps: Vec<LightMap>,
    /// What of the cell the prediction was not checked for (none: within the range).
    pub outside_validated: Vec<String>,
    /// What it leaves out or approximates.
    pub notes: Vec<String>,
}

/// Every view of `station`, its light solved with `divisions` patches along an enclosure's
/// longest side ([`FINE`] for a score).
///
/// # Errors
///
/// [`crate::Error::Light`] when the light does not solve.
pub fn predict(station: &Station, divisions: usize, options: &Options) -> Result<Vec<ScoredView>> {
    let all: Vec<usize> = (0..station.captures.len()).collect();
    let sights = sights(station, &all, options.stride);
    light_up(station, &station.cells, &sights, divisions, options)
}

fn solve_all(cells: &[Cell], divisions: usize) -> Result<Vec<SolvedCell>> {
    cells
        .par_iter()
        .map(|c| SolvedCell::new(c, divisions))
        .collect()
}

/// Where every camera sees the markers at the captures `chosen`: `(capture, camera, sight)`.
pub(crate) type Sights = Vec<(usize, usize, Sight)>;

pub(crate) fn sights(station: &Station, chosen: &[usize], stride: usize) -> Sights {
    let jobs: Vec<(usize, usize)> = chosen
        .iter()
        .flat_map(|&k| (0..station.cameras.len()).map(move |c| (k, c)))
        .collect();
    jobs.par_iter()
        .filter_map(|&(k, c)| {
            let capture = &station.captures[k];
            let sight = Sight::new(
                &station.cameras[c],
                &station.target,
                &capture.world_se3_cameras[c],
                &capture.world_se3_target,
                stride,
            )?;
            Some((k, c, sight))
        })
        .collect()
}

/// The `sights` of `station` in the light of `cells` (one, or one per capture).
pub(crate) fn light_up(
    station: &Station,
    cells: &[Cell],
    sights: &Sights,
    divisions: usize,
    options: &Options,
) -> Result<Vec<ScoredView>> {
    let cells = solve_all(cells, divisions)?;
    Ok(look(station, &cells, sights, options))
}

/// The `sights` of `station` in the solved `cells`.
fn look(
    station: &Station,
    cells: &[SolvedCell],
    sights: &Sights,
    options: &Options,
) -> Vec<ScoredView> {
    let views: Vec<(usize, usize, View<'_>)> = sights
        .par_iter()
        .map(|(k, c, sight)| {
            let cell = cells.get(*k).unwrap_or(&cells[0]);
            let view = View::new(cell, &station.cameras[*c], &station.target, sight);
            (*k, *c, view)
        })
        .collect();
    // One exposure serves a camera's whole run.
    let mut brightest = vec![0.0_f64; station.cameras.len()];
    for (_, c, view) in &views {
        brightest[*c] = brightest[*c].max(view.brightest());
    }
    views
        .par_iter()
        .map(|(k, c, view)| ScoredView {
            capture: *k,
            camera: *c,
            view: view.develop(station.cameras[*c].exposure_s(brightest[*c]), options),
        })
        .collect()
}

/// Score `station`.
///
/// # Errors
///
/// As [`predict`].
pub fn score(station: &Station) -> Result<Score> {
    let all: Vec<usize> = (0..station.captures.len()).collect();
    let options = Options::default();
    let sights = sights(station, &all, options.stride);
    let cells = solve_all(&station.cells, FINE)?;
    let views = look(station, &cells, &sights, &options);
    Ok(Score {
        light_maps: light_maps(station, &cells),
        ..aggregate(station, &views)
    })
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return 0.0;
    }
    v[((v.len() - 1) as f64 * 0.5).round() as usize]
}

/// The aggregate of `views` of `station`.
#[must_use]
pub fn aggregate(station: &Station, views: &[ScoredView]) -> Score {
    aggregate_in(station, station.cell(), views)
}

/// The aggregate of `views` of `station` lit as `cell`.
pub(crate) fn aggregate_in(station: &Station, cell: &Cell, views: &[ScoredView]) -> Score {
    let shares = |ids: Vec<String>| -> Vec<Share> {
        ids.into_iter()
            .map(|id| Share {
                id,
                ..Share::default()
            })
            .collect()
    };
    let mut s = Score {
        views: views.len(),
        radiant_power_w: cell.radiant_power_w(),
        captures: shares(station.captures.iter().map(|c| c.id.clone()).collect()),
        cameras: shares(station.cameras.iter().map(|c| c.id.clone()).collect()),
        outside_validated: outside_validated(cell),
        notes: station.notes.clone(),
        ..Score::default()
    };
    let mut bound2 = 0.0;
    for v in views {
        let p = &v.view;
        s.whole += p.whole;
        s.found += p.found;
        for share in [&mut s.captures[v.capture], &mut s.cameras[v.camera]] {
            share.whole += p.whole;
            share.found += p.found;
        }
        s.by_view.push(ViewShare {
            capture: v.capture,
            camera: v.camera,
            whole: p.whole,
            found: p.found,
            white_dn: p.white_dn,
            black_dn: p.black_dn,
            veil_dn: p.veil_dn,
            blur_px: p.blur_px,
        });
        bound2 += p.whole as f64 * p.bound_px * p.bound_px;
        if p.whole >= LOST_MARKERS && p.found < LOST_SHARE * p.whole as f64 {
            s.views_lost += 1;
        }
        s.mirrored_views += usize::from(p.mirrored);
        s.veil_step_views += usize::from(p.veil_step_share > VEIL_STEP_MAX_SHARE);
        s.veil_step_share = s.veil_step_share.max(p.veil_step_share);
        s.saturated += p.saturated / views.len() as f64;
    }
    if s.whole > 0 {
        s.share = s.found / s.whole as f64;
        s.noise_px = DETECTOR_EFFICIENCY * (bound2 / s.whole as f64).sqrt();
    }
    let of =
        |f: &dyn Fn(&ViewPrediction) -> f64| median(views.iter().map(|v| f(&v.view)).collect());
    s.white_dn = of(&|v| v.white_dn);
    s.black_dn = of(&|v| v.black_dn);
    s.veil_dn = of(&|v| v.veil_dn);
    s.blur_px = of(&|v| v.blur_px);
    s.contrast = of(&|v| {
        let sum = v.white_dn + v.black_dn;
        if sum > 0.0 {
            (v.white_dn - v.black_dn) / sum
        } else {
            0.0
        }
    });
    for (other, light, share) in covered(&cell.lights, &station.target_points(), 0.0) {
        if share >= COVERED_MIN {
            s.outside_validated.push(format!(
                "`{}` stands in the way of `{}`'s light, which the prediction lets through",
                other.id, light.id
            ));
        }
    }
    if s.veil_step_share > STEP_SHARE {
        let edge = if s.veil_step_share < 1.0 {
            format!("of {:.0} % of", 100.0 * s.veil_step_share)
        } else {
            "stronger than".into()
        };
        s.outside_validated.push(format!(
            "a mirrored light puts an edge {edge} a marker's contrast across it, not under {:.0} %",
            100.0 * STEP_SHARE
        ));
    }
    s
}
