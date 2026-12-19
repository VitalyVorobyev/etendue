use super::*;
use serde_json::json;
use std::collections::BTreeMap;

fn sourced(value: serde_json::Value, provenance: &str) -> serde_json::Value {
    json!({"value": value, "provenance": provenance})
}

fn camera(id: &str, f_number: f64) -> serde_json::Value {
    json!({
        "id": id, "width_px": 720, "height_px": 540,
        "pixel_pitch_um": sourced(json!(6.9), "datasheet"),
        "f_number": sourced(json!(f_number), "assumed"),
        "lens_transmission": sourced(json!({"points": [[400.0, 0.85], [525.0, 0.9]]}), "assumed"),
        "qe": sourced(json!({"points": [[400.0, 0.5], [405.0, 0.52], [450.0, 0.63]]}), "datasheet"),
        "full_well_e": sourced(json!(33000.0), "datasheet"),
        "read_noise_e": sourced(json!(3.1), "datasheet"),
        "dark_current_e_s": {"value": 2.0},
        "bit_depth": 12,
        "gain_dn_per_e": sourced(json!(0.124), "assumed"),
        "black_level_dn": 32.0,
        "something_new": true
    })
}

fn document() -> serde_json::Value {
    json!({
        "version": 1,
        "station": {
            "id": "table_soft", "wavelength_nm": 405.0, "drive": 1.0,
            "emitters": [{"kind": "revolved", "id": "table", "start_rz_m": [0.09, 0.0],
                "end_rz_m": [0.35, 0.0], "radiance_w_m2_sr": 9.870894391223953,
                "edge_taper_m": [0.1, 0.1], "optical_efficiency": 0.5}]
        },
        "power": {"emitted_flux_w": 6.85849631993238},
        "rigs": [{"id": "rig6", "rig": {"cameras": [camera("cam_0", 4.0), camera("cam_1", 4.0)]}}],
        "exposures": [
            {"rig": "rig6", "frame": "target", "exposure_ms": 20.0, "gain": 1.0},
            {"rig": "rig6", "frame": "laser", "exposure_ms": 0.09, "gain": 4.0}
        ],
        "pose_levels": [{
            "pose_id": "z140", "rig": "rig6", "camera": "cam_0", "exposure_ms": 20.0,
            "station_se3_target": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.14]},
            "probes": [{"target_xy_m": [-0.03, 0.05],
                "radiance": {"irradiance_w_m2": 11.2, "white": 0.31, "black": 0.03, "specular": 0.4},
                "white_e": 9118.0, "black_e": 1019.0, "specular_e": 11674.0}]
        }],
        "assumptions": ["f/4 lenses"]
    })
}

