//! The cover a calibration models over the target: what `--cover-model` chooses, the cover
//! each workflow is given for it, and where a laser workflow reads the laser line.
//!
//! calibration-rs models a transparent cover (a slab of given index over the pattern) in every
//! workflow etendue runs; the single-camera ones (planar intrinsics aside) take a stated
//! thickness only, since one camera's views do not determine it. A laser workflow is also told
//! where the laser line scatters ([`LaserScatter`]): on the cover's top face (`cover_top`, an
//! anti-glare top), the line seen directly, or on the pattern under a clear cover (`pattern`),
//! seen through the glass. The second needs the apex of each laser's fan in its camera's frame
//! ([`pattern_apexes`]): the sheet refracts entering the cover, so a fan does not stay a plane
//! inside it. etendue's ground truth records both (`etendue_synth::laser_cover`, `gt.json`'s
//! `target.laser_scatter` and each laser's `camera_apexes`), and the workflow is given the
//! dataset's.

use anyhow::{Context, Result, bail};
use etendue_scene::Problem;
use etendue_synth::dataset::GroundTruth;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use vision_calibration_core::TargetCover;
use vision_calibration_dataset::{LaserScatter, TargetCoverSpec};

use super::truth::Truth;

/// How a calibration models a cover over the target (`--cover-model`).
///
/// Where it is optional, `None` is the automatic choice: [`CoverModel::Stated`] when the dataset
/// (or a replay's cell) has a cover, [`CoverModel::None`] when it has none.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, clap::ValueEnum,
)]
#[serde(rename_all = "snake_case")]
pub enum CoverModel {
    /// No cover in the calibration.
    None,
    /// The cover, its thickness given.
    Stated,
    /// The cover, its thickness estimated (from the given one as the start).
    Estimate,
}

/// The cover `problem`'s workflow is given for a dataset whose target has `cover`, its laser
/// lines scattering at `scatter` (`None`: the cover's top face, as a ground truth before
/// version 6 has it), under `model` (`None`: automatic). `Ok(None)`: the workflow calibrates
/// without a cover.
///
/// - A laser workflow's cover says where the line scatters: the dataset's surface.
/// - The single-camera workflows with a robot or a laser (single-camera hand-eye, laserline
///   device) take a stated thickness only (one camera does not determine it), so under
///   [`CoverModel::Estimate`] they hold the dataset's.
///
/// # Errors
///
/// A model that needs a cover on a dataset without one.
pub(crate) fn workflow_cover(
    problem: Problem,
    cover: Option<&TargetCover>,
    scatter: Option<etendue_scene::LaserScatter>,
    model: Option<CoverModel>,
) -> Result<Option<TargetCoverSpec>> {
    let (model, cover) = match (model, cover) {
        (Some(CoverModel::None), _) | (None, None) => return Ok(None),
        (None, Some(cover)) => (CoverModel::Stated, cover),
        (Some(model), None) => bail!(
            "`--cover-model {}` needs a cover on the dataset's target (its surface's `cover`)",
            name(model)
        ),
        (Some(model), Some(cover)) => (model, cover),
    };
    let laser = matches!(
        problem,
        Problem::LaserlineDevice | Problem::RigHandeyeLaserline
    );
    let one_camera = matches!(
        problem,
        Problem::LaserlineDevice | Problem::SingleCamHandeye
    );
    let estimated = model == CoverModel::Estimate && !one_camera;
    let spec = if estimated {
        TargetCoverSpec::estimated(cover.thickness_m())
    } else {
        TargetCoverSpec::stated(cover.thickness_m())
    }
    .with_refractive_index(cover.refractive_index());
    Ok(Some(if laser {
        spec.with_laser_scatter(match scatter {
            Some(etendue_scene::LaserScatter::Pattern) => LaserScatter::Pattern,
            Some(etendue_scene::LaserScatter::CoverTop) | None => LaserScatter::CoverTop,
        })
    } else {
        spec
    }))
}

