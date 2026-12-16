//! The mirror-footprint criterion against a rendered dataset (a characterisation, no gate): where
//! `etendue_synth::glare` predicts the light table's mirror image in the cover, and the contrast
//! it leaves, against the rendered images' own contrast.
//!
//! ```bash
//! ETENDUE_GLARE_DATASET=<dir of `etendue gt` + `etendue render --photometric`> \
//!   cargo test --release -p etendue-cli --test glare_render -- --ignored --nocapture
//! ```
//!
//! The dataset must be an eye-to-hand rig over a planar target under an annulus or area light
//! (`gt.json`'s cameras, rig and captures; `job.json`'s lights and their poses). Each image is cut
//! into the criterion's grid cells; a cell's measured contrast is its 95th over its 5th percentile
//! (less `ETENDUE_GLARE_BLACK`, the black level in DN, 2 by default). A percentile contrast reads
//! low where the blur mixes ink into the paper's percentile and paper into the ink's, so the
//! cells the criterion calls unveiled give the method's own contrast `c₀`. A veil adds the same
//! radiance to both percentiles: with the paper's percentile at the white's level and the
//! criterion's veil share `v` (`r = v/(1 − v)` of the white), the method should read
//! `(1 + r)/(1/c₀ + r)` in a veiled cell.

use std::path::{Path, PathBuf};

use etendue_core::radiometry::mirror::{Options, View, evaluate};
use etendue_scene::{LightSpec, TargetGeometry};
use etendue_synth::glare::{emitter, pattern, print};
use etendue_synth::images::read_png_raw;
use nalgebra::{Isometry3, Matrix3, Rotation3, Translation3, UnitQuaternion};
use serde_json::Value;
use vision_calibration_core::CameraParams;

fn json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn iso(v: &Value) -> Isometry3<f64> {
    serde_json::from_value(v.clone()).unwrap()
}

/// A row-major 4 × 4 matrix (the job's poses).
fn from_matrix(m: &[Value]) -> Isometry3<f64> {
    let a: Vec<f64> = m.iter().map(|x| x.as_f64().unwrap()).collect();
    let r = Matrix3::new(a[0], a[1], a[2], a[4], a[5], a[6], a[8], a[9], a[10]);
    Isometry3::from_parts(
        Translation3::new(a[3], a[7], a[11]),
        UnitQuaternion::from_rotation_matrix(&Rotation3::from_matrix_unchecked(r)),
    )
}

fn percentile(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    percentile(&mut v, 0.5)
}

