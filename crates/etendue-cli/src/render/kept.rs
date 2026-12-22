//! Making a render from a kept one. Light adds linearly, so a render that keeps each light's part
//! of the image apart (Cycles light groups, `RenderSettings::light_groups`) gives the image at any
//! other power or colour of its lights by weighting the parts; and one that differs only in what is
//! computed after Blender (the exposure, the sensor, the blur) takes the kept image as it is.
//!
//! A finished render leaves [`FILE`] beside its EXRs: what they were lit with, and a digest of
//! everything else in their job. A render cut short leaves none, so it is never reused.

use std::hash::Hasher;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use etendue_synth::images::{LinearImage, read_exr_branches, read_exr_combined, read_exr_weighted};
use etendue_synth::job::{AMBIENT_GROUP, JobLight, RenderJob, light_group};
use serde::{Deserialize, Serialize};

/// The record of a finished render, in its output directory.
const FILE: &str = "exr/kept.json";

/// What a finished render's EXRs hold.
#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    /// Digest of the job without its light, and of the Blender that rendered it.
    digest: String,
    /// Whether the EXRs keep each light's part apart.
    light_groups: bool,
    /// Per light, in the job's order: its power and colour.
    lights: Vec<([f64; 3], f64)>,
    /// The ambient light's colour and radiance.
    ambient: ([f64; 3], f64),
}

/// How to read the EXRs of a render for a job: as they are, or as weighted light groups.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mix(Option<Vec<(String, [f32; 3])>>);

impl Kept {
    fn of(job: &RenderJob, blender: &str) -> Result<Self> {
        Ok(Self {
            digest: digest(job, blender)?,
            light_groups: job.render.light_groups,
            lights: job.lights.iter().map(|l| (l.color, l.power_w)).collect(),
            ambient: (job.render.ambient_color, job.render.ambient),
        })
    }

    /// The weights that turn this render into `new`; none when Blender has to render it.
    fn mix(&self, new: &Self) -> Option<Mix> {
        if self.digest != new.digest || self.lights.len() != new.lights.len() {
            return None;
        }
        if self.lights == new.lights && self.ambient == new.ambient {
            return Some(Mix(None));
        }
        if !self.light_groups {
            return None;
        }
        let mut groups = Vec::with_capacity(self.lights.len() + 1);
        for (i, (old, new)) in self.lights.iter().zip(&new.lights).enumerate() {
            groups.push((light_group(i), gain(old, new)?));
        }
        groups.push((AMBIENT_GROUP.to_owned(), gain(&self.ambient, &new.ambient)?));
        Some(Mix(Some(groups)))
    }
}

/// The factor per channel from one light (colour, power) to another; none where the render has no
/// light to scale.
fn gain(old: &([f64; 3], f64), new: &([f64; 3], f64)) -> Option<[f32; 3]> {
    let mut out = [0.0; 3];
    for (c, g) in out.iter_mut().enumerate() {
        let (from, to) = (old.0[c] * old.1, new.0[c] * new.1);
        *g = if to == 0.0 {
            0.0
        } else if from > 0.0 {
            (to / from) as f32
        } else {
            return None;
        };
    }
    Some(out)
}

/// A digest of `job` without the power and colour of its lights, and of `blender`'s version.
fn digest(job: &RenderJob, blender: &str) -> Result<String> {
    let mut unlit = job.clone();
    unlit.render.ambient = 0.0;
    unlit.render.ambient_color = [1.0; 3];
    unlit.lights = job
        .lights
        .iter()
        .map(|l| JobLight {
            power_w: 0.0,
            color: [1.0; 3],
            radiance: None,
            ..l.clone()
        })
        .collect();
    // Fixed keys: the same in every run of one build, which is as long as a kept render lives.
    #[allow(deprecated)]
    let mut hash = std::hash::SipHasher::new();
    hash.write(blender.as_bytes());
    hash.write(&serde_json::to_vec(&unlit)?);
    Ok(format!("{:016x}", hash.finish()))
}

/// Record that `out` holds the finished EXRs of `job`.
pub(super) fn record(job: &RenderJob, blender: &str, out: &Path) -> Result<()> {
    let path = out.join(FILE);
    std::fs::write(&path, serde_json::to_string(&Kept::of(job, blender)?)?)
        .with_context(|| format!("writing {}", path.display()))
}

