//! P29 step 3b: which lens effects a tilted camera's render lacks
//! (`docs/measurements/p29_psf_asymmetry.md`). A study, not a gate: it asserts nothing but that
//! features are found.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test p29_psf_study -- --ignored --nocapture
//! ```
//!
//! For each lens (the ideal one, one aberration at a time, small combinations, and two sensor
//! responses behind the ideal lens), on one camera of the six-camera tilted ring and on the same
//! camera untilted, every view of a ring grid (coded and plain) and of a chessboard is imaged
//! through the lens by pupil sampling (`blur::reference::RealLens`) and detected by
//! calibration-rs as the real runs detect it; the real study's laws are then fitted to the
//! centres' errors (`p29/laws.rs`). Each case's features are kept as a file of numbers, and
//! `p29_psf_laws` prints the tables again from them without rendering.
//!
//! Environment: `P29_LENSES`, `P29_TARGETS`, `P29_CELLS` select by comma-separated substrings of
//! the names (unset: all); `P29_SAMPLES` sets the pupil samples per feature (default 1024);
//! `P29_OUT` the folder of the kept features (default `target/p29_psf_study`); `P29_IMAGES` a
//! folder to write every rendered view to (PGM); `P29_REFIT=intrinsics` makes the stand-in for a
//! calibration's refit a poorer one (`p29/laws.rs`).

#[path = "g25/pattern.rs"]
mod pattern;
mod p29 {
    pub mod cells;
    pub mod detect;
    pub mod laws;
    pub mod mosaic;
}

use etendue_synth::blur::gaussian_sigma_px;
use etendue_synth::blur::reference::{Aberrations, PupilRule, RealLens, Seidel, Vignette};
use serde_json::json;
use vision_calibration_dataset::{DetectorSpec, RinggridLatticeSpec, TargetSpec};

use nalgebra::{Point3, Vector3};
use p29::cells::{self, Cell};
use p29::laws::{Record, Summary, summarise};
use p29::mosaic::{Scene, render};
use pattern::Pattern;

/// One wave at 550 nm, m: the unit the lenses' wavefront errors are stated in.
const WAVE: f64 = 550e-9;

struct Board {
    name: &'static str,
    spec: TargetSpec,
    detector: DetectorSpec,
    pattern: Pattern,
    points: Vec<[f64; 2]>,
    pitch_m: f64,
}

fn board(name: &'static str, spec: TargetSpec, detector: &serde_json::Value) -> Board {
    let (layout, pitch_m) = match etendue_cli::prints::ring_print(&spec).expect("a print") {
        Some(print) => (print.layout(0.5e-3 * print.pitch_mm), print.pitch_mm / 1e3),
        None => {
            let TargetSpec::Chessboard {
                rows,
                cols,
                square_size_m,
                ..
            } = &spec
            else {
                panic!("a ring grid or a chessboard");
            };
            let geometry: etendue_scene::TargetGeometry = serde_json::from_value(json!({
                "type": "board",
                "board": {
                    "kind": "chessboard", "rows": rows, "cols": cols, "square_size_m": square_size_m
                }
            }))
            .expect("a chessboard");
            let layout = etendue_synth::board::layout(&geometry).expect("a layout");
            (layout.expect("a printable board"), *square_size_m)
        }
    };
    Board {
        name,
        points: layout.points.iter().map(|p| p.position_m).collect(),
        pattern: Pattern::new(layout),
        detector: serde_json::from_value(detector.clone()).expect("a detector"),
        spec,
        pitch_m,
    }
}

