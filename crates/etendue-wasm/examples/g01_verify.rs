//! Gate G0.1, native side: recompute the Node probe natively and compare
//! bit-for-bit.
//!
//! ```bash
//! node crates/etendue-wasm/scripts/build-npm.mjs
//! node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
//! cargo run -p etendue-wasm --example g01_verify -- target/g01.json
//! ```
//!
//! The probe file holds the camera pose and world points the Node script fed
//! to the wasm build, and the pixels it got back per camera, all as IEEE-754
//! bit patterns (16 hex digits). This binary loads the same scene
//! (`examples/eye_in_hand_ur5e`) into a native [`etendue_wasm::Session`],
//! reruns [`etendue_wasm::Session::project_points`], and exits non-zero on
//! any differing bit.

use std::path::Path;
use std::process::ExitCode;

use etendue_wasm::{Session, iso3_from_wire};

/// JSON text of anything serialisable, for comparing with the wasm side's.
mod erased {
    pub trait Json {
        fn text(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn text(&self) -> String {
            serde_json::to_string(self).expect("serialise")
        }
    }
}
use serde_json::{Value, json};

fn decode(v: &Value) -> Vec<f64> {
    v.as_array()
        .expect("an array of bit patterns")
        .iter()
        .map(|h| {
            let h = h.as_str().expect("bit patterns are hex strings");
            f64::from_bits(u64::from_str_radix(h, 16).expect("valid 64-bit hex"))
        })
        .collect()
}

fn read(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("reading {path}: {e}"))
}

