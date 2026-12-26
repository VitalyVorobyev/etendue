//! A render made from a kept one (`render::Reuse`) against a fresh render, with Blender: the covered
//! ring grid over its ring light, with a panel light and an ambient light added. One render is
//! re-weighted to other powers and compared with two fresh renders at those powers, whose
//! difference is the render's own noise. The bars, set before the first run: the mean level within
//! [`LEVEL`], in the whole image and in each of its 8 × 8 blocks within that plus four times the
//! two fresh renders' own spread of block levels; the difference to a fresh render at most
//! [`NOISE`] of the fresh renders' own.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test remix -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};
use std::time::Instant;

use etendue_cli::load;
use etendue_cli::progress::Control;
use etendue_cli::render::{self, Blender, NeedsBlender, RenderOptions, RenderSummary, Reuse};
use etendue_scene::{LightShape, ScenarioSpec};
use etendue_synth::images::{LinearImage, read_exr_combined, read_exr_weighted};
use etendue_synth::job::{AMBIENT_GROUP, light_group};

const LEVEL: f64 = 0.005;
const NOISE: f64 = 1.5;
const BLOCKS: usize = 8;

/// The ring light's and the panel's power, W, and the ambient radiance.
type Light = [f64; 3];
const KEPT: Light = [4.0, 2.0, 0.3];
const NEW: Light = [7.0, 0.5, 0.1];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Render the cell lit by `light` into `out`.
fn run(
    out: &Path,
    light: Light,
    seed: u32,
    shift_m: f64,
    reuse: Option<Reuse>,
) -> anyhow::Result<RenderSummary> {
    let dir = root().join("examples/ringgrid_cover_ur5e");
    let mut loaded = load(&dir.join("scene.json"))?;
    let mut panel = loaded.scene.lights[0].clone();
    loaded.scene.lights[0].power_w = light[0];
    panel.id = "panel".into();
    panel.power_w = light[1];
    panel.shape = LightShape::Area { size_m: [0.2, 0.1] };
    panel.parent_se3_self.translation.vector.x += 0.3 + shift_m;
    loaded.scene.lights.push(panel);
    let mut scenario: ScenarioSpec =
        serde_json::from_str(&std::fs::read_to_string(dir.join("scenario.json"))?)?;
    // The first presentation of the board alone.
    scenario.steps.truncate(2);
    let baked = etendue_kinematics::bake(&loaded.scene, &scenario, &loaded.models)?;
    let blender = Blender::find(None, &[&root()])?;
    let quiet = |_: etendue_cli::progress::Progress| {};
    render::run(
        &loaded,
        &baked,
        &blender,
        &RenderOptions {
            output: out.to_owned(),
            samples: 64,
            seed,
            cpu: false,
            supersample: 1.0,
            exposure: 1.0,
            ambient: Some(light[2]),
            cameras: Vec::new(),
            sensor: None,
            photometric: None,
            laser_ambient: 0.1,
            enclosure_light: render::EnclosureLight::FinalGather,
            reuse,
        },
        &Control::new(&quiet, None),
    )
}

fn reuse(from: &Path, only: bool) -> Option<Reuse> {
    Some(Reuse {
        from: vec![from.to_owned()],
        only,
    })
}