/// The display's ring grid (10 mm pitch, markers 3 mm and 1.5 mm in radius, rings 0.5 mm wide),
/// coded and plain, and a chessboard of 8 mm squares.
fn boards() -> Vec<Board> {
    let rings = json!({ "ringgrid": { "center_method": "photometric" } });
    vec![
        board(
            "coded ring grid",
            TargetSpec::ringgrid(0.01, 17, 20, 0.003, 0.0015, 0.0005),
            &rings,
        ),
        board(
            "plain ring grid",
            TargetSpec::ringgrid_plain(RinggridLatticeSpec::Hex, 0.01, 17, 20, 0.003, 0.0015),
            &rings,
        ),
        board(
            "chessboard",
            TargetSpec::chessboard(20, 26, 0.008),
            &json!({ "measure_blur": true }),
        ),
    ]
}

fn seidel(spherical: f64, coma: f64, astigmatism: f64, curvature: f64) -> Aberrations {
    Aberrations {
        seidel: Seidel {
            spherical_m: spherical * WAVE,
            coma_m: coma * WAVE,
            astigmatism_m: astigmatism * WAVE,
            field_curvature_m: curvature * WAVE,
        },
        ..Aberrations::default()
    }
}

/// A lens, and the sensor's response behind it.
#[derive(Clone, Copy)]
struct Lens {
    name: &'static str,
    aberrations: Aberrations,
    /// The radiance the sensor reads as zero (0: none clipped), and its gamma (1: linear): what
    /// is not the lens's, tried because the real cameras clip at code 0.
    black: f64,
    gamma: f64,
}

/// The lenses: coefficients in waves at the pupil's edge and the field tan θ = 0.35.
fn lenses() -> Vec<Lens> {
    let ideal = Aberrations::default();
    let clip = |radius: f64, shift: f64| Aberrations {
        vignette: Some(Vignette {
            radius,
            shift_per_tan: shift,
        }),
        ..ideal
    };
    let walk = |e: f64, a: Aberrations| Aberrations {
        pupil_walk_m: e,
        ..a
    };
    let lens = |name, aberrations| Lens {
        name,
        aberrations,
        black: 0.0,
        gamma: 1.0,
    };
    let sensor = |name, aberrations, black, gamma| Lens {
        name,
        aberrations,
        black,
        gamma,
    };
    let combined = walk(-6e-3, seidel(0.5, 1.0, 1.0, 1.0));
    vec![
        lens("ideal", ideal),
        lens("walk -6 mm", walk(-6e-3, ideal)),
        lens("vignette 1.0 / +0.5", clip(1.0, 0.5)),
        lens("vignette 1.0 / +1.0", clip(1.0, 1.0)),
        lens("vignette 1.0 / +1.5", clip(1.0, 1.5)),
        lens("vignette 1.0 / -1.5", clip(1.0, -1.5)),
        lens("vignette 1.2 / +1.5", clip(1.2, 1.5)),
        lens("spherical +0.5", seidel(0.5, 0.0, 0.0, 0.0)),
        lens("spherical -0.5", seidel(-0.5, 0.0, 0.0, 0.0)),
        lens("spherical +1.5", seidel(1.5, 0.0, 0.0, 0.0)),
        lens("spherical -1.5", seidel(-1.5, 0.0, 0.0, 0.0)),
        lens("coma +1", seidel(0.0, 1.0, 0.0, 0.0)),
        lens("coma -1", seidel(0.0, -1.0, 0.0, 0.0)),
        lens("coma +3", seidel(0.0, 3.0, 0.0, 0.0)),
        lens("coma -3", seidel(0.0, -3.0, 0.0, 0.0)),
        lens("astigmatism +2", seidel(0.0, 0.0, 2.0, 0.0)),
        lens("astigmatism -2", seidel(0.0, 0.0, -2.0, 0.0)),
        lens("curvature +2", seidel(0.0, 0.0, 0.0, 2.0)),
        lens("curvature -2", seidel(0.0, 0.0, 0.0, -2.0)),
        lens(
            "all: walk -6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1",
            combined,
        ),
        lens(
            "all with coma reversed: walk -6 mm + spherical +0.5 + coma -1 + astigmatism +1 + curvature +1",
            walk(-6e-3, seidel(0.5, -1.0, 1.0, 1.0)),
        ),
        lens(
            "two terms: walk -6 mm + coma -1",
            walk(-6e-3, seidel(0.0, -1.0, 0.0, 0.0)),
        ),
        lens("coma -1 + curvature +1", seidel(0.0, -1.0, 0.0, 1.0)),
        sensor("black clipped at 0.06 (ideal lens)", ideal, 0.06, 1.0),
        sensor("black clipped at 0.15 (ideal lens)", ideal, 0.15, 1.0),
        sensor("gamma 0.7 (ideal lens)", ideal, 0.0, 0.7),
        sensor(
            "black clipped at 0.15 (walk -6 mm)",
            walk(-6e-3, ideal),
            0.15,
            1.0,
        ),
    ]
}

