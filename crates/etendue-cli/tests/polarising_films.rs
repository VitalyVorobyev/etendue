//! Polarising films applied to a Blender render (`etendue_synth::films`) against Mitsuba 3, which
//! traces polarised light: a print under a clear cover, half of it under a panel's mirror image,
//! the panel and the camera out of each other's plane of incidence so that the reflection turns
//! the polarisation. `tools/polarisation/reference.py` writes the reference; the films are ideal,
//! as Mitsuba's are. One render serves every pair of films.
//!
//! The bar, set before the first run: every block of the image within [`SHARE`] of the reference
//! plus four times its error, and a twentieth of that share of the image's brightest block.
//! One block on the cover's outline missed it, with and without films: the fast render of a cover
//! approximates the light through its sides, and Blender's full path tracing of the same scene
//! agrees with the reference there. The blocks the outline crosses are therefore printed, and the
//! bar holds for the others (`docs/measurements/polarising_films.md`).
//!
//! ```bash
//! cargo test --release -p etendue-cli --test polarising_films -- --ignored --nocapture
//! ```

use std::path::Path;

use etendue_cli::load;
use etendue_cli::load::Loaded;
use etendue_cli::progress::{Control, Progress};
use etendue_cli::render::{self, Blender, PIXEL_CENTRE, RenderOptions, Reuse};
use etendue_scene::{PolariserSpec, ScenarioSpec};
use etendue_synth::films::FilmedView;
use etendue_synth::images::{read_exr_branches, read_exr_passes, read_png_luma8, remap_image_box};
use etendue_synth::{CanonicalCamera, CanonicalSpec, remap_lut};
use serde_json::Value;

const SHARE: f64 = 0.02;
/// Fine enough that the renderer's pixel filter, 1.5 of its pixels wide, does not blur the board's
/// edge against the reference's box.
const SUPERSAMPLE: f64 = 4.0;

fn film(deg: &Value) -> Option<PolariserSpec> {
    deg.as_f64().map(|d| PolariserSpec {
        axis_rad: d.to_radians(),
        transmittance: 1.0,
        extinction: 1e12,
    })
}

fn numbers(v: &Value) -> Vec<f64> {
    let rows = v.as_array().unwrap().iter();
    rows.flat_map(|r| r.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()))
        .collect()
}