/// The one EXR of a render's folder.
fn exr(dir: &Path) -> PathBuf {
    std::fs::read_dir(dir.join("exr/cam"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .next()
        .unwrap()
}

/// The mean of the image's green channel in each of [`BLOCKS`]² blocks.
fn blocks(image: &LinearImage) -> Vec<f64> {
    let (w, h) = (image.width as usize, image.height as usize);
    let mut sum = vec![(0.0, 0usize); BLOCKS * BLOCKS];
    for (i, px) in image.rgb.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = (i % w, i / w);
        let b = &mut sum[(y * BLOCKS / h) * BLOCKS + x * BLOCKS / w];
        b.0 += f64::from(px[1]);
        b.1 += 1;
    }
    sum.into_iter().map(|(s, n)| s / n as f64).collect()
}

fn mean(image: &LinearImage) -> f64 {
    let n = image.rgb.len() as f64;
    image.rgb.iter().map(|v| f64::from(*v)).sum::<f64>() / n
}

/// RMS difference of two images.
fn rms(a: &LinearImage, b: &LinearImage) -> f64 {
    let sum: f64 = a
        .rgb
        .iter()
        .zip(&b.rgb)
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    (sum / a.rgb.len() as f64).sqrt()
}

#[test]
#[ignore = "renders with Blender (local)"]
fn a_reweighted_render_is_a_fresh_one() {
    let dir = root().join("target/remix");
    let _ = std::fs::remove_dir_all(&dir);
    let folder = |name: &str| dir.join(name);
    let kept = folder("kept");
    let first = run(&kept, KEPT, 0, 0.0, Some(Reuse::default())).unwrap();
    assert!(!first.reused);

    // The groups sum to the image Blender wrote.
    let ones: Vec<_> = [light_group(0), light_group(1), AMBIENT_GROUP.to_owned()]
        .map(|g| (g, [1.0; 3]))
        .into();
    let whole = read_exr_combined(&exr(&kept)).unwrap();
    let parts = read_exr_weighted(&exr(&kept), &ones).unwrap();
    println!(
        "groups: rms {:.2e} of mean {:.4}",
        rms(&whole, &parts),
        mean(&whole)
    );
    assert!(rms(&whole, &parts) < 1e-5 * mean(&whole));

    let started = Instant::now();
    let mixed = run(&folder("mixed"), NEW, 0, 0.0, reuse(&kept, true)).unwrap();
    println!("re-weighted in {:.2} s", started.elapsed().as_secs_f64());
    assert!(mixed.reused);
    assert_eq!(mixed.images, 1);
    let weights: Vec<_> = ones
        .iter()
        .zip(NEW.iter().zip(KEPT))
        .map(|((g, _), (new, old))| (g.clone(), [(new / old) as f32; 3]))
        .collect();
    let mixed = read_exr_weighted(&exr(&folder("mixed")), &weights).unwrap();
    let started = Instant::now();
    run(&folder("fresh1"), NEW, 1, 0.0, None).unwrap();
    println!("rendered in {:.2} s", started.elapsed().as_secs_f64());
    run(&folder("fresh2"), NEW, 2, 0.0, None).unwrap();
    let [a, b] = ["fresh1", "fresh2"].map(|f| read_exr_combined(&exr(&folder(f))).unwrap());

    let level = 2.0 * mean(&mixed) / (mean(&a) + mean(&b)) - 1.0;
    let noise = rms(&mixed, &b) / rms(&a, &b);
    let (m, a_b, b_b) = (blocks(&mixed), blocks(&a), blocks(&b));
    let spread = {
        let d: f64 = a_b
            .iter()
            .zip(&b_b)
            .map(|(a, b)| (a / b - 1.0).powi(2))
            .sum();
        (d / a_b.len() as f64).sqrt()
    };
    let worst = (0..m.len())
        .map(|i| (2.0 * m[i] / (a_b[i] + b_b[i]) - 1.0).abs())
        .fold(0.0, f64::max);
    println!(
        "level {:+.3} %, worst block {:.3} % (fresh spread {:.3} %), noise {noise:.3} of a fresh render's",
        100.0 * level,
        100.0 * worst,
        100.0 * spread
    );
    assert!(level.abs() <= LEVEL);
    assert!(worst <= LEVEL + 4.0 * spread);
    assert!(noise <= NOISE);

    // A light that moved is rendered, and is not made up.
    let moved = run(&folder("moved"), NEW, 0, 0.05, reuse(&kept, true)).unwrap_err();
    assert!(moved.downcast_ref::<NeedsBlender>().is_some(), "{moved}");
}