/// The apex of each of `cameras`' own laser fans in that camera's frame (metres, in `cameras`'
/// order), when `spec` reads the line on the pattern under the cover; `Ok(None)` otherwise,
/// where calibration-rs does not use one. They are the ground truth's `camera_apexes`: the
/// laser's origin in the camera's projection frame, the frame its `camera_planes` are in.
///
/// # Errors
///
/// A camera without a laser, or a truth that does not record its apex (a real calibration's
/// twin).
pub(crate) fn pattern_apexes(
    spec: Option<&TargetCoverSpec>,
    truth: &Truth,
    cameras: &[usize],
) -> Result<Option<Vec<[f64; 3]>>> {
    if spec.and_then(|s| s.laser_scatter) != Some(LaserScatter::Pattern) {
        return Ok(None);
    }
    cameras
        .iter()
        .map(|&i| {
            let id = &truth.gt.cameras[i].id;
            let laser = truth
                .laser(i)
                .with_context(|| format!("camera `{id}` has no laser"))?;
            laser.camera_apexes.get(i).copied().with_context(|| {
                format!(
                    "laser `{}` has no apex in camera `{id}`'s frame, which calibration-rs needs \
                     to read a line on the pattern under a cover: the ground truth does not \
                     record it (a real calibration's twin)",
                    laser.id
                )
            })
        })
        .collect::<Result<_>>()
        .map(Some)
}

/// What a calibration of `gt`'s dataset under `model` gets wrong about its laser lines, if
/// anything: a line that scatters on the pattern under a clear cover, calibrated as a bare
/// target (`--cover-model none`). With the cover, each laser workflow reads the line where the
/// dataset has it.
#[must_use]
pub fn laser_scatter_note(gt: &GroundTruth, model: Option<CoverModel>) -> Option<String> {
    let on_pattern = gt.target.laser_scatter == Some(etendue_scene::LaserScatter::Pattern);
    (on_pattern
        && gt.target.cover.is_some()
        && !gt.lasers.is_empty()
        && model == Some(CoverModel::None))
    .then(|| {
        "note: the laser line of this dataset scatters on the pattern under the target's cover \
         and is seen through it; calibrated without a cover, its laser planes come out beyond \
         the light, seen from the camera (docs/measurements/laser_under_cover.md)"
            .into()
    })
}

fn name(model: CoverModel) -> &'static str {
    match model {
        CoverModel::None => "none",
        CoverModel::Stated => "stated",
        CoverModel::Estimate => "estimate",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::LaserScatter as Scatter;

    fn cover() -> TargetCover {
        TargetCover::new(0.002, 1.52).unwrap()
    }

    fn laser(problem: Problem) -> bool {
        matches!(
            problem,
            Problem::LaserlineDevice | Problem::RigHandeyeLaserline
        )
    }

    #[test]
    fn the_automatic_choice_states_the_dataset_s_cover_to_every_workflow() {
        let cover = cover();
        for problem in Problem::ALL {
            assert_eq!(workflow_cover(problem, None, None, None).unwrap(), None);
            for (scatter, read) in [
                (None, LaserScatter::CoverTop),
                (Some(Scatter::CoverTop), LaserScatter::CoverTop),
                (Some(Scatter::Pattern), LaserScatter::Pattern),
            ] {
                let auto = workflow_cover(problem, Some(&cover), scatter, None)
                    .unwrap()
                    .unwrap();
                assert!(!auto.is_estimated(), "{problem:?}");
                assert_eq!(auto.refractive_index, 1.52);
                assert_eq!(auto.initial_thickness_m(), 0.002);
                assert_eq!(
                    auto.laser_scatter,
                    laser(problem).then_some(read),
                    "{problem:?}"
                );
            }
            assert_eq!(
                workflow_cover(problem, Some(&cover), None, Some(CoverModel::None)).unwrap(),
                None
            );
        }
    }

    #[test]
    fn estimate_is_estimated_except_on_one_camera_with_a_robot_or_a_laser() {
        let cover = cover();
        for problem in Problem::ALL {
            let spec = workflow_cover(problem, Some(&cover), None, Some(CoverModel::Estimate))
                .unwrap()
                .unwrap();
            assert_eq!(
                spec.is_estimated(),
                !matches!(
                    problem,
                    Problem::LaserlineDevice | Problem::SingleCamHandeye
                ),
                "{problem:?}"
            );
        }
    }

    #[test]
    fn a_stated_or_estimated_cover_needs_one_on_the_dataset() {
        for model in [CoverModel::Stated, CoverModel::Estimate] {
            let e = workflow_cover(Problem::RigHandeye, None, None, Some(model)).unwrap_err();
            assert!(e.to_string().contains("needs a cover"), "{e}");
        }
    }
}