#[test]
#[ignore = "a characterisation on a local rendered dataset"]
fn glare_against_a_render() {
    let dir = PathBuf::from(std::env::var("ETENDUE_GLARE_DATASET").expect("ETENDUE_GLARE_DATASET"));
    let black: f64 = std::env::var("ETENDUE_GLARE_BLACK").map_or(2.0, |s| s.parse().unwrap());
    let (gt, job) = (json(&dir.join("gt.json")), json(&dir.join("job.json")));
    let world_se3_rig = iso(&gt["handeye"]["rig_se3_base"]).inverse();
    let geometry: TargetGeometry =
        serde_json::from_value(gt["target"]["geometry"].clone()).unwrap();
    let mut surface: serde_json::Map<String, Value> = serde_json::Map::new();
    let s = &job["targets"][0]["surface"];
    surface.insert("white_reflectance".into(), s["white_reflectance"].clone());
    surface.insert("black_reflectance".into(), s["black_reflectance"].clone());
    let c = &s["cover"];
    surface.insert(
        "cover".into(),
        serde_json::json!({"thickness_m": c["thickness_m"], "refractive_index": c["ior"], "finish": {"type": "clear"}}),
    );
    let surface = serde_json::from_value(Value::Object(surface)).unwrap();
    let print = print(Some(&surface));
    let light = &job["lights"][0];
    let spec: LightSpec = serde_json::from_value(serde_json::json!({
        "id": light["id"], "parent": "world",
        "parent_se3_self": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
        "power_w": light["power_w"], "color": light["color"], "shape": light["shape"],
    }))
    .unwrap();
    let options = Options {
        grid_cols: 48,
        keep_grid: true,
        ..Options::default()
    };
    // Per cell group: (predicted, measured) contrasts.
    let (mut clear, mut veiled) = (Vec::new(), Vec::new());
    let mut unveiled_model = f64::NAN;
    for shot in job["shots"].as_array().unwrap() {
        let capture = shot["capture"].as_str().unwrap();
        let Some(cap) = gt["captures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == capture)
        else {
            continue;
        };
        let world_se3_light = from_matrix(
            shot["poses"][light["frame"].as_str().unwrap()]
                .as_array()
                .unwrap(),
        );
        let emitter = emitter(&spec, world_se3_light).unwrap();
        let pattern = pattern(&geometry, iso(&cap["world_se3_target"])).unwrap();
        for camera in gt["cameras"].as_array().unwrap() {
            let id = camera["id"].as_str().unwrap();
            let png = dir.join("images").join(id).join(format!("{capture}.png"));
            if !png.is_file() {
                continue;
            }
            let params: CameraParams = serde_json::from_value(camera["params"].clone()).unwrap();
            let model = params.build().unwrap();
            let res = [
                camera["resolution"][0].as_u64().unwrap() as u32,
                camera["resolution"][1].as_u64().unwrap() as u32,
            ];
            let view = View {
                model: &model,
                resolution: res,
                world_se3_camera: world_se3_rig * iso(&camera["cam_se3_rig"]).inverse(),
            };
            let g = evaluate(&view, &pattern, &print, &emitter, &options);
            unveiled_model = g.contrast_unveiled;
            let Some(grid) = &g.grid else { continue };
            let image = read_png_raw(&png).unwrap();
            let (cols, rows) = (grid.cols as usize, grid.rows as usize);
            for j in 1..rows - 1 {
                for i in 1..cols - 1 {
                    // Interior cells only: the cell and its neighbours all see the pattern.
                    let around = (j - 1..=j + 1)
                        .all(|b| (i - 1..=i + 1).all(|a| grid.veil[b * cols + a] != 255));
                    if !around {
                        continue;
                    }
                    let v = f64::from(grid.veil[j * cols + i]) / 254.0;
                    let predicted = 1.0 / ((1.0 - v) / g.contrast_unveiled + v);
                    let (x0, x1) = (i * res[0] as usize / cols, (i + 1) * res[0] as usize / cols);
                    let (y0, y1) = (j * res[1] as usize / rows, (j + 1) * res[1] as usize / rows);
                    let mut dn: Vec<f64> = (y0..y1)
                        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                        .map(|(x, y)| f64::from(image.dn[y * image.width as usize + x]) - black)
                        .collect();
                    let (lo, hi) = (percentile(&mut dn, 0.05), percentile(&mut dn, 0.95));
                    if lo <= 0.5 || hi >= 250.0 {
                        continue;
                    }
                    let measured = hi / lo;
                    if v == 0.0 {
                        clear.push((predicted, measured));
                    } else if v > 0.2 {
                        veiled.push((predicted, measured));
                    }
                }
            }
        }
    }
    let c0 = median(clear.iter().map(|c| c.1).collect());
    println!(
        "unveiled cells: {} — measured contrast median {c0:.2} (the model's print: {unveiled_model:.2})",
        clear.len()
    );
    for (lo, hi) in [(0.2, 0.4), (0.4, 0.6), (0.6, 0.8), (0.8, 1.0)] {
        // Bins of the veil's share v, by the predicted contrast they map to.
        let c = |v: f64| 1.0 / ((1.0 - v) / unveiled_model + v);
        let bin: Vec<&(f64, f64)> = veiled
            .iter()
            .filter(|p| p.0 <= c(lo) && p.0 > c(hi))
            .collect();
        if bin.is_empty() {
            continue;
        }
        let p = median(bin.iter().map(|p| p.0).collect());
        let m = median(bin.iter().map(|p| p.1).collect());
        // The veil share back from the predicted contrast, then as the method reads it.
        let read = median(
            bin.iter()
                .map(|p| {
                    let v = (1.0 / p.0 - 1.0 / unveiled_model) / (1.0 - 1.0 / unveiled_model);
                    let r = v / (1.0 - v);
                    (1.0 + r) / (1.0 / c0 + r)
                })
                .collect(),
        );
        println!(
            "veil share {lo:.1}–{hi:.1}: {:>6} cells, contrast predicted {p:.2}, as the method reads it {read:.2}, measured {m:.2}",
            bin.len()
        );
    }
    assert!(!clear.is_empty() && !veiled.is_empty());
}
