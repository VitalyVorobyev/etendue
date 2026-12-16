use calib_targets::core::{GrayImageView, ImageRefiner, OnRefinerReject};
use chess_corners::DetectionStrategy;
use serde_json::json;
use vision_calibration_dataset::{DetectorSpec, TargetSpec};
use vision_calibration_detect::{PointRejection, RadonLocator, SaddlePointRefiner};
use vision_calibration_pipeline::dataset_runner::detect_target_detail;

use super::*;

fn corner(x: f32, y: f32, strength: f32) -> ChessCorner {
    let mut c = ChessCorner::default();
    c.position.x = x;
    c.position.y = y;
    c.strength = strength;
    c
}

fn xy(c: &ChessCorner) -> [f32; 2] {
    [c.position.x, c.position.y]
}

#[test]
fn locate_moves_to_the_nearest_radon_corner_and_drops_the_unconfirmed() {
    let mut first = corner(10.0, 10.0, 50.0);
    first.axes[0].angle = 0.25;
    let found = [first, corner(20.0, 20.0, 60.0), corner(30.0, 30.0, 70.0)];
    let radon = [
        corner(10.4, 10.0, 1.0e6),
        corner(10.2, 10.1, 2.0e6),
        // Too far from (20, 20).
        corner(21.5, 20.0, 1.0e6),
        // Across a bucket boundary from (30, 30).
        corner(29.6, 29.7, 1.0e6),
    ];
    let out = locate(&found, &radon, 1.0);
    assert_eq!(
        out.located.iter().map(xy).collect::<Vec<_>>(),
        [[10.2, 10.1], [29.6, 29.7]]
    );
    assert_eq!(out.located[0].strength, 50.0, "the ChESS strength stays");
    assert_eq!(out.located[0].axes, first.axes, "the ChESS axes stay");
    assert_eq!(out.unlocated, vec![found[1]]);
}

#[test]
fn equally_near_radon_corners_resolve_to_the_first() {
    let found = [corner(5.0, 5.0, 1.0)];
    let radon = [corner(5.5, 5.0, 1.0), corner(4.5, 5.0, 1.0)];
    assert_eq!(xy(&locate(&found, &radon, 1.0).located[0]), [5.5, 5.0]);
}

/// calibration-rs's `a_radon_corner_places_one_corner_only` (`corner_pass.rs`).
#[test]
fn a_radon_corner_places_one_corner_only() {
    // Both corners choose the one Radon corner; the nearer keeps it.
    let found = [corner(5.0, 5.0, 1.0), corner(5.6, 5.0, 2.0)];
    let radon = [corner(5.5, 5.0, 1.0)];
    let out = locate(&found, &radon, 1.0);
    assert_eq!(out.located.len(), 1);
    assert_eq!(out.located[0].strength, 2.0);
    assert_eq!(out.unlocated, vec![found[0]]);
    // On a tie the first keeps it.
    let found = [corner(5.0, 5.0, 1.0), corner(6.0, 5.0, 2.0)];
    let out = locate(&found, &radon, 1.0);
    assert_eq!(out.located.len(), 1);
    assert_eq!(out.located[0].strength, 1.0);
    assert_eq!(out.unlocated, vec![found[1]]);
}

#[test]
fn the_saddle_point_is_calibration_rs_s_and_keeps_rejected_corners() {
    let CornerPass::One(config) = CornerPass::new(Corners::SaddlePoint).unwrap() else {
        panic!("one pass");
    };
    let Some(ImageRefiner::SaddlePoint(sp)) = config.refiner else {
        panic!("{:?}", config.refiner);
    };
    assert_eq!(sp.radius, 2);
    assert_eq!(sp.max_offset, SaddlePointRefiner::DEFAULT_MAX_OFFSET);
    assert_eq!(sp.det_margin, SaddlePointRefiner::DEFAULT_DET_MARGIN);
    assert_eq!(sp.min_abs_det, SaddlePointRefiner::DEFAULT_MIN_ABS_DET);
    let DetectionStrategy::Chess(chess) = config.strategy else {
        panic!("{:?}", config.strategy);
    };
    assert_eq!(chess.on_refiner_reject, OnRefinerReject::KeepCenterOfMass);
}

