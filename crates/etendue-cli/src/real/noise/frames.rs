//! A dataset's frames, per camera: the target frames the manifest lists, and the laser frames (its
//! `laser_images`, or a capture's `laser_<k>` beside each `target_<k>`), each cut to the camera's
//! region; and the statistics of a set of frames.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use etendue_synth::images::read_png_raw;
use etendue_synth::sensor::RawImage;
use serde::{Deserialize, Serialize};
use vision_calibration_dataset::{CameraSource, DatasetSpec, ImagePattern};
use vision_calibration_pipeline::dataset_runner::input_files;

/// One camera's frames.
pub struct CameraFrames {
    pub id: String,
    /// The camera's region of its images, `[x, y, w, h]`; `None` for the whole image.
    pub roi: Option<[u32; 4]>,
    pub target: Vec<PathBuf>,
    pub laser: Vec<PathBuf>,
}

/// Every camera's frames in `spec`, its relative paths read from `base`.
///
/// # Errors
///
/// An image pattern calibration-rs cannot list, or a camera without target frames.
pub fn camera_frames(spec: &DatasetSpec, base: &Path) -> Result<Vec<CameraFrames>> {
    spec.cameras
        .iter()
        .map(|camera| {
            let target = listed(spec, camera, &camera.images, base)?;
            if target.is_empty() {
                bail!("camera {} lists no images", camera.id);
            }
            let laser = match &camera.laser_images {
                Some(pattern) => listed(spec, camera, pattern, base)?,
                None => target.iter().filter_map(|p| laser_beside(p)).collect(),
            };
            Ok(CameraFrames {
                id: camera.id.clone(),
                roi: camera.roi_xywh,
                target,
                laser,
            })
        })
        .collect()
}

/// The files `pattern` names for `camera`, through calibration-rs's own listing (a manifest of
/// that camera and pattern alone).
fn listed(
    spec: &DatasetSpec,
    camera: &CameraSource,
    pattern: &ImagePattern,
    base: &Path,
) -> Result<Vec<PathBuf>> {
    let mut one = spec.clone();
    let mut source = camera.clone();
    source.images = pattern.clone();
    source.laser_images = None;
    one.cameras = vec![source];
    one.robot_poses = None;
    one.upstream_calibration = None;
    input_files(&one, base).with_context(|| format!("listing camera {}'s images", camera.id))
}

/// A capture's laser frame beside its target frame: `laser_<k>.png` for `target_<k>.png`, if it
/// exists.
fn laser_beside(target: &Path) -> Option<PathBuf> {
    let name = target.file_name()?.to_str()?;
    let laser = target.with_file_name(format!("laser_{}", name.strip_prefix("target_")?));
    laser.is_file().then_some(laser)
}

/// An 8-bit frame, read.
///
/// # Errors
///
/// A file that does not read, is not a grayscale PNG, is not 8-bit, or is smaller than `roi`.
pub fn read_frame(path: &Path, roi: Option<[u32; 4]>) -> Result<(RawImage, [usize; 4])> {
    let image = read_png_raw(path)?;
    if image.bits != 8 {
        bail!("{}: a {}-bit image; 8-bit only", path.display(), image.bits);
    }
    let [x, y, w, h] = roi.unwrap_or([0, 0, image.width, image.height]);
    if x + w > image.width || y + h > image.height {
        bail!(
            "{}: {}×{} is smaller than its region {:?}",
            path.display(),
            image.width,
            image.height,
            [x, y, w, h]
        );
    }
    Ok((image, [x, y, w, h].map(|v| v as usize)))
}

/// What a set of frames' codes are, over their regions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Codes {
    pub frames: usize,
    /// The lowest code that holds at least 0.1 % of the pixels: where a clipped black piles up.
    pub floor_dn: u16,
    /// The share of pixels at the floor code or below.
    pub at_floor: f64,
    /// The 1st, 50th and 99th percentile of the codes.
    pub percentiles_dn: [u16; 3],
    pub mean_dn: f64,
    /// The code saturated pixels pile up at: the highest code seen, if it holds at least 0.1 % of
    /// the pixels, lowered through each code below that holds eight times the next one down; else
    /// 255.
    pub ceiling_dn: u16,
    /// The share of pixels at the ceiling or above.
    pub saturated: f64,
}

/// A histogram of 8-bit codes.
#[derive(Clone)]
pub struct Histogram {
    counts: [u64; 256],
    frames: usize,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            counts: [0; 256],
            frames: 0,
        }
    }
}

impl Histogram {
    /// Count `image`'s codes in `roi`.
    pub fn add(&mut self, image: &RawImage, roi: [usize; 4]) {
        let [x0, y0, w, h] = roi;
        let width = image.width as usize;
        for y in y0..y0 + h {
            for &v in &image.dn[y * width + x0..y * width + x0 + w] {
                self.counts[usize::from(v.min(255))] += 1;
            }
        }
        self.frames += 1;
    }

    pub fn merge(&mut self, other: &Self) {
        for (a, b) in self.counts.iter_mut().zip(&other.counts) {
            *a += b;
        }
        self.frames += other.frames;
    }

    /// The histogram's summary; `None` when it is empty.
    #[must_use]
    pub fn codes(&self) -> Option<Codes> {
        let n: u64 = self.counts.iter().sum();
        if n == 0 {
            return None;
        }
        let share = |c: u64| c as f64 / n as f64;
        let floor = (0..256)
            .find(|&v| share(self.counts[v]) >= 1e-3)
            .unwrap_or(0);
        let percentile = |p: f64| {
            let rank = (p * n as f64).ceil().max(1.0) as u64;
            let mut seen = 0;
            (0..256)
                .find(|&v| {
                    seen += self.counts[v];
                    seen >= rank
                })
                .unwrap_or(255) as u16
        };
        let mean = self
            .counts
            .iter()
            .enumerate()
            .map(|(v, &c)| v as f64 * c as f64)
            .sum::<f64>()
            / n as f64;
        Some(Codes {
            frames: self.frames,
            floor_dn: floor as u16,
            at_floor: share(self.counts[..=floor].iter().sum()),
            percentiles_dn: [percentile(0.01), percentile(0.5), percentile(0.99)],
            mean_dn: mean,
            ceiling_dn: self.ceiling(),
            saturated: share(self.counts[usize::from(self.ceiling())..].iter().sum()),
        })
    }

    /// The code saturated pixels pile up at: the highest code seen, if it holds at least 0.1 % of
    /// the pixels, lowered through each code below that holds eight times the next one down
    /// (a camera that clips below 255, at one code or two); else 255.
    #[must_use]
    pub fn ceiling(&self) -> u16 {
        let n: u64 = self.counts.iter().sum();
        let Some(mut c) = (128..256).rev().find(|&v| self.counts[v] > 0) else {
            return 255;
        };
        let piled = |v: usize| self.counts[v] as f64 >= 1e-3 * n as f64;
        if !piled(c) {
            return 255;
        }
        while c > 129 && piled(c - 1) && self.counts[c - 1] > 8 * self.counts[c - 2].max(1) {
            c -= 1;
        }
        c as u16
    }
}