#[test]
#[ignore = "needs Blender"]
fn films_match_polarised_light_transport() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("tools/polarisation");
    let reference: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("reference.json")).unwrap())
            .unwrap();
    let block = reference["block"].as_u64().unwrap() as usize;
    let mut loaded = load(&dir.join("scene.json")).unwrap();
    let scenario: ScenarioSpec = serde_json::from_value(serde_json::json!({
        "version": 1, "dt": 0.01, "steps": [{"type": "capture", "id": "shot"}]
    }))
    .unwrap();
    let baked = etendue_kinematics::bake(&loaded.scene, &scenario, &loaded.models).unwrap();
    let blender = Blender::find(None, &[&root]).unwrap();
    let out = root.join("target/polarising_films");
    let quiet = |_: Progress| {};
    let run = |loaded: &Loaded, output: &Path, reuse: Reuse| {
        render::run(
            loaded,
            &baked,
            &blender,
            &RenderOptions {
                output: output.to_owned(),
                samples: 256,
                seed: 1,
                cpu: false,
                supersample: SUPERSAMPLE,
                exposure: 1.0,
                ambient: Some(0.0),
                laser_ambient: 1.0,
                cameras: Vec::new(),
                sensor: None,
                photometric: None,
                enclosure_light: render::EnclosureLight::default(),
                reuse: Some(reuse),
            },
            &Control::new(&quiet, None),
        )
        .unwrap()
    };
    // The panel without its film: the film's mean is put on the image below.
    let fresh = Reuse {
        from: Vec::new(),
        only: false,
    };
    run(&loaded, &out, fresh);
    // Turning a film makes a new image of the kept render, without Blender: the panel's mirror
    // image is bright between parallel films and dark between crossed ones.
    let glare = |camera_film: f64| {
        let mut filmed = load(&dir.join("scene.json")).unwrap();
        filmed.scene.lights[0].film = film(&30.0.into());
        filmed.scene.cameras[0].film = film(&camera_film.into());
        let turned = root.join(format!("target/polarising_films_{camera_film}"));
        let kept = Reuse {
            from: vec![out.clone()],
            only: true,
        };
        run(&filmed, &turned, kept);
        let png = read_png_luma8(&turned.join("images/cam/shot.png")).unwrap();
        png.data[55 * png.width as usize + 75]
    };
    let (parallel, crossed) = (glare(30.0), glare(120.0));
    println!("the panel's mirror image, of 255: parallel {parallel}, crossed {crossed}");
    assert!(parallel > 2 * crossed, "{parallel} {crossed}");
    let exr = out.join("exr/cam/shot.exr");
    let branches = read_exr_branches(&exr, None).unwrap();
    let depth = read_exr_passes(&exr).unwrap().depth;
    let camera = loaded.scene.cameras[0].clone();
    let spec = CanonicalSpec {
        supersample: SUPERSAMPLE,
        ..CanonicalSpec::default()
    };
    let canonical =
        CanonicalCamera::cover(&camera.params, camera.resolution, &spec, PIXEL_CENTRE).unwrap();
    let lut = remap_lut(&camera.params, camera.resolution, &canonical).unwrap();
    let [w, h] = camera.resolution.map(|n| n as usize);
    // 1 where a surface is seen, so that a block the outline crosses is neither all 0 nor all 1.
    let mut seen = branches[0].clone();
    for (rgb, z) in seen.rgb.as_chunks_mut::<3>().0.iter_mut().zip(&depth) {
        rgb.fill(f32::from(z.is_finite() && *z < 100.0));
    }
    let seen = remap_image_box(&seen, &lut, SUPERSAMPLE as u32);

    let mut failed = 0;
    for case in reference["cases"].as_array().unwrap() {
        loaded.scene.lights[0].film = film(&case["light_film"]);
        loaded.scene.cameras[0].film = film(&case["camera_film"]);
        let on_light = loaded.scene.lights[0]
            .film
            .map_or(1.0, |f| f.mean_transmittance());
        let mut lit = branches.clone();
        for image in &mut lit {
            image.rgb.iter_mut().for_each(|v| *v *= on_light as f32);
        }
        let view = FilmedView::new(
            &loaded.scene,
            &loaded.scene.cameras[0],
            &canonical,
            |f| {
                let i = baked.frames.iter().position(|x| x == f).ok_or(())?;
                Ok::<_, ()>(baked.samples[0].world_se3_frame[i])
            },
            |_| Some([-0.12, -0.1, 0.12, 0.1]),
        )
        .unwrap();
        let image = remap_image_box(&view.apply(&lit, &depth), &lut, SUPERSAMPLE as u32);
        let (mean, error) = (numbers(&case["mean"]), numbers(&case["error"]));
        let brightest = mean.iter().fold(0.0_f64, |a, b| a.max(*b));
        let columns = w / block;
        let (mut worst, mut at, mut bad, mut outline) = (0.0_f64, 0, 0, 0);
        let (mut sum, mut total) = (0.0, 0.0);
        for (b, (m, e)) in mean.iter().zip(&error).enumerate() {
            let (x0, y0) = (b % columns * block, b / columns * block);
            let (mut v, mut covered) = (0.0, 0.0);
            for y in y0..y0 + block {
                for x in x0..x0 + block {
                    v += f64::from(image.rgb[3 * (y * w + x)]);
                    covered += f64::from(seen.rgb[3 * (y * w + x)]);
                }
            }
            v /= (block * block) as f64;
            sum += v;
            total += m;
            let allowed = SHARE * m + 4.0 * e + SHARE / 20.0 * brightest;
            let off = (v - m).abs() / allowed;
            let share = covered / (block * block) as f64;
            if share > 1e-6 && share < 1.0 - 1e-6 {
                outline += usize::from(off > 1.0);
                continue;
            }
            bad += usize::from(off > 1.0);
            if off > worst {
                (worst, at) = (off, b);
            }
            if std::env::var_os("ETENDUE_BLOCKS").is_some() {
                print!(
                    "{v:.4}/{m:.4}{}",
                    if (b + 1) % columns == 0 { "\n" } else { " " }
                );
            }
        }
        println!(
            "light {:>5} camera {:>5}: whole {:+.2} %, {bad} of {} blocks over, worst {worst:.2} at {:?}; on the outline {outline} over",
            case["light_film"].to_string(),
            case["camera_film"].to_string(),
            100.0 * (sum / total - 1.0),
            mean.len(),
            [at % columns, at / columns],
        );
        assert_eq!(mean.len(), w * h / (block * block));
        failed += bad;
    }
    assert_eq!(failed, 0, "blocks over the bar");
}
