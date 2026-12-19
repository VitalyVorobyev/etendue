//! calibration-rs's detector on a rendered image, as the real runs use it: `detect_target` on the
//! 8-bit image, ring centres photometric, the blur measured. Each image is detected at
//! [`DITHERS`] offsets across one DN before the rounding; a feature's centre and σ are the
//! medians over the offsets that found it, and it counts when half of them did.

use std::collections::HashMap;

use vision_calibration_dataset::{DetectorSpec, TargetSpec};
use vision_calibration_detect::GrayImageView;
use vision_calibration_pipeline::dataset_runner::detect_target;

use super::cells::SIZE;
use super::mosaic::parallel;

/// The dither offsets per image.
const DITHERS: u32 = 8;

/// A detected feature: its centre, px, and the detector's blur σ `√(tr Σ_psf / 2)`, px, when it
/// measured one.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub pixel: [f64; 2],
    pub sigma_px: Option<f64>,
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// The features of `image` (linear, 1.0 at 255 DN, row-major [`SIZE`]).
pub fn detect(spec: &TargetSpec, detector: &DetectorSpec, image: &[f64]) -> Vec<Found> {
    type Seen = (Vec<[f64; 2]>, Vec<f64>);
    let mut per: HashMap<[u64; 3], Seen> = HashMap::new();
    // The offsets on their own threads, gathered in offset order.
    let features = parallel(DITHERS as usize, |d| {
        let offset = (d as f64 + 0.5) / f64::from(DITHERS) - 0.5;
        let gray: Vec<u8> = image
            .iter()
            .map(|x| (x * 255.0 + offset).round().clamp(0.0, 255.0) as u8)
            .collect();
        let view = GrayImageView::new(SIZE[0], SIZE[1], &gray).expect("an image");
        detect_target(view, spec, Some(detector)).unwrap_or_default()
    });
    for f in features.into_iter().flatten() {
        let e = per.entry(f.world_xyz.map(f64::to_bits)).or_default();
        e.0.push(f.image_xy);
        if let Some(b) = f.blur {
            e.1.push(((b.psf_px[0] + b.psf_px[2]) / 2.0).max(0.0).sqrt());
        }
    }
    per.into_values()
        .filter(|(xy, _)| 2 * xy.len() as u32 >= DITHERS)
        .map(|(xy, mut sigma)| Found {
            pixel: [0, 1].map(|c| median(&mut xy.iter().map(|p| p[c]).collect::<Vec<_>>())),
            sigma_px: (2 * sigma.len() >= xy.len()).then(|| median(&mut sigma)),
        })
        .collect()
}
