//! The random part of a replay's detection error (gate G24.4 (ii)): the repeatability of the
//! detections across two renders of the same views with different render seeds. `#[ignore]`d;
//! `ETENDUE_REPLAY_OUT` and `ETENDUE_REPLAY_RUN` as for [`super::diagnose`], `ETENDUE_REPLAY_PAIR`
//! the folder of the second render (`etendue render <out>/scene.json <out>/baked.json
//! --photometric <document> --seed <s> -o <dir>`, each camera at the replay's exposure), detected
//! into `<dir>/.detections` with the replay's detector configuration.
//!
//! Printed, pooled over the cameras: σ, the per-axis RMS of the paired difference of the
//! features both renders found, over √2; the per-axis RMS of the replay's detections against
//! their true pixels; and what of it is not σ, `√(total² − σ²)`, the detector's bias.

use std::collections::HashMap;
use std::path::Path;

use nalgebra::Point3;
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::dataset_runner::{Detection, detection_detail};

use super::DETECTIONS;
use super::diagnose::{Replay, open};
use super::images::Lookup;

/// A replay's detection error per axis against a second render at `pair`: `[σ, total, n]`, σ
/// the paired repeatability over √2, total the RMS against the true pixels, n the pairs.
pub(super) fn repeatability(r: &Replay, pair: &Path) -> [f64; 3] {
    let lookup = Lookup::new(&r.target);
    let ours = FsDetectionCache::new(&r.detections);
    let theirs = FsDetectionCache::new(pair.join(DETECTIONS));
    let points = |root: &Path, cache: &FsDetectionCache, camera: usize, image: &str| {
        let detail = detection_detail(
            &r.spec,
            root,
            camera,
            Path::new(image),
            Detection::Cached(cache),
        )
        .unwrap();
        detail
            .features
            .iter()
            .filter_map(|f| {
                let [x, y, z] = f.world_xyz;
                let p = r.target.etendue_se3_calibration * Point3::new(x, y, z);
                Some((lookup.find(&p)?, f.image_xy))
            })
            .collect::<HashMap<usize, [f64; 2]>>()
    };
    let (mut paired, mut n, mut total, mut m) = (0.0, 0usize, 0.0, 0usize);
    for capture in &r.gt.captures {
        for (camera, view) in capture.views.iter().enumerate() {
            if !pair.join(&view.image).is_file() {
                continue;
            }
            let a = points(&r.data, &ours, camera, &view.image);
            let b = points(pair, &theirs, camera, &view.image);
            for (point, pa) in &a {
                if let Some(t) = view.points.get(*point).and_then(|p| p.pixel) {
                    total += (pa[0] - t[0]).powi(2) + (pa[1] - t[1]).powi(2);
                    m += 1;
                }
                if let Some(pb) = b.get(point) {
                    paired += (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2);
                    n += 1;
                }
            }
        }
    }
    let per_axis = |ss: f64, k: usize| (ss / (2 * k) as f64).sqrt();
    [
        per_axis(paired, n) / 2f64.sqrt(),
        per_axis(total, m),
        n as f64,
    ]
}

#[test]
#[ignore = "needs a replay and a second render of it on disk"]
fn detection_repeatability() {
    let Some(r) = open() else { return };
    let Ok(pair) = std::env::var("ETENDUE_REPLAY_PAIR") else {
        eprintln!("ETENDUE_REPLAY_PAIR not set: skipped");
        return;
    };
    let [sigma, total, n] = repeatability(&r, Path::new(&pair));
    println!(
        "repeatability over {n} paired features: σ {sigma:.4} px/axis; against the true pixels \
         {total:.4} px/axis; bias √(total² − σ²) {:.4} px/axis",
        (total * total - sigma * sigma).max(0.0).sqrt()
    );
}