fn main() -> ExitCode {
    let path = std::env::args()
        .nth(1)
        .expect("usage: g01_verify <probe.json>");
    let text = std::fs::read_to_string(&path).expect("read probe file");
    let probe: Value = serde_json::from_str(&text).expect("probe file is JSON");

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest: Value =
        serde_json::from_str(&read(&root, "assets/robots/ur5e/robot.json")).expect("manifest");
    let robots = json!([{
        "id": "ur5e",
        "manifest": manifest,
        "urdf": read(&root, "assets/robots/ur5e/robot.urdf"),
    }]);
    let session = Session::load(
        &read(&root, "examples/eye_in_hand_ur5e/scene.json"),
        &robots.to_string(),
    )
    .expect("example scene loads");

    let pose = iso3_from_wire(&decode(&probe["world_se3_camera"])).expect("pose");
    let xyz = decode(&probe["xyz"]);
    let cameras = probe["cameras"].as_array().expect("cameras");
    let wasm_uv = probe["uv"].as_array().expect("uv");

    println!("G0.1 wasm/native projection parity");
    println!("  points per camera: {}", xyz.len() / 3);
    let mut mismatches = 0usize;
    let mut max_abs_diff = 0.0_f64;
    let mut total = 0usize;
    for (camera, wasm_uv) in cameras.iter().zip(wasm_uv) {
        let id = camera.as_str().expect("camera id");
        let wasm_uv = decode(wasm_uv);
        let native_uv = session
            .project_points(id, &pose, &xyz)
            .expect("native projection");
        assert_eq!(
            native_uv.len(),
            wasm_uv.len(),
            "native and wasm output lengths differ"
        );
        let imaged = native_uv
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|uv| uv[0].is_finite())
            .count();
        for (i, (a, b)) in native_uv.iter().zip(&wasm_uv).enumerate() {
            if a.to_bits() != b.to_bits() {
                if mismatches < 10 {
                    eprintln!(
                        "{id}: mismatch at output {i} (point {}): native {a:e} ({:016x}) vs wasm {b:e} ({:016x})",
                        i / 2,
                        a.to_bits(),
                        b.to_bits()
                    );
                }
                mismatches += 1;
                if a.is_finite() && b.is_finite() {
                    max_abs_diff = max_abs_diff.max((a - b).abs());
                }
            }
        }
        total += native_uv.len();
        println!(
            "  {id:<17}  imaged {imaged}, not imaged (NaN) {}",
            xyz.len() / 3 - imaged
        );
    }
    // ADR 0008: the physical camera, its derived params and its projection frame.
    let optics = &probe["optics"];
    let text = |key: &str| optics[key].as_str().expect("optics probe text");
    let derived = etendue_wasm::derive_optics(text("spec"), text("params")).expect("native derive");
    let native_derived = serde_json::to_string(&derived).expect("serialise");
    if native_derived != text("derived") {
        eprintln!(
            "deriveOptics differs:\n  native {native_derived}\n  wasm   {}",
            text("derived")
        );
        mismatches += 1;
    }
    let physical = Session::load(text("scene"), &robots.to_string()).expect("optics scene loads");
    let native_uv = physical
        .project_points("cam_left", &pose, &xyz)
        .expect("native projection");
    let wasm_uv = decode(&optics["uv"]);
    for (i, (a, b)) in native_uv.iter().zip(&wasm_uv).enumerate() {
        if a.to_bits() != b.to_bits() {
            if mismatches < 10 {
                eprintln!("cam_left (optics): mismatch at output {i}: native {a:e} vs wasm {b:e}");
            }
            mismatches += 1;
        }
    }
    total += native_uv.len();
    let mech = physical
        .mech_se3_projection("cam_left")
        .expect("known camera")
        .expect("a camera with optics");
    let (q, t) = (mech.rotation.coords, mech.translation.vector);
    for (a, b) in [q.x, q.y, q.z, q.w, t.x, t.y, t.z]
        .iter()
        .zip(decode(&optics["mech_se3_projection"]))
    {
        if a.to_bits() != b.to_bits() {
            mismatches += 1;
        }
    }
    println!(
        "  cam_left (optics)  imaged {}, plus deriveOptics and its projection frame",
        native_uv
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|uv| uv[0].is_finite())
            .count()
    );
    // The triangulation head (P10).
    let head = &probe["head"];
    let text = |key: &str| head[key].as_str().expect("head probe text");
    let native_map =
        etendue_wasm::head_map(text("design"), None, [16, 12]).expect("native head map");
    let wasm_map = decode(&head["map"]);
    for (i, (a, b)) in native_map.iter().zip(&wasm_map).enumerate() {
        if a.to_bits() != b.to_bits() {
            if mismatches < 10 {
                eprintln!("head map: mismatch at {i}: native {a:e} vs wasm {b:e}");
            }
            mismatches += 1;
        }
    }
    total += native_map.len();
    let json = |v: &dyn erased::Json| v.text();
    let section = etendue_wasm::head_section(
        text("design"),
        r#"{"probes":[0.25,0.32,0.4],"blur_limit_px":2}"#,
    )
    .expect("native section");
    let scheimpflug = etendue_wasm::head_scheimpflug(text("design")).expect("native scheimpflug");
    let optimum =
        etendue_wasm::head_optimise(text("design"), text("search")).expect("native optimum");
    for (name, native) in [
        ("section", json(&section)),
        ("scheimpflug", json(&scheimpflug)),
        ("optimum", json(&optimum)),
    ] {
        if native != text(name) {
            eprintln!(
                "head {name} differs:\n  native {native}\n  wasm   {}",
                text(name)
            );
            mismatches += 1;
        }
    }
    // Its stripe radiometry (P22b).
    let native_stripes =
        etendue_wasm::stripe::head_stripe_map(text("design"), None, [16, 12], text("stripe_spec"))
            .expect("native stripe map");
    let wasm_stripes = decode(&head["stripe_map"]);
    assert_eq!(
        native_stripes.len(),
        wasm_stripes.len(),
        "stripe map length"
    );
    for (i, (a, b)) in native_stripes.iter().zip(&wasm_stripes).enumerate() {
        if a.to_bits() != b.to_bits() {
            if mismatches < 10 {
                eprintln!("stripe map: mismatch at {i}: native {a:e} vs wasm {b:e}");
            }
            mismatches += 1;
        }
    }
    total += native_stripes.len();
    let summary = etendue_wasm::stripe::head_stripe_summary(
        text("design"),
        None,
        [16, 12],
        text("stripe_spec"),
        20.0,
    )
    .expect("native stripe summary");
    if json(&summary) != text("stripe_summary") {
        eprintln!(
            "stripe summary differs:\n  native {}\n  wasm   {}",
            json(&summary),
            text("stripe_summary")
        );
        mismatches += 1;
    }
    println!(
        "  head               map {} values, section, Scheimpflug, optimum; stripe map {} values, summary",
        native_map.len(),
        native_stripes.len()
    );
    // G12.1: the UR5e's forward kinematics, a TCP and an IK answer (P12).
    let robot = &probe["robot"];
    let q = decode(&robot["q"]);
    let wasm_poses = decode(&robot["link_poses"]);
    let mut native_poses = Vec::with_capacity(wasm_poses.len());
    for joints in q.as_chunks::<6>().0 {
        native_poses.extend(session.robot_link_poses("ur5e", joints).expect("native FK"));
    }
    let fk_differ = native_poses
        .iter()
        .zip(&wasm_poses)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count()
        + native_poses.len().abs_diff(wasm_poses.len());
    if fk_differ > 0 {
        eprintln!("robot FK: {fk_differ} values differ");
    }
    mismatches += fk_differ;
    total += native_poses.len();
    let tcp = session
        .robot_tcp("ur5e", &[0.3, -1.0, 1.2, -1.6, -1.4, 0.5])
        .expect("native TCP");
    let tcp_text = serde_json::to_string(&tcp).expect("TCP JSON");
    let ik = session
        .robot_ik(
            "ur5e",
            &serde_json::to_string(&tcp.base_se3_tcp).expect("pose JSON"),
            &decode(&robot["ik_seed"]),
            r#"{"restarts":0}"#,
        )
        .expect("native IK");
    let ik_text = serde_json::to_string(&ik).expect("IK JSON");
    for (name, native) in [("tcp", tcp_text), ("ik", ik_text)] {
        if native != robot[name].as_str().expect("robot probe text") {
            eprintln!(
                "robot {name} differs:\n  native {native}\n  wasm   {}",
                robot[name]
            );
            mismatches += 1;
        }
    }
    println!(
        "  robot              FK {} values at {} joint vectors, TCP, IK",
        native_poses.len(),
        q.len() / 6
    );
    // A camera's blur on the board's plane (P29 step 3a): the field and the focus line as bits,
    // the kernels as JSON text.
    let blur = &probe["blur"];
    let settings: etendue_wasm::BlurPreview =
        serde_json::from_str(blur["settings"].as_str().expect("blur settings")).expect("settings");
    let view = (
        (
            "cam_left",
            iso3_from_wire(&decode(&blur["world_se3_camera"])).expect("pose"),
        ),
        (
            "board",
            iso3_from_wire(&decode(&blur["world_se3_target"])).expect("pose"),
        ),
    );
    let native_field = session
        .blur_field(view, &settings, [40, 32])
        .expect("native blur field");
    let native_line = session
        .blur_focus_line(view, &settings)
        .expect("native focus line");
    for (name, native, wasm) in [
        ("blur field", &native_field, decode(&blur["field"])),
        ("focus line", &native_line, decode(&blur["focus_line"])),
    ] {
        let differ = native
            .iter()
            .zip(&wasm)
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count()
            + native.len().abs_diff(wasm.len());
        if differ > 0 {
            eprintln!("{name}: {differ} values differ");
        }
        mismatches += differ;
        total += native.len();
    }
    let pixels = decode(&blur["pixels"]);
    let kernels = blur["kernels"].as_array().expect("blur kernels");
    for (uv, wasm) in pixels.as_chunks::<2>().0.iter().zip(kernels) {
        let native = session
            .blur_kernel(view, &settings, [uv[0], uv[1]])
            .expect("native blur kernel");
        let native = serde_json::to_string(&native).expect("kernel JSON");
        if native != wasm.as_str().expect("kernel text") {
            eprintln!("blur kernel at {uv:?} differs:\n  native {native}\n  wasm   {wasm}");
            mismatches += 1;
        }
    }
    let seen = native_field[etendue_wasm::BLUR_FIELD_HEADER..]
        .as_chunks::<{ etendue_wasm::BLUR_FIELD_STRIDE }>()
        .0
        .iter()
        .filter(|n| n[5] > 0.0)
        .count();
    println!(
        "  blur               field {} values ({seen} nodes see the plane), {} kernels, focus line of {} points",
        native_field.len(),
        kernels.len(),
        native_line.len() / 2
    );
    // The white cell's light field (P30 step 1): every answer as JSON text, the irradiance as bits.
    use erased::Json;
    let lf = &probe["light_field"];
    let text = |key: &str| lf[key].as_str().expect("light field probe text").to_owned();
    let mut white = Session::load(
        &read(&root, "examples/white_cell_ur5e/scene.json"),
        &robots.to_string(),
    )
    .expect("white cell loads");
    let frames: etendue_wasm::Frames = serde_json::from_str(&text("frames")).expect("frames");
    let at = |id: &str| frames[id];
    let solve = white.solve_cell(&frames, 8).expect("native solve");
    let field = white
        .light_field(&frames, &etendue_synth::light_field::Options::default())
        .expect("native light field");
    let glare = white
        .mirror_glare(
            ("cam", at("cam")),
            ("card", at("card")),
            ("strip_x_min", at("strip_x_min")),
            &etendue_core::radiometry::mirror::Options::default(),
            Some(&frames),
        )
        .expect("native glare");
    let patches = white.cell_patches();
    for (name, native, wasm) in [
        ("cell solve", solve.text(), text("solve")),
        ("light field", field.text(), text("field")),
        ("cell patches", patches.text(), text("patches")),
        ("glare in the cell", glare.text(), text("glare")),
    ] {
        if native != wasm {
            eprintln!("{name} differs:\n  native {native}\n  wasm   {wasm}");
            mismatches += 1;
        }
    }
    let native = white
        .cell_irradiance(&frames, &decode(&lf["points"]))
        .expect("native irradiance")
        .expect("solved");
    let wasm = decode(&lf["irradiance"]);
    let differ = native
        .iter()
        .zip(&wasm)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count()
        + native.len().abs_diff(wasm.len());
    if differ > 0 {
        eprintln!("cell irradiance: {differ} values differ");
    }
    mismatches += differ;
    total += native.len()
        + patches
            .as_ref()
            .map_or(0, |p| 6 * p.faces[0].radiance.len());
    println!(
        "  light field        {} views, {} patches, glare in the cell, {} irradiance values",
        field.report.views.len(),
        solve.as_ref().map_or(0, |s| s.patches),
        native.len()
    );
    // A ring of heads' coverage (P11).
    let rig = &probe["rig"];
    let text = |key: &str| rig[key].as_str().expect("rig probe text");
    let native = etendue_wasm::rig::rig_coverage(text("layout"), text("grid"), text("criteria"))
        .expect("native rig coverage");
    let wasm: Vec<u8> = rig["coverage"]
        .as_array()
        .expect("rig coverage")
        .iter()
        .map(|v| u8::try_from(v.as_u64().expect("a count")).expect("a count"))
        .collect();
    let differ = native.iter().zip(&wasm).filter(|(a, b)| a != b).count()
        + native.len().abs_diff(wasm.len());
    if differ > 0 {
        eprintln!("rig coverage: {differ} counts differ");
    }
    mismatches += differ;
    total += native.len();
    println!(
        "  rig                coverage {} counts ({} seen)",
        native.len(),
        native[..native.len() / 2]
            .iter()
            .filter(|&&v| v > 0)
            .count()
    );
    // Where each camera is sharp along its axis (P11): the JSON text, so every value.
    let sharpness = etendue_wasm::rig::rig_sharpness(text("layout"), text("criteria"))
        .expect("native rig sharpness");
    let native = serde_json::to_string(&sharpness).expect("sharpness as JSON");
    if native != text("sharpness") {
        eprintln!(
            "rig sharpness differs:\n  native {native}\n  wasm   {}",
            text("sharpness")
        );
        mismatches += 1;
    }
    total += 2 * sharpness.len();
    println!(
        "  rig                sharp ranges of {} cameras",
        sharpness.len()
    );
    // Noisy observations of a laser rig's ground truth (P13): the JSON text, so every value.
    let observe = &probe["observe"];
    let text = |key: &str| observe[key].as_str().expect("observe probe text");
    let rig3 = Session::load(text("scene"), &robots.to_string()).expect("rig3 scene loads");
    let native = rig3
        .observe(text("scenario"), text("noise"))
        .expect("native observe");
    let native_text = serde_json::to_string(&native).expect("observations JSON");
    if native_text != text("observations") {
        eprintln!("observe differs");
        mismatches += 1;
    }
    let pixels: usize = native
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .map(|v| 2 * (v.points.len() + v.laser.len()))
        .sum();
    total += pixels;
    println!(
        "  observe            {} captures, {pixels} pixel values",
        native.captures.len()
    );
    // The same rig over a clear cover: stripes scattered on the pattern, seen through the glass.
    let covered = &probe["covered"];
    let covered_scene = covered["scene"].as_str().expect("covered probe scene");
    let native = Session::load(covered_scene, &robots.to_string())
        .expect("covered scene loads")
        .observe(text("scenario"), text("noise"))
        .expect("native observe");
    if serde_json::to_string(&native).expect("observations JSON")
        != covered["observations"]
            .as_str()
            .expect("covered observations")
    {
        eprintln!("covered observe differs");
        mismatches += 1;
    }
    let pixels: usize = native
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .map(|v| 2 * (v.points.len() + v.laser.len()))
        .sum();
    total += pixels;
    println!("  covered observe    {pixels} pixel values (laser lines under a clear cover)");
    // The eye-in-hand example's observations with a slab hiding part of the board (P22a).
    let occluded = &probe["occluded"];
    let text = |key: &str| occluded[key].as_str().expect("occluded probe text");
    let glb: Vec<u8> = occluded["glb"]
        .as_array()
        .expect("glb bytes")
        .iter()
        .map(|b| u8::try_from(b.as_u64().expect("a byte")).expect("a byte"))
        .collect();
    let mut eih = Session::load(
        &read(&root, "examples/eye_in_hand_ur5e/scene.json"),
        &robots.to_string(),
    )
    .expect("example scene loads");
    eih.set_occluder("world", &glb).expect("the slab reads");
    let native = eih
        .observe(text("scenario"), text("noise"))
        .expect("native observe");
    let native_text = serde_json::to_string(&native).expect("observations JSON");
    if native_text != text("observations") {
        eprintln!("occluded observe differs");
        mismatches += 1;
    }
    let points: usize = native
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .map(|v| v.points.len())
        .sum();
    total += 2 * points;
    let unblocked = Session::load(
        &read(&root, "examples/eye_in_hand_ur5e/scene.json"),
        &robots.to_string(),
    )
    .expect("example scene loads")
    .observe(text("scenario"), text("noise"))
    .expect("native observe");
    let all: usize = unblocked
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .map(|v| v.points.len())
        .sum();
    println!(
        "  occluded observe   {points} points ({} hidden by the slab)",
        all - points
    );
    println!("  output values:     {total}");
    println!("  bit mismatches:    {mismatches}");
    println!("  max |Δ| (px):      {max_abs_diff:e}");
    if mismatches == 0 {
        println!("  result:            PASS (bit-for-bit)");
        ExitCode::SUCCESS
    } else {
        println!("  result:            FAIL");
        ExitCode::FAILURE
    }
}