fn parse(v: serde_json::Value) -> StationDocument {
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_soft_table_is_an_annulus_with_its_taper_and_power() {
    let doc = parse(document());
    let lights = lights(&doc).unwrap();
    assert_eq!(lights.len(), 1);
    let LightShape::Annulus {
        inner_radius_m,
        outer_radius_m,
        edge_taper,
    } = lights[0].shape
    else {
        panic!("an annulus");
    };
    assert_eq!([inner_radius_m, outer_radius_m], [0.09, 0.35]);
    assert_eq!(
        edge_taper,
        Some(AnnulusTaper {
            inner_width_m: 0.1,
            outer_width_m: 0.1
        })
    );
    // calib-light's own total (a 1 mm midpoint rule).
    assert!((lights[0].power_w / doc.power.emitted_flux_w - 1.0).abs() < 1e-5);
    // A hard-edged table has no taper, and a drive scales the power.
    let mut hard = document();
    hard["station"]["emitters"][0]["edge_taper_m"] = json!([0.0, 0.0]);
    hard["station"]["drive"] = json!(0.5);
    let l = &super::lights(&parse(hard)).unwrap()[0];
    assert!(matches!(
        l.shape,
        LightShape::Annulus {
            edge_taper: None,
            ..
        }
    ));
    let uniform =
        std::f64::consts::PI.powi(2) * 9.870894391223953 * (0.35f64.powi(2) - 0.09f64.powi(2));
    assert!((l.power_w / (0.5 * uniform) - 1.0).abs() < 1e-14);
}

#[test]
fn what_is_not_a_flat_table_is_refused() {
    let mut wall = document();
    wall["station"]["emitters"][0]["end_rz_m"] = json!([0.35, 0.1]);
    assert!(lights(&parse(wall)).is_err());
    let mut leds = document();
    leds["station"]["emitters"] = json!([{"kind": "led_ring", "id": "ring", "count": 24}]);
    assert!(lights(&parse(leds)).is_err());
    let mut films = document();
    films["station"]["polarizers"] = json!({"emitter": "wire_grid"});
    assert!(lights(&parse(films)).is_err());
}

#[test]
fn the_photometric_document_is_the_designs_sensor_and_exposures() {
    let doc = parse(document());
    let RigPhotometric {
        document: p,
        f_number,
        provenance,
    } = photometric(&doc, "rig6").unwrap();
    assert_eq!(f_number, 4.0);
    let SensorSource::Part(sensor) = &p.sensor else {
        panic!("an inline sensor");
    };
    assert_eq!(sensor.resolution, [720, 540]);
    assert!((sensor.pixel_pitch_m - 6.9e-6).abs() < 1e-18);
    assert_eq!(sensor.well_depth_e, Some(33000.0));
    assert_eq!(p.wavelength_nm, 405.0);
    // 0.85 at 400 nm to 0.9 at 525 nm.
    assert!((p.lens_transmission - 0.852).abs() < 1e-12);
    assert_eq!(p.exposure, Exposure::Fixed { exposure_s: 0.02 });
    let laser = p.laser_frame.unwrap();
    assert!((laser.exposure_s - 9e-5).abs() < 1e-18);
    assert_eq!(laser.gain, 4.0);
    assert_eq!((p.bits, p.black_level_dn), (Some(12), 32.0));
    assert!(provenance.contains(&("f_number".into(), "assumed".into())));
    assert!(provenance.contains(&("dark_current".into(), "unstated".into())));
    // The document round-trips through the file `etendue render --photometric` reads.
    let text = serde_json::to_string(&p).unwrap();
    let _: PhotometricDocument = serde_json::from_str(&text).unwrap();

    assert!(photometric(&doc, "rig3").is_err());
    let mut mixed = document();
    mixed["rigs"][0]["rig"]["cameras"][1] = camera("cam_1", 2.8);
    assert!(photometric(&parse(mixed), "rig6").is_err());
}

#[test]
fn a_level_pose_faces_the_rig_in_etendues_target_frame() {
    let level = &levels(&parse(document()))[0];
    // A level target of the document looks down (−Z); etendue's target faces its +Z.
    let normal = level.station_se3_target * Vector3::z();
    assert!((normal + Vector3::z()).norm() < 1e-12);
    // Print-right stays +X; print-down, the document's +Y, is etendue's −Y.
    assert!((level.station_se3_target * Vector3::x() - Vector3::x()).norm() < 1e-12);
    assert_eq!(level.probes[0].target_xy_m, [-0.03, -0.05]);
    // The same point of the station either way.
    let doc_point = Vector3::new(-0.03, 0.05, 0.14);
    let p = level.station_se3_target * nalgebra::Point3::new(-0.03, -0.05, 0.0);
    assert!((p.coords - doc_point).norm() < 1e-12);
    assert_eq!(level.exposure_s, 0.02);
}

#[test]
fn import_writes_the_files() {
    let dir = std::env::temp_dir().join(format!("etendue-station-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("station.json");
    std::fs::write(&path, document().to_string()).unwrap();
    let out = dir.join("out");
    let report = import(&path, &out, &BTreeMap::new()).unwrap();
    assert_eq!(report.rigs.len(), 1);
    for file in [
        "lights.json",
        "photometric_rig6.json",
        "levels.json",
        "import_report.json",
    ] {
        assert!(out.join(file).is_file(), "{file}");
    }
    let lights: Vec<LightSpec> =
        serde_json::from_str(&std::fs::read_to_string(out.join("lights.json")).unwrap()).unwrap();
    assert_eq!(lights[0].id, "table");
    let mut other = document();
    other["version"] = json!(2);
    std::fs::write(&path, other.to_string()).unwrap();
    assert!(import(&path, &out, &BTreeMap::new()).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_measured_readout_replaces_the_design_and_keeps_its_levels() {
    let dir = std::env::temp_dir().join(format!("etendue-station-measured-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("station.json");
    std::fs::write(&path, document().to_string()).unwrap();
    let sensor = dir.join("rig6_sensor.json");
    std::fs::write(
        &sensor,
        json!({"bits": 8, "gain_dn_per_electron": 0.028, "read_noise_e": 7.5,
            "black_level_dn": 0.0, "note": "etendue real noise"})
        .to_string(),
    )
    .unwrap();
    let out = dir.join("out");
    let sensors = BTreeMap::from([("rig6".to_owned(), sensor.clone())]);
    let report = import(&path, &out, &sensors).unwrap();
    let doc: PhotometricDocument =
        serde_json::from_str(&std::fs::read_to_string(out.join("photometric_rig6.json")).unwrap())
            .unwrap();
    // 0.124 DN/e⁻ at 12 bits is 0.00775 at 8: the exposures fall by 0.00775 / 0.028.
    let factor = 0.124 / 16.0 / 0.028;
    let m = report.rigs[0].measured.as_ref().unwrap();
    assert!((m.exposure_factor - factor).abs() < 1e-12);
    let Exposure::Fixed { exposure_s } = doc.exposure else {
        panic!("fixed")
    };
    assert!((exposure_s - 0.02 * factor).abs() < 1e-15);
    let laser = doc.laser_frame.unwrap();
    assert!((laser.exposure_s - 0.09e-3 * factor).abs() < 1e-18);
    assert_eq!(laser.gain, 4.0);
    assert_eq!(
        (doc.bits, doc.gain_dn_per_electron, doc.black_level_dn),
        (Some(8), Some(0.028), 0.0)
    );
    let SensorSource::Part(part) = &doc.sensor else {
        panic!("inline sensor")
    };
    assert_eq!(part.read_noise_e, Some(7.5));
    // DN per unit radiance unchanged: the design's levels stay.
    let before = 0.124 / 16.0 * 0.02;
    assert!((0.028 * exposure_s - before).abs() < 1e-15);
    let provenance: BTreeMap<_, _> = report.rigs[0].provenance.iter().cloned().collect();
    assert_eq!(provenance["read_noise"], "measured: etendue real noise");
    // A rig the document does not have is refused.
    let other = BTreeMap::from([("rig9".to_owned(), sensor)]);
    let e = import(&path, &out, &other).unwrap_err().to_string();
    assert!(e.contains("rig9"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_sensor_override_reads_rig_equals_file() {
    let (rig, file) = measured::parse_override("rig6=a/b.json").unwrap();
    assert_eq!((rig.as_str(), file.to_str().unwrap()), ("rig6", "a/b.json"));
    assert!(measured::parse_override("rig6").is_err());
    assert!(measured::parse_override("=x").is_err());
}
