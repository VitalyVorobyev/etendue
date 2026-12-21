//! The shell against a real `calib-light-server` (local only: it needs the server built from
//! calib-light): started on a free port, a ring-grid cell scored through `POST /api/cell/score`,
//! stopped. `ETENDUE_CALIB_LIGHT=<exe> cargo test -- --ignored live_`. `ETENDUE_SCORE_OUT=<file>`
//! keeps the server's answer (the studio's mapping of it is checked against such an answer), and
//! `ETENDUE_STATION_OUT=<dir>` the station files it scored.

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Server, Status, http, range, score, start};

#[test]
#[ignore = "needs calib-light-server: ETENDUE_CALIB_LIGHT=<exe> cargo test -- --ignored live_"]
fn live_a_started_server_scores_a_ring_grid_cell_and_stops() {
    let exe = PathBuf::from(std::env::var_os("ETENDUE_CALIB_LIGHT").expect("ETENDUE_CALIB_LIGHT"));
    let repo =
        dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap();
    let (range, _) = range::pinned(&repo)
        .unwrap()
        .expect("etendue.toml states a range");
    let server = Server::default();
    let status = tauri::async_runtime::block_on(start(Some(&exe), None, &server, Some(&range)));
    let Status::Running { url, version, .. } = status else {
        panic!("not running: {status:?}");
    };
    eprintln!("calib-light-server {version} at {url}");

    let ex = repo.join("examples/ringgrid_cover_ur5e");
    let dir = tempfile::tempdir().unwrap();
    let document = dir.path().join("photometric.json");
    let doc = json!({
        "sensor": {"pixel_pitch_m": 6.9e-6, "resolution": [720, 540], "well_depth_e": 33000.0,
                   "read_noise_e": 3.1, "qe_curve": [[400.0, 0.5], [450.0, 0.63]]},
        "wavelength_nm": 405.0, "lens_transmission": 0.9,
        "exposure": {"type": "fixed", "exposure_s": 0.02}, "bits": 8, "gain_dn_per_electron": 0.00776,
    });
    std::fs::write(&document, doc.to_string()).unwrap();
    let read = |f: &str| std::fs::read_to_string(ex.join(f)).unwrap();
    let mut scene: serde_json::Value = serde_json::from_str(&read("scene.json")).unwrap();
    with_optics(&mut scene["cameras"][0]);
    let request = score::ScoreRequest {
        scene,
        origin: Some(ex.join("scene.json")),
        scenario: serde_json::from_str(&read("scenario.json")).unwrap(),
        photometric: serde_json::from_value(json!({"document": document})).unwrap(),
    };
    // `ETENDUE_STATION_OUT=<dir>` keeps the station files (to post them by hand).
    let out = std::env::var_os("ETENDUE_STATION_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.path().join("station"));
    std::fs::create_dir_all(&out).unwrap();
    let files = score::station_files(&request, &out, Some(&repo)).unwrap();
    let answer = tauri::async_runtime::block_on(http::post_score(&url, &files.body())).unwrap();
    if let Some(path) = std::env::var_os("ETENDUE_SCORE_OUT") {
        std::fs::write(path, serde_json::to_string_pretty(&answer).unwrap()).unwrap();
    }
    let share = answer["score"]["expected_yield"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&share), "{share}");
    let views = answer["views"].as_array().unwrap();
    assert!(!views.is_empty());
    assert!(answer["outside_validated"].is_array() && answer["notes"].is_array());
    let found: f64 = views
        .iter()
        .map(|v| v["prediction"]["expected_found"].as_f64().unwrap())
        .sum();
    let whole = answer["score"]["whole"].as_f64().unwrap();
    assert!(
        (found / whole - share).abs() < 1e-9,
        "{found}/{whole} against {share}"
    );

    // A cell calib-light cannot read is refused with its reason.
    let refused = tauri::async_runtime::block_on(http::post_score(
        &url,
        &json!({"station": {"scene": "/nope/scene.json", "scenario": "/nope", "photometric": "/nope"}}),
    ));
    assert!(refused.unwrap_err().contains("refused the cell"));

    server.shutdown();
    assert!(!answers(&url), "{url} still answers");
}

/// The example's camera with physical optics (calib-light's predictor takes nothing else): a
/// 4.8 µm sensor behind an 11 mm f/4 lens focused at 0.5 m, its pinhole derived as a scene stores
/// it (about the example's own focal length).
fn with_optics(camera: &mut serde_json::Value) {
    camera["optics"] = json!({
        "sensor": {"pixel_pitch_m": 4.8e-6},
        "lens": {"focal_length_m": 0.011, "f_number": 4.0},
        "focus_distance_m": 0.5,
    });
    let spec: etendue_scene::CameraSpec = serde_json::from_value(camera.clone()).unwrap();
    let optics = spec.optics.as_ref().unwrap();
    let (params, _) = etendue_core::from_scene::derive(optics, &spec.params).unwrap();
    camera["params"] = serde_json::to_value(params).unwrap();
}

/// Whether anything listens at `url` (a plain TCP connect).
fn answers(url: &str) -> bool {
    std::net::TcpStream::connect(url.trim_start_matches("http://")).is_ok()
}