/// A 10 × 7-square chessboard of 30 px squares, rolled 12° and off the pixel grid, area-sampled
/// 4 × 4 per pixel (G4.2's radiances), with a little deterministic noise.
fn chessboard_image(size: usize) -> Vec<u8> {
    let (s, (sin, cos)) = (30.0_f64, 12.0_f64.to_radians().sin_cos());
    let c = size as f64 / 2.0 + 0.3;
    let mut seed = 0x2545_f491_u32;
    let mut gray = vec![0_u8; size * size];
    for j in 0..size {
        for i in 0..size {
            let mut acc = 0.0;
            for b in 0..4 {
                for a in 0..4 {
                    let u = i as f64 - 0.5 + (f64::from(a) + 0.5) / 4.0 - c;
                    let v = j as f64 - 0.5 + (f64::from(b) + 0.5) / 4.0 - c - 0.17;
                    let (x, y) = (cos * u + sin * v, -sin * u + cos * v);
                    acc += if x.abs() < 5.0 * s && y.abs() < 3.5 * s {
                        let parity = (x / s + 5.0).floor() + (y / s + 3.5).floor();
                        if parity.rem_euclid(2.0) == 0.0 {
                            7.0
                        } else {
                            204.0
                        }
                    } else {
                        240.0
                    };
                }
            }
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from(seed >> 29) - 3.5;
            gray[j * size + i] = (acc / 16.0 + noise).round().clamp(0.0, 255.0) as u8;
        }
    }
    gray
}

/// etendue's Radon locator against calibration-rs's on one image: calibration-rs's chessboard
/// detection, with `radon_locator`, reports exactly the corners etendue's pass places and drops.
#[test]
fn the_radon_locator_matches_calibration_rs_s() {
    let size = 480;
    let gray = chessboard_image(size);
    let image = GrayImageView {
        width: size,
        height: size,
        data: &gray,
    };
    let CornerPass::Located { finder, locator } = CornerPass::new(Corners::RadonLocator).unwrap()
    else {
        panic!("a located pass");
    };
    let ours = locate(
        &detect_corners(&image, &finder),
        &detect_corners(&image, &locator),
        RadonLocator::DEFAULT_MAX_DISTANCE_PX,
    );

    let detector: DetectorSpec =
        serde_json::from_value(json!({ "chess_corners": Corners::RadonLocator.chess_corners() }))
            .unwrap();
    let view = vision_calibration_detect::GrayImageView::new(480, 480, &gray).unwrap();
    let detail =
        detect_target_detail(view, &TargetSpec::chessboard(6, 9, 0.02), Some(&detector)).unwrap();
    assert_eq!(detail.features.len(), 54, "{:?}", detail.outcome);

    let key = |p: [f64; 2]| [p[0].to_bits(), p[1].to_bits()];
    let placed: std::collections::HashSet<_> = ours
        .located
        .iter()
        .map(|c| key([f64::from(c.position.x), f64::from(c.position.y)]))
        .collect();
    for f in &detail.features {
        assert!(placed.contains(&key(f.image_xy)), "{:?}", f.image_xy);
    }
    let mut theirs: Vec<_> = detail
        .rejected
        .iter()
        .filter(|r| matches!(r.reason, PointRejection::Unlocated { .. }))
        .map(|r| key(r.image_xy))
        .collect();
    let mut dropped: Vec<_> = ours
        .unlocated
        .iter()
        .map(|c| key([f64::from(c.position.x), f64::from(c.position.y)]))
        .collect();
    theirs.sort_unstable();
    dropped.sort_unstable();
    assert_eq!(dropped, theirs);
    eprintln!(
        "radon locator: {} placed, {} dropped, {} on the board",
        ours.located.len(),
        ours.unlocated.len(),
        detail.features.len()
    );
}

/// `chess` is ChESS's centre of mass for a chessboard too, whose calibration-rs default is the
/// saddle point since 1.4.0: calibration-rs's detection with it reports etendue's ChESS corners,
/// and not the saddle point's.
#[test]
fn chess_is_the_centre_of_mass_on_a_chessboard() {
    let size = 480;
    let gray = chessboard_image(size);
    let image = GrayImageView {
        width: size,
        height: size,
        data: &gray,
    };
    let CornerPass::One(config) = CornerPass::new(Corners::Chess).unwrap() else {
        panic!("one pass");
    };
    let key = |p: [f64; 2]| [p[0].to_bits(), p[1].to_bits()];
    let ours: std::collections::HashSet<_> = detect_corners(&image, &config)
        .iter()
        .map(|c| key([f64::from(c.position.x), f64::from(c.position.y)]))
        .collect();
    let view = vision_calibration_detect::GrayImageView::new(480, 480, &gray).unwrap();
    let detect = |corners: Corners| {
        let detector: DetectorSpec =
            serde_json::from_value(json!({ "chess_corners": corners.chess_corners() })).unwrap();
        let detail =
            detect_target_detail(view, &TargetSpec::chessboard(6, 9, 0.02), Some(&detector))
                .unwrap();
        assert_eq!(detail.features.len(), 54, "{:?}", detail.outcome);
        detail.features
    };
    for f in detect(Corners::Chess) {
        assert!(ours.contains(&key(f.image_xy)), "{:?}", f.image_xy);
    }
    assert!(
        detect(Corners::SaddlePoint)
            .iter()
            .any(|f| !ours.contains(&key(f.image_xy))),
        "the saddle point moves no corner of this image"
    );
}
