//! P25b: the production blur's time per image at the replay's resolution (720×540), not a gate
//! (target 0.3–1 s). A 12 mm f/2.8 lens on 5 µm pixels, the sensor tilted 5°, a plane 0.55 m away
//! turned 20°, focused before it so its σ spans about 1–4 px; the field and the operator at
//! supersampling 1, 2 and 4, each the median of three runs, on every core.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_time -- --ignored --nocapture
//! ```

use std::f64::consts::PI;
use std::time::Instant;

use etendue_core::optics::{Lens, PhysicalCamera};
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface};
use etendue_synth::images::LinearImage;
use nalgebra::{Isometry3, Rotation3, Translation3, UnitQuaternion, Vector3};
use serde_json::json;
use vision_calibration_core::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};

const SIZE: [u32; 2] = [720, 540];

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore = "timing, release build"]
fn blur_time_per_image() {
    let as_built = CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 1.0,
            fy: 1.0,
            cx: f64::from(SIZE[0] - 1) / 2.0,
            cy: f64::from(SIZE[1] - 1) / 2.0,
        },
    );
    let camera = PhysicalCamera::new(
        Lens::new(0.012, 2.8),
        5e-6,
        0.45,
        [5f64.to_radians(), 0.0],
        &as_built,
    )
    .unwrap();
    let r = Rotation3::from_axis_angle(&Vector3::y_axis(), 0.35)
        * Rotation3::from_axis_angle(&Vector3::x_axis(), PI);
    let plane = Isometry3::from_parts(
        Translation3::new(0.0, 0.0, 0.55),
        UnitQuaternion::from_rotation_matrix(&r),
    );
    let blur =
        BlurCamera::new(camera.optics().clone(), camera.pinhole(), SIZE[0], SIZE[1]).unwrap();
    let surface = BlurSurface {
        camera_se3_surface: plane,
        half_size_m: [10.0, 10.0],
    };
    let mut field_s = Vec::new();
    let mut field = None;
    for _ in 0..3 {
        let t = Instant::now();
        field = Some(blur.field(&[surface], None).unwrap().0);
        field_s.push(t.elapsed().as_secs_f64());
    }
    let field = field.unwrap();
    let sigma = field.sigma_px();
    let (lo, hi) = sigma
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), s| (a.min(*s), b.max(*s)));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    for scale in [1u32, 2, 4] {
        let (w, h) = (SIZE[0] * scale, SIZE[1] * scale);
        let mut image = LinearImage::black(w, h);
        for (k, v) in image.rgb.iter_mut().enumerate() {
            let p = k / 3;
            *v = if ((p % w as usize) / 8 + (p / w as usize) / 8).is_multiple_of(2) {
                0.8
            } else {
                0.03
            };
        }
        let op = BlurOperator::new(0.3);
        let mut times = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            op.apply_supersampled(&image, &field, scale).unwrap();
            times.push(t.elapsed().as_secs_f64());
        }
        println!(
            "G25 time {}",
            json!({
                "size": SIZE, "scale": scale, "threads": threads,
                "sigma_px": [lo, hi], "field_s": median(field_s.clone()),
                "operator_s": median(times),
            })
        );
    }
}