fn selected(variable: &str, name: &str) -> bool {
    std::env::var(variable).map_or(true, |v| v.split(',').any(|w| name.contains(w.trim())))
}

/// Every view of `board` through the lens, detected: the features with a measured blur, and how
/// many the detector found of those in the frame.
fn measure(cell: &Cell, lens: &Lens, board: &Board, rule: &PupilRule) -> (Vec<Record>, [usize; 2]) {
    let gaussian_px = gaussian_sigma_px(&cell.optics, WAVE, 0.0);
    let mut records = Vec::new();
    let mut counts = [0; 2];
    for (view, plane) in cell.views.iter().enumerate() {
        let (mut image, truths) = render(&Scene {
            cell,
            aberrations: lens.aberrations,
            plane: *plane,
            radiance: &|p| board.pattern.radiance(p),
            points: &board.points,
            pitch_m: board.pitch_m,
            rule,
            gaussian_px,
        });
        if lens.black != 0.0 || lens.gamma != 1.0 {
            // The paper keeps its level.
            let white = pattern::PAPER;
            for v in &mut image {
                *v = white * ((*v - lens.black).max(0.0) / (white - lens.black)).powf(lens.gamma);
            }
        }
        if let Ok(dir) = std::env::var("P29_IMAGES") {
            let gray: Vec<u8> = image
                .iter()
                .map(|x| (x * 255.0).round().clamp(0.0, 255.0) as u8)
                .collect();
            let mut pgm = format!("P5\n{} {}\n255\n", cells::SIZE[0], cells::SIZE[1]).into_bytes();
            pgm.extend(gray);
            std::fs::write(
                format!("{dir}/{}_{view}.pgm", board.name.replace(' ', "_")),
                pgm,
            )
            .expect("an image");
            eprintln!("view {view} rendered");
        }
        let [w, h] = cells::SIZE.map(f64::from);
        counts[1] += truths
            .iter()
            .filter(|t| t.truth[0] > 0.0 && t.truth[1] > 0.0 && t.truth[0] < w && t.truth[1] < h)
            .count();
        for found in p29::detect::detect(&board.spec, &board.detector, &image) {
            let d = |t: &p29::mosaic::Truth| {
                (t.truth[0] - found.pixel[0]).hypot(t.truth[1] - found.pixel[1])
            };
            let Some(t) = truths.iter().min_by(|a, b| d(a).total_cmp(&d(b))) else {
                continue;
            };
            if d(t) > 4.0 {
                continue;
            }
            counts[0] += 1;
            if let Some(sigma_px) = found.sigma_px {
                records.push(Record {
                    view,
                    truth: t.truth,
                    paraxial: t.paraxial,
                    detected: found.pixel,
                    sigma_px,
                    spot: t.spot,
                    defocus_m: t.defocus_m,
                    walk_basis: t.walk_basis,
                });
            }
        }
    }
    (records, counts)
}

