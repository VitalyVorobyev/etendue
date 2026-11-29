//! Where the scene's entities hang in the frame tree, their baked poses, and the dataset
//! target calibration-rs takes for a scene target.

use std::collections::BTreeMap;

use etendue_scene::{BakedScenario, ParsedFrameRef, SceneSpec, TargetGeometry};
use nalgebra::Isometry3;

use crate::{Error, Result};

/// Where a frame is ultimately attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Anchor {
    World,
    Robot { robot: String },
}

pub(super) fn anchor(scene: &SceneSpec, id: &str) -> Result<Anchor> {
    let (_, end) = ancestry(scene, id)?;
    Ok(match end {
        ParsedFrameRef::RobotLink { robot, .. } => Anchor::Robot {
            robot: robot.to_owned(),
        },
        _ => Anchor::World,
    })
}

/// Whether `id` hangs (through entity parents) below the entity `ancestor`.
pub(super) fn mounted_on(scene: &SceneSpec, id: &str, ancestor: &str) -> bool {
    ancestry(scene, id).is_ok_and(|(chain, _)| chain.contains(&ancestor))
}

/// The entities above `id`, nearest first, and the frame the chain ends on
/// (the world or a robot link).
///
/// # Errors
///
/// If an entity on the way is missing, a parent does not parse, or the
/// parents form a cycle.
fn ancestry<'s>(scene: &'s SceneSpec, id: &'s str) -> Result<(Vec<&'s str>, ParsedFrameRef<'s>)> {
    let parents: BTreeMap<&str, &etendue_scene::FrameRef> =
        scene.mounted().map(|m| (m.id, m.parent)).collect();
    let mut chain = Vec::new();
    let mut at = id;
    for _ in 0..=parents.len() {
        let parent = parents
            .get(at)
            .ok_or_else(|| Error::InvalidInput(format!("no scene entity `{at}`")))?;
        match parent.parse().map_err(Error::InvalidInput)? {
            ParsedFrameRef::Entity(e) => {
                chain.push(e);
                at = e;
            }
            end => return Ok((chain, end)),
        }
    }
    Err(Error::InvalidInput(format!("parent cycle above `{id}`")))
}

pub(super) struct Poses<'a> {
    baked: &'a BakedScenario,
    index: BTreeMap<&'a str, usize>,
}

impl<'a> Poses<'a> {
    pub(super) fn new(baked: &'a BakedScenario) -> Self {
        let index = baked
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| (f.as_str(), i))
            .collect();
        Self { baked, index }
    }

    pub(super) fn at(&self, frame: &str, k: usize) -> Result<Isometry3<f64>> {
        let i = *self.index.get(frame).ok_or_else(|| {
            Error::InvalidInput(format!("frame `{frame}` is not in the baked scenario"))
        })?;
        Ok(self.baked.samples[k].world_se3_frame[i])
    }
}

/// The calibration-rs dataset target of a scene target, if calibration-rs
/// takes it: a `board` as written; a printed chessboard; a printed ChArUco
/// board in OpenCV's layout with one-bit borders and no insets (what the
/// calibration-rs detector assumes).
#[must_use]
pub fn dataset_target(geometry: &TargetGeometry) -> Option<vision_calibration_dataset::TargetSpec> {
    use etendue_scene::{CharucoLayout, PrintedTarget};
    use vision_calibration_dataset::TargetSpec as Board;
    match geometry {
        TargetGeometry::Board { board } => Some(board.clone()),
        TargetGeometry::Printed {
            target:
                PrintedTarget::Chessboard {
                    inner_rows,
                    inner_cols,
                    square_size_mm,
                    inner_square_rel: None,
                },
        } => Some(Board::chessboard(
            *inner_rows,
            *inner_cols,
            square_size_mm / 1000.0,
        )),
        TargetGeometry::Printed {
            target:
                PrintedTarget::Charuco {
                    rows,
                    cols,
                    square_size_mm,
                    marker_size_rel,
                    dictionary,
                    marker_layout: CharucoLayout::OpencvCharuco,
                    border_bits: 1,
                    inner_square_rel: None,
                },
        } => Some(Board::charuco(
            *rows,
            *cols,
            square_size_mm / 1000.0,
            marker_size_rel * square_size_mm / 1000.0,
            dictionary.clone(),
        )),
        _ => None,
    }
}
