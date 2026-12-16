//! The cover a calibration models over the target: what `--cover-model` chooses, and the cover
//! each workflow is given for it.
//!
//! calibration-rs models a transparent cover (a slab of given index over the pattern) in the
//! planar-intrinsics, rig and laser workflows; its single-camera hand-eye workflow has none. A
//! laser workflow must also be told where the laser line scatters: etendue's ground truth and
//! renders put it on the cover's top face ([`LaserScatter::CoverTop`]), so that is what they
//! state.

use anyhow::{Result, bail};
use etendue_scene::Problem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use vision_calibration_core::TargetCover;
use vision_calibration_dataset::{LaserScatter, TargetCoverSpec};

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

/// The cover `problem`'s workflow is given for a dataset whose target has `cover`, under
/// `model` (`None`: automatic). `Ok(None)`: the workflow calibrates without a cover.
///
/// - A laser workflow's cover says the line scatters on its top face.
/// - The laserline device takes a stated thickness only (one camera does not determine it), so
///   under [`CoverModel::Estimate`] it holds the dataset's.
/// - The single-camera hand-eye workflow models no cover: the automatic choice gives it none.
///
/// # Errors
///
/// A model that needs a cover on a dataset without one, or one asked of the single-camera
/// hand-eye workflow.
pub(crate) fn workflow_cover(
    problem: Problem,
    cover: Option<&TargetCover>,
    model: Option<CoverModel>,
) -> Result<Option<TargetCoverSpec>> {
    let no_cover = problem == Problem::SingleCamHandeye;
    let (model, cover) = match (model, cover) {
        (Some(CoverModel::None), _) | (None, None) => return Ok(None),
        (None, Some(_)) if no_cover => return Ok(None),
        (None, Some(cover)) => (CoverModel::Stated, cover),
        (Some(model), None) => bail!(
            "`--cover-model {}` needs a cover on the dataset's target (its surface's `cover`)",
            name(model)
        ),
        (Some(model), Some(_)) if no_cover => bail!(
            "calibration-rs's single-camera hand-eye workflow models no cover: `--cover-model \
             {}` cannot apply to it (use `none`)",
            name(model)
        ),
        (Some(model), Some(cover)) => (model, cover),
    };
    let laser = matches!(
        problem,
        Problem::LaserlineDevice | Problem::RigHandeyeLaserline
    );
    let estimated = model == CoverModel::Estimate && problem != Problem::LaserlineDevice;
    let spec = if estimated {
        TargetCoverSpec::estimated(cover.thickness_m())
    } else {
        TargetCoverSpec::stated(cover.thickness_m())
    }
    .with_refractive_index(cover.refractive_index());
    Ok(Some(if laser {
        spec.with_laser_scatter(LaserScatter::CoverTop)
    } else {
        spec
    }))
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

    fn cover() -> TargetCover {
        TargetCover::new(0.002, 1.52).unwrap()
    }

    #[test]
    fn the_automatic_choice_states_the_dataset_s_cover_where_the_workflow_has_one() {
        let cover = cover();
        for problem in Problem::ALL {
            assert_eq!(workflow_cover(problem, None, None).unwrap(), None);
            let auto = workflow_cover(problem, Some(&cover), None).unwrap();
            if problem == Problem::SingleCamHandeye {
                assert_eq!(auto, None);
                continue;
            }
            let auto = auto.unwrap();
            assert!(!auto.is_estimated(), "{problem:?}");
            assert_eq!(auto.refractive_index, 1.52);
            assert_eq!(auto.initial_thickness_m(), 0.002);
            let laser = matches!(
                problem,
                Problem::LaserlineDevice | Problem::RigHandeyeLaserline
            );
            assert_eq!(
                auto.laser_scatter,
                laser.then_some(LaserScatter::CoverTop),
                "{problem:?}"
            );
            assert_eq!(
                workflow_cover(problem, Some(&cover), Some(CoverModel::None)).unwrap(),
                None
            );
        }
    }

    #[test]
    fn estimate_is_estimated_except_on_the_laserline_device() {
        let cover = cover();
        for problem in Problem::ALL {
            let spec = workflow_cover(problem, Some(&cover), Some(CoverModel::Estimate));
            if problem == Problem::SingleCamHandeye {
                assert!(spec.is_err());
                continue;
            }
            assert_eq!(
                spec.unwrap().unwrap().is_estimated(),
                problem != Problem::LaserlineDevice,
                "{problem:?}"
            );
        }
    }

    #[test]
    fn a_stated_or_estimated_cover_needs_one_on_the_dataset() {
        for model in [CoverModel::Stated, CoverModel::Estimate] {
            let e = workflow_cover(Problem::RigHandeye, None, Some(model)).unwrap_err();
            assert!(e.to_string().contains("needs a cover"), "{e}");
        }
    }
}