/// Where the records are kept, one file per cell, lens and target.
fn record_path(cell: &str, lens: &str, board: &str) -> std::path::PathBuf {
    let dir = std::env::var("P29_OUT")
        .unwrap_or_else(|_| format!("{}/../../target/p29_psf_study", env!("CARGO_MANIFEST_DIR")));
    let clean = |s: &str| s.replace([' ', '/', ':', '(', ')'], "_");
    std::path::Path::new(&dir).join(format!(
        "{}__{}__{}.csv",
        clean(cell),
        clean(lens),
        clean(board)
    ))
}

/// The two tables of a cell: the spot and the detector against the truth, and what a calibration
/// would report.
fn tables(rows: &[(String, String, Summary, [usize; 2])]) {
    println!(
        "\n| lens | target | with σ / found / in frame | σ med / max, px | pupil passed | centroid/σ along v, near / far | centroid/σ radial, near / far | radial skew | bias rms, px | c_u | c_v | κ | left, px |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (lens, board, s, counts) in rows {
        println!(
            "| {lens} | {board} | {} / {} / {} | {:.2} / {:.2} | {:.2} | {:+.3} / {:+.3} | {:+.3} / {:+.3} | {:+.3} | {:.3} | {:+.3} | {:+.3} | {:+.1} ± {:.1} | {:.3} |",
            s.n,
            counts[0],
            counts[1],
            s.sigma[0],
            s.sigma[1],
            s.transmitted,
            s.centroid_v_sides[0],
            s.centroid_v_sides[1],
            s.centroid_radial_sides[0],
            s.centroid_radial_sides[1],
            s.skew_radial,
            s.bias_rms,
            s.truth.c[0],
            s.truth.c[1],
            s.truth.kappa,
            s.truth.kappa_se,
            s.truth.left_rms,
        );
    }
    println!(
        "\n| lens | target | central camera: rms, px | top v, near / far | bottom v, near / far | sides inward, near / far | c_u | c_v | κ | left, px | with a walk: e, mm | c_u | c_v | κ | left, px |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (lens, board, s, _) in rows {
        let (c, w) = (&s.central, &s.walked);
        println!(
            "| {lens} | {board} | {:.3} | {:+.3} / {:+.3} | {:+.3} / {:+.3} | {:+.3} / {:+.3} | {:+.3} | {:+.3} | {:+.1} ± {:.1} | {:.3} | {:+.2} ± {:.2} | {:+.3} | {:+.3} | {:+.1} ± {:.1} | {:.3} |",
            s.central_rms,
            s.top_v[0],
            s.top_v[1],
            s.bottom_v[0],
            s.bottom_v[1],
            s.sides_inward[0],
            s.sides_inward[1],
            c.c[0],
            c.c[1],
            c.kappa,
            c.kappa_se,
            c.left_rms,
            w.walk_mm,
            w.walk_se,
            w.c[0],
            w.c[1],
            w.kappa,
            w.kappa_se,
            w.left_rms,
        );
    }
}

/// The tangents to the lens axis of the paraxial chief ray that meets the sensor at `pixel`.
fn field(cell: &Cell, pixel: [f64; 2]) -> [f64; 2] {
    let on_sensor = cell
        .optics
        .sensor_point(&nalgebra::Point2::new(pixel[0], pixel[1]));
    let exit = cell.optics.cardinal_points().exit_pupil;
    let k = cell.optics.pupil_magnification() / (exit - on_sensor.z);
    [-on_sensor.x * k, -on_sensor.y * k]
}

