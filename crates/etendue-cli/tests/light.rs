//! The predicted light of a public cell against calib-light's own answer for it, view by view
//! (`docs/measurements/etendue_light.md`; its private reference cells are compared by hand).

use std::path::Path;

use etendue_light::{Request, score, suggest};
use etendue_scene::CameraSpec;
use nalgebra::{Point3, Vector3};
use serde_json::{Value, json};

/// calib-light's (0.3.1, revision cd2021c, `cell markers`) expected markers found, by capture.
const CALIB_LIGHT: [f64; 9] = [
    82.812084109296,
    82.0704456419652,
    82.0626980206092,
    82.07044564196508,
    82.06269797556439,
    81.0081240691057,
    81.01288453029328,
    81.01288448101525,
    81.00812400960336,
];

/// The covered ring grid's example, its camera with a lens: a 4.8 µm sensor behind an 11 mm f/4
/// lens focused at 0.5 m.
fn station(name: &str) -> etendue_light::Station {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = repo.join("examples/ringgrid_cover_ur5e");
    let mut scene: Value =
        serde_json::from_str(&std::fs::read_to_string(example.join("scene.json")).unwrap())
            .unwrap();
    let camera = &mut scene["cameras"][0];
    let optics = json!({
        "sensor": {"pixel_pitch_m": 4.8e-6},
        "lens": {"focal_length_m": 0.011, "f_number": 4.0},
        "focus_distance_m": 0.5,
    });
    camera["optics"] = optics.clone();
    let spec: CameraSpec = serde_json::from_value(camera.clone()).unwrap();
    let (params, _) =
        etendue_core::from_scene::derive(spec.optics.as_ref().unwrap(), &spec.params).unwrap();
    camera["params"] = serde_json::to_value(params).unwrap();
    for robot in scene["robots"].as_array_mut().unwrap() {
        let manifest = example.join(robot["manifest"].as_str().unwrap());
        robot["manifest"] = json!(manifest);
    }
    let dir = std::env::temp_dir().join(format!("etendue-light-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.json");
    std::fs::write(&path, scene.to_string()).unwrap();
    let loaded = etendue_cli::load(&path).unwrap();
    let baked = etendue_cli::bake_file(
        &loaded,
        &example.join("scenario.json"),
        etendue_kinematics::BakeOptions::default(),
    )
    .unwrap();
    let photometric = serde_json::from_value(json!({
        "sensor": {"pixel_pitch_m": 4.8e-6, "resolution": [1280, 1024], "well_depth_e": 20000.0,
                   "read_noise_e": 3.1, "qe_curve": [[400.0, 0.5], [450.0, 0.63]]},
        "wavelength_nm": 405.0, "lens_transmission": 0.9,
        "exposure": {"type": "fixed", "exposure_s": 0.02}, "bits": 8,
        "gain_dn_per_electron": 0.01275,
        "blur": {"cam": {"optics": optics}},
    }))
    .unwrap();
    let station = etendue_cli::light::station(&loaded, &baked, &photometric).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    station
}

#[test]
fn a_public_cell_scores_as_calib_light_scored_it() {
    let score = score(&station("score")).unwrap();
    assert_eq!(score.whole, 9 * 85);
    assert_eq!(score.captures.len(), CALIB_LIGHT.len());
    for (got, expected) in score.captures.iter().zip(CALIB_LIGHT) {
        assert!(
            (got.found - expected).abs() < 1e-5,
            "{}: {} against {expected}",
            got.id,
            got.found
        );
    }
}

/// The map's light is what the photometric sensor's own light model puts on the target.
#[test]
fn the_light_map_is_the_lights_irradiance_on_the_print() {
    let station = station("map");
    let score = score(&station).unwrap();
    assert_eq!(score.light_maps.len(), 9);
    let map = &score.light_maps[0];
    assert_eq!(map.irradiance.len(), map.size[0] * map.size[1]);
    // The corners of the print, centred on the target's frame: the map's rows run down it, from +Y to −Y.
    let light = &station.cell().lights[0].emitter;
    let pose = station.captures[0].world_se3_target;
    let normal = light.world_se3_light.rotation.inverse() * (pose.rotation * Vector3::z());
    let [nx, ny] = map.size;
    let ambient = std::f64::consts::PI * station.cell().ambient;
    for (i, j) in [(0, 0), (nx - 1, 0), (0, ny - 1), (nx - 1, ny - 1)] {
        let off = |n: usize, m: usize, e: f64| ((n as f64 + 0.5) / m as f64 - 0.5) * e;
        let p = pose
            * Point3::new(
                off(i, nx, map.extent_m[0]),
                -off(j, ny, map.extent_m[1]),
                0.0,
            );
        let p = light.world_se3_light.inverse_transform_point(&p);
        let expected = light.shape.irradiance(light.radiance, &p, &normal) + ambient;
        let got = map.irradiance[j * nx + i];
        assert!(
            (got / expected - 1.0).abs() < 1e-9,
            "{got} against {expected}"
        );
    }
}

#[test]
fn a_short_search_repeats_itself_and_keeps_the_rig_clear() {
    let station = station("search");
    let request = Request {
        samples: 12,
        refine: 12,
        max_lights: 1,
        suggestions: 1,
        ..Request::default()
    };
    let run = || suggest(&station, &request, &|_| {}, &|| false).unwrap();
    let (a, b) = (run(), run());
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
    assert!(!a.suggestions.is_empty());
    let rig = station.captures[0].world_se3_cameras[0];
    for l in a.suggestions.iter().flat_map(|s| &s.lights) {
        let at = rig.inverse_transform_point(&l.parent_se3_self.translation.vector.into());
        // A ring table is about the axis; what it leaves free is its inner radius.
        let free = match l.shape {
            etendue_scene::LightShape::Annulus { inner_radius_m, .. } => inner_radius_m,
            _ => at.x.hypot(at.y),
        };
        assert!(free >= 0.15 - 1e-6, "{free}");
    }
}
