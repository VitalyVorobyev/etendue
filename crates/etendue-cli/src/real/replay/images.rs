//! What the replay's images show, per camera: the levels of the print's paper and ink, and how
//! calibration-rs's detector found its features against the ground truth.
//!
//! - Levels: around each visible feature, a window half the features' spacing wide (in pixels);
//!   its 95th and 5th percentiles are that feature's white and black. The camera's white and black
//!   are their means over every visible feature of every view, and its Michelson contrast is
//!   `(W − B) / (W + B)`.
//! - Detection: the features calibration-rs's detector reports for each image (through the
//!   replay run's detection cache), each matched to the ground-truth point at its target position
//!   (calibration-rs's target frame taken into etendue's, [`super::target`]); its RMS is the
//!   Euclidean distance to that point's true pixel.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::images::read_png_raw;
use nalgebra::Point3;
use vision_calibration_core::CameraParams;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::dataset_runner::{
    Detection, detection_detail, detection_detail_through,
};

use super::target::ReplayTarget;

/// One camera's images.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageStats {
    pub white_dn: f64,
    pub black_dn: f64,
    pub michelson: f64,
    pub detected: usize,
    pub expected: usize,
    pub detection_rms_px: Option<f64>,
}

/// How near (m) a detected feature's target position must be to a drawn point to be it.
const MATCH_M: f64 = 1e-6;

/// The images of camera `camera` (its index in `gt` and in the replay's manifest `spec`, read
/// from `dir`), drawn as `target`; `cache` is the replay run's detection cache. `lens`: the lens a
/// distortion-aware run's result detected the camera through (its first pass), whose detections
/// are then the ones measured; `None`: the plain detections.
///
/// # Errors
///
/// An image that does not read, or a detection that fails.
pub fn camera_stats(
    dir: &Path,
    spec: &DatasetSpec,
    gt: &GroundTruth,
    target: &ReplayTarget,
    camera: usize,
    cache: &FsDetectionCache,
    lens: Option<&CameraParams>,
) -> Result<ImageStats> {
    let lookup = Lookup::new(target);
    let (mut white, mut black, mut levels) = (0.0, 0.0, 0usize);
    let (mut detected, mut expected, mut sq, mut matched) = (0, 0, 0.0, 0usize);
    for capture in &gt.captures {
        let view = &capture.views[camera];
        let visible: Vec<usize> = (0..view.points.len())
            .filter(|&i| view.points[i].visible() && view.points[i].pixel.is_some())
            .collect();
        let truth: HashMap<usize, [f64; 2]> = visible
            .iter()
            .filter_map(|&i| Some((view.points[i].point, view.points[i].pixel?)))
            .collect();
        expected += visible.len();
        let image = read_png_raw(&dir.join(&view.image))
            .with_context(|| format!("reading {}", view.image))?;
        let r = half_spacing(view, &visible);
        for &i in &visible {
            let Some(pixel) = view.points[i].pixel else {
                continue;
            };
            if let Some((w, b)) = window_levels(&image, pixel, r) {
                white += w;
                black += b;
                levels += 1;
            }
        }
        let image = Path::new(&view.image);
        let detail = match lens {
            Some(lens) => {
                detection_detail_through(spec, dir, camera, image, Detection::Cached(cache), lens)
            }
            None => detection_detail(spec, dir, camera, image, Detection::Cached(cache)),
        }
        .with_context(|| format!("detecting {}", view.image))?;
        detected += detail.features.len();
        for f in &detail.features {
            let [x, y, z] = f.world_xyz;
            let Some(point) = lookup.find(&(target.etendue_se3_calibration * Point3::new(x, y, z)))
            else {
                continue;
            };
            if let Some(p) = truth.get(&point) {
                let (dx, dy) = (f.image_xy[0] - p[0], f.image_xy[1] - p[1]);
                sq += dx * dx + dy * dy;
                matched += 1;
            }
        }
    }
    let n = levels.max(1) as f64;
    let (white_dn, black_dn) = (white / n, black / n);
    Ok(ImageStats {
        white_dn,
        black_dn,
        michelson: if white_dn + black_dn > 0.0 {
            (white_dn - black_dn) / (white_dn + black_dn)
        } else {
            0.0
        },
        detected,
        expected,
        detection_rms_px: (matched > 0).then(|| (sq / matched as f64).sqrt()),
    })
}

/// Half the median pixel distance between consecutive visible points (neighbours on a board's
/// rows), at least 2 px.
pub(super) fn half_spacing(view: &etendue_synth::dataset::GtView, visible: &[usize]) -> f64 {
    let mut d: Vec<f64> = visible
        .windows(2)
        .filter(|w| w[1] == w[0] + 1)
        .filter_map(|w| {
            let (a, b) = (view.points[w[0]].pixel?, view.points[w[1]].pixel?);
            Some((a[0] - b[0]).hypot(a[1] - b[1]))
        })
        .collect();
    if d.is_empty() {
        return 2.0;
    }
    d.sort_by(f64::total_cmp);
    (0.5 * d[d.len() / 2]).max(2.0)
}

/// The 95th and 5th percentiles of the window of half-width `r` about `pixel`; `None` when it
/// leaves the image.
fn window_levels(
    image: &etendue_synth::sensor::RawImage,
    pixel: [f64; 2],
    r: f64,
) -> Option<(f64, f64)> {
    let (w, h) = (f64::from(image.width), f64::from(image.height));
    let (x0, x1) = ((pixel[0] - r).round(), (pixel[0] + r).round());
    let (y0, y1) = ((pixel[1] - r).round(), (pixel[1] + r).round());
    if x0 < 0.0 || y0 < 0.0 || x1 >= w || y1 >= h {
        return None;
    }
    let mut values = Vec::new();
    for y in y0 as u32..=y1 as u32 {
        for x in x0 as u32..=x1 as u32 {
            values.push(image.dn[(y * image.width + x) as usize]);
        }
    }
    values.sort_unstable();
    let at = |q: f64| f64::from(values[((values.len() - 1) as f64 * q).round() as usize]);
    Some((at(0.95), at(0.05)))
}

/// The drawn points (index, position) in each 10 µm cell.
type Cells = HashMap<(i64, i64), Vec<(usize, Point3<f64>)>>;

/// The drawn points by position, on a 10 µm grid.
pub(super) struct Lookup {
    cells: Cells,
}

impl Lookup {
    const CELL_M: f64 = 1e-5;

    fn key(p: &Point3<f64>) -> (i64, i64) {
        (
            (p.x / Self::CELL_M).floor() as i64,
            (p.y / Self::CELL_M).floor() as i64,
        )
    }

    pub(super) fn new(target: &ReplayTarget) -> Self {
        let mut cells = Cells::new();
        for (i, p) in target.points.iter().enumerate() {
            let xyz = p.xyz();
            cells.entry(Self::key(&xyz)).or_default().push((i, xyz));
        }
        Self { cells }
    }

    /// The drawn point within [`MATCH_M`] of `p`.
    pub(super) fn find(&self, p: &Point3<f64>) -> Option<usize> {
        let (kx, ky) = Self::key(p);
        (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (kx + dx, ky + dy)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .find(|(_, q)| (q - p).norm() <= MATCH_M)
            .map(|(i, _)| *i)
    }
}