/// What a move of a view's target does to a feature's paraxial projection, px per mm along the
/// rig's axis and px per mrad about it: the two moves that look the same in every camera of a
/// ring, so the ones a rig's shared target pose can absorb of a bias every camera has.
fn pose_fields(cell: &Cell, record: &Record) -> [[f64; 2]; 2] {
    let lens = RealLens {
        optics: &cell.optics,
        aberrations: Aberrations::default(),
    };
    // The feature on its plane: the paraxial chief ray through the pixel.
    let [tx, ty] = field(cell, record.paraxial);
    let pupil = Point3::new(0.0, 0.0, cell.optics.cardinal_points().entrance_pupil);
    let ray = Vector3::new(tx, ty, 1.0);
    let plane = &cell.views[record.view];
    let normal = plane * Vector3::z();
    let on_plane = Point3::from(plane.translation.vector);
    let point = pupil + ray * (normal.dot(&(on_plane - pupil)) / normal.dot(&ray));
    let pixel = |p: Point3<f64>| lens.paraxial_pixel(&p).expect("in front of the lens");
    let back = pixel(point);
    assert!(
        (back.x - record.paraxial[0]).hypot(back.y - record.paraxial[1]) < 1e-6,
        "the feature's point projects back to its pixel"
    );
    let (origin, axis) = cell.axis;
    let moved = |step: Vector3<f64>| {
        let d = (pixel(point + step) - pixel(point - step)) / 2.0;
        [d.x, d.y]
    };
    [
        moved(axis * 1e-3),
        moved(axis.cross(&(point - origin)) * 1e-3),
    ]
}

const BOARDS: [&str; 3] = ["coded ring grid", "plain ring grid", "chessboard"];

#[test]
#[ignore = "a study: about a minute per lens, target and camera"]
fn p29_psf_study() {
    let samples = std::env::var("P29_SAMPLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1024);
    let rule = PupilRule::new(samples);
    let boards = boards();
    for cell in [cells::station(), cells::untilted()] {
        if !selected("P29_CELLS", cell.name) {
            continue;
        }
        println!(
            "\n## {} ({} views, {samples} pupil samples)",
            cell.name,
            cell.views.len()
        );
        let mut rows = Vec::new();
        for lens in lenses() {
            let name = lens.name;
            if !selected("P29_LENSES", name) {
                continue;
            }
            for board in boards.iter().filter(|b| selected("P29_TARGETS", b.name)) {
                let started = std::time::Instant::now();
                let (records, counts) = measure(&cell, &lens, board, &rule);
                assert!(
                    !records.is_empty(),
                    "{name}, {}: nothing detected",
                    board.name
                );
                let path = record_path(cell.name, name, board.name);
                std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
                let mut text = format!("# found {} in frame {}\n", counts[0], counts[1]);
                for r in &records {
                    text.push_str(&r.line());
                    text.push('\n');
                }
                std::fs::write(&path, text).expect("the records");
                let summary = summarise(&records, &|p| field(&cell, p), &|r| pose_fields(&cell, r));
                eprintln!(
                    "{name}, {}: {:.0} s",
                    board.name,
                    started.elapsed().as_secs_f64()
                );
                rows.push((name.to_string(), board.name.to_string(), summary, counts));
            }
        }
        tables(&rows);
    }
}

/// The tables again from the records a run of [`p29_psf_study`] kept.
#[test]
#[ignore = "reads the study's records"]
fn p29_psf_laws() {
    for cell in [cells::station(), cells::untilted()] {
        let mut rows = Vec::new();
        for name in lenses().iter().map(|l| l.name) {
            for board in BOARDS {
                let Ok(text) = std::fs::read_to_string(record_path(cell.name, name, board)) else {
                    continue;
                };
                let counts: Vec<usize> = text
                    .lines()
                    .next()
                    .into_iter()
                    .flat_map(|l| l.split_whitespace().filter_map(|w| w.parse().ok()))
                    .collect();
                let records: Vec<Record> = text.lines().filter_map(Record::parse).collect();
                let summary = summarise(&records, &|p| field(&cell, p), &|r| pose_fields(&cell, r));
                rows.push((
                    name.to_string(),
                    board.to_string(),
                    summary,
                    [counts[0], counts[1]],
                ));
            }
        }
        if !rows.is_empty() {
            println!("\n## {} ({} views)", cell.name, cell.views.len());
            tables(&rows);
        }
    }
}