/// Put the EXRs of `job` into `out` from the first of `kept` that has them, and say how to read
/// them; none when no kept render does. The files are linked, not copied, where the disk allows:
/// each folder can then be cleared on its own.
pub(super) fn take(
    job: &RenderJob,
    blender: &str,
    kept: &[PathBuf],
    out: &Path,
) -> Result<Option<Mix>> {
    if kept.is_empty() {
        return Ok(None);
    }
    let new = Kept::of(job, blender)?;
    for dir in kept.iter().filter(|d| d.as_path() != out) {
        let Some(mix) = std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_slice::<Kept>(&text).ok())
            .and_then(|k| k.mix(&new))
        else {
            continue;
        };
        let files = job
            .shots
            .iter()
            .flat_map(|s| &s.outputs)
            .map(|o| o.path.as_str());
        for file in files.chain([FILE]) {
            place(&dir.join(file), &out.join(file))?;
        }
        return Ok(Some(mix));
    }
    Ok(None)
}

fn place(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if to.exists() {
        std::fs::remove_file(to).with_context(|| format!("replacing {}", to.display()))?;
    }
    std::fs::hard_link(from, to)
        .or_else(|_| std::fs::copy(from, to).map(|_| ()))
        .with_context(|| format!("taking {}", from.display()))
}

impl Mix {
    /// The linear image of one EXR.
    pub(super) fn read(&self, exr: &Path) -> Result<LinearImage> {
        Ok(match &self.0 {
            None => read_exr_combined(exr)?,
            Some(groups) => read_exr_weighted(exr, groups)?,
        })
    }

    /// The same image in its two branches: seen directly or through a cover, and mirrored in one.
    pub(super) fn read_branches(&self, exr: &Path) -> Result<[LinearImage; 2]> {
        Ok(read_exr_branches(exr, self.0.as_deref())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [f64; 3] = [1.0; 3];

    fn kept(lights: &[([f64; 3], f64)], ambient: f64, light_groups: bool) -> Kept {
        Kept {
            digest: "d".into(),
            light_groups,
            lights: lights.to_vec(),
            ambient: (WHITE, ambient),
        }
    }

    #[test]
    fn a_render_is_weighted_to_other_powers() {
        let old = kept(&[(WHITE, 4.0), (WHITE, 2.0)], 0.5, true);
        let new = kept(&[(WHITE, 6.0), (WHITE, 0.0)], 0.5, true);
        let Some(Mix(Some(groups))) = old.mix(&new) else {
            panic!("not mixed");
        };
        assert_eq!(
            groups,
            vec![
                (light_group(0), [1.5; 3]),
                (light_group(1), [0.0; 3]),
                (AMBIENT_GROUP.to_owned(), [1.0; 3]),
            ]
        );
        // A colour scales its channels.
        let red = kept(&[([1.0, 0.5, 0.0], 4.0), (WHITE, 2.0)], 0.5, true);
        let Some(Mix(Some(groups))) = old.mix(&red) else {
            panic!("not mixed");
        };
        assert_eq!(groups[0].1, [1.0, 0.5, 0.0]);
    }

    #[test]
    fn the_same_light_needs_no_groups() {
        let old = kept(&[(WHITE, 4.0)], 0.0, false);
        assert_eq!(old.mix(&old), Some(Mix(None)));
        // Another power does.
        assert_eq!(old.mix(&kept(&[(WHITE, 5.0)], 0.0, false)), None);
    }

    #[test]
    fn what_the_render_does_not_hold_is_rendered() {
        let old = kept(&[(WHITE, 0.0)], 0.0, true);
        // A light that was off, an ambient that was dark.
        assert_eq!(old.mix(&kept(&[(WHITE, 1.0)], 0.0, true)), None);
        assert_eq!(old.mix(&kept(&[(WHITE, 0.0)], 1.0, true)), None);
        // Anything else of the job.
        let other = Kept {
            digest: "e".into(),
            ..kept(&[(WHITE, 0.0)], 0.0, true)
        };
        assert_eq!(old.mix(&other), None);
    }
}
