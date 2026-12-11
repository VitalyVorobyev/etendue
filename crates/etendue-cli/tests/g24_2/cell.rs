//! G24.2's cell: two cameras with the examples' IMX174 + LM25HC optics (f/4, focused at 0.5 m),
//! one untilted and one with the Scheimpflug tilt of `examples/laser_scheimpflug_ur5e`, 1 m above
//! the floor and looking straight up, so that each sees only the world background: a uniform
//! radiance, `--ambient`. No robot, no target, one capture. `bin > 1` bins the sensor (pitch ×
//! `bin`, resolution ÷ `bin`: the same field), for tests that run without Blender.

use std::path::{Path, PathBuf};

use etendue_core::from_scene::derive;
use etendue_scene::OpticsSpec;
use serde_json::{Value, json};
use vision_calibration_core::CameraParams;

/// The cameras' ids and sensor tilts.
pub const CAMERAS: [(&str, [f64; 2]); 2] = [("cam", [0.0, 0.0]), ("cam_tilted", [0.05, -0.01])];

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn camera(id: &str, tilt: [f64; 2], bin: u32) -> Value {
    let text = std::fs::read_to_string(root().join("examples/library/cameras/imx174_lm25hc.json"))
        .unwrap();
    let item: Value = serde_json::from_str(&text).unwrap();
    let cam = &item["camera"];
    let mut optics: OpticsSpec = serde_json::from_value(cam["optics"].clone()).unwrap();
    optics.tilt_rad = tilt;
    optics.sensor.pixel_pitch_m *= f64::from(bin);
    let mut params: CameraParams = serde_json::from_value(cam["params"].clone()).unwrap();
    params.intrinsics.cx /= f64::from(bin);
    params.intrinsics.cy /= f64::from(bin);
    let (params, _) = derive(&optics, &params).unwrap();
    let [w, h]: [u32; 2] = serde_json::from_value(cam["resolution"].clone()).unwrap();
    json!({
        "id": id,
        "parent": "world",
        "parent_se3_self": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 1.0]},
        "params": params,
        "resolution": [w / bin, h / bin],
        "optics": optics,
    })
}

/// Write the cell's `scene.json`, `scenario.json` and a photometric document holding `exposure`
/// into `dir`; return their paths. The document names the library's IMX174 file, or holds it
/// binned.
pub fn write(dir: &Path, exposure: Value, bin: u32) -> [PathBuf; 3] {
    std::fs::create_dir_all(dir).unwrap();
    let scene = json!({
        "version": 1,
        "description": "G24.2: cameras that see only the world background",
        "cameras": CAMERAS.iter().map(|(id, tilt)| camera(id, *tilt, bin)).collect::<Vec<_>>(),
    });
    let scenario = json!({"version": 1, "dt": 0.01, "steps": [{"type": "capture"}]});
    let file = root().join("examples/library/sensors/imx174.json");
    let sensor = if bin == 1 {
        json!(file)
    } else {
        let item: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let mut part = item["sensor"].clone();
        part["pixel_pitch_m"] = json!(part["pixel_pitch_m"].as_f64().unwrap() * f64::from(bin));
        part
    };
    let photometric = json!({
        "sensor": sensor,
        "wavelength_nm": 550,
        "lens_transmission": 0.9,
        "exposure": exposure,
        "black_level_dn": 64,
        "seed": 24,
    });
    let paths = ["scene.json", "scenario.json", "photometric.json"].map(|f| dir.join(f));
    for (path, doc) in paths.iter().zip([scene, scenario, photometric]) {
        std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    }
    paths
}
