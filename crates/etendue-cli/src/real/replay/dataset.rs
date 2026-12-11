//! The replay's dataset: the real manifest, copied, pointing at the rendered images and the poses
//! the calibration took.
//!
//! What changes from the real `dataset.toml`:
//! - each camera's images are its rendered ones (`images/<camera>/<capture>.png`), one per view
//!   the real calibration took, in its order; whole images, so no region of interest;
//! - the robot poses are those views' poses, in `robot_poses.txt`: row-major 4×4 matrices (the
//!   format of every real dataset so far), in the real manifest's transform convention and units,
//!   paired by index;
//! - the target is the board the replay drew, and its cover is the replay's (`--cover-model`);
//! - a laser workflow's laser images and extraction are dropped: the replay is of the target
//!   images, calibrated by the rig hand-eye workflow.
//!
//! Everything else (the detector settings, the description) is the real manifest's.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use nalgebra::Isometry3;
use vision_calibration_dataset::{
    DatasetSpec, ImagePattern, PoseConvention, PosePairing, ProblemKind, RobotPoseFormat,
    RobotPoseSource, RotationFormat, TargetCoverSpec, TargetSpec, TransformConvention,
    TranslationUnits,
};

use super::poses::capture_id;

/// The manifest's file name in the dataset folder.
pub const MANIFEST: &str = "dataset.toml";
/// The robot poses' file name in the dataset folder.
pub const POSES: &str = "robot_poses.txt";

/// Write the replay's manifest and robot poses into `dir`, from the real manifest `real`: the
/// replay's `topology`, `board` and `cover`, and the `base_se3_tcp` of each view. Returns the
/// manifest's path.
///
/// # Errors
///
/// A real manifest without a pose convention, or a file that cannot be written or does not read
/// back as a manifest.
pub fn write_dataset(
    dir: &Path,
    real: &DatasetSpec,
    topology: ProblemKind,
    board: &TargetSpec,
    cover: Option<TargetCoverSpec>,
    base_se3_tcp: &[Isometry3<f64>],
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let convention = real
        .pose_convention
        .as_ref()
        .context("the real manifest has no pose convention")?;
    let mut spec = real.clone();
    spec.topology = topology;
    spec.target = board.clone();
    spec.target_cover = cover;
    spec.laser = None;
    spec.upstream_calibration = None;
    spec.unresolved.clear();
    for camera in &mut spec.cameras {
        camera.images = ImagePattern::List {
            paths: (0..base_se3_tcp.len())
                .map(|k| PathBuf::from(format!("images/{}/{}.png", camera.id, capture_id(k))))
                .collect(),
        };
        camera.roi_xywh = None;
        camera.laser_images = None;
    }
    spec.robot_poses = Some(RobotPoseSource::new(POSES, RobotPoseFormat::Rowmajor4x4));
    spec.pose_pairing = Some(PosePairing::ByIndex);
    spec.pose_convention = Some(PoseConvention::new(
        convention.transform,
        RotationFormat::Matrix4x4RowMajor,
        convention.translation_units,
    ));
    std::fs::write(
        dir.join(POSES),
        rows(
            base_se3_tcp,
            convention.transform,
            convention.translation_units,
        ),
    )
    .with_context(|| format!("writing {}", dir.join(POSES).display()))?;
    let path = dir.join(MANIFEST);
    let text = toml::to_string(&spec).context("writing the replay's manifest")?;
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    DatasetSpec::from_path(&path).with_context(|| format!("reading back {}", path.display()))?;
    Ok(path)
}

/// One row-major 4×4 matrix per line, in `transform`'s direction and `units`.
fn rows(
    base_se3_tcp: &[Isometry3<f64>],
    transform: TransformConvention,
    units: TranslationUnits,
) -> String {
    let scale = match units {
        TranslationUnits::Mm => 1000.0,
        _ => 1.0,
    };
    let mut out = String::new();
    for pose in base_se3_tcp {
        let pose = match transform {
            TransformConvention::TTcpBase | TransformConvention::TTcpWorld => pose.inverse(),
            _ => *pose,
        };
        let r = pose.rotation.to_rotation_matrix();
        let t = pose.translation.vector * scale;
        let m = [
            [r[(0, 0)], r[(0, 1)], r[(0, 2)], t.x],
            [r[(1, 0)], r[(1, 1)], r[(1, 2)], t.y],
            [r[(2, 0)], r[(2, 1)], r[(2, 2)], t.z],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let values: Vec<String> = m.iter().flatten().map(f64::to_string).collect();
        let _ = writeln!(out, "{}", values.join(" "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Translation3, UnitQuaternion, Vector3};

    #[test]
    fn rows_keep_the_convention_and_units() {
        let pose = Isometry3::from_parts(
            Translation3::new(0.5, -0.25, 1.0),
            UnitQuaternion::from_axis_angle(&Vector3::z_axis(), std::f64::consts::FRAC_PI_2),
        );
        let mm = rows(&[pose], TransformConvention::TBaseTcp, TranslationUnits::Mm);
        let v: Vec<f64> = mm.split_whitespace().map(|s| s.parse().unwrap()).collect();
        assert_eq!(v.len(), 16);
        assert_eq!([v[3], v[7], v[11]], [500.0, -250.0, 1000.0]);
        assert!((v[1] + 1.0).abs() < 1e-15 && (v[4] - 1.0).abs() < 1e-15);
        let inverse = rows(&[pose], TransformConvention::TTcpBase, TranslationUnits::M);
        let w: Vec<f64> = inverse
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let t = pose.inverse().translation.vector;
        assert_eq!([w[3], w[7], w[11]], [t.x, t.y, t.z]);
    }
}
