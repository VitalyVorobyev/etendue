//! The empty cell's light at given points, for the white-cell study (P28 step 3,
//! `docs/measurements/g28_white_cell.md`): the radiosity of a scene's enclosure and its `area`
//! strips (`etendue_synth::cell::solve_cell`), without what stands in the cell (robot, sensor,
//! target), so an upper bound of what a render of the furnished cell gives.
//!
//! `#[ignore]`d; on a scene `ETENDUE_CELL_SCENE` (a scene file whose enclosure is `cell`) and
//! points `ETENDUE_CELL_POINTS` (a JSON list of `{"p": [x, y, z], "n": [x, y, z],
//! "mirror": [x, y, z]}` in the world; `mirror` optional), it writes `ETENDUE_CELL_OUT` (JSON:
//! per point the irradiance from the strips and from the walls, and the radiance seen along
//! `mirror`) and prints the solve's summary against the cavity's closed form:
//!
//! ```bash
//! ETENDUE_CELL_SCENE=… ETENDUE_CELL_POINTS=… ETENDUE_CELL_OUT=… \
//!   cargo test --release -p etendue-cli --test white_cell_radiosity -- --ignored --nocapture
//! ```

use std::f64::consts::PI;
use std::path::PathBuf;

use etendue_scene::{FrameGraph, SceneSpec};
use etendue_synth::cell::solve_cell;
use nalgebra::{Isometry3, Point3, Vector3};
use serde::{Deserialize, Serialize};

/// Patches along each axis (G28.2's reference).
const DIVISIONS: usize = 16;

#[derive(Deserialize)]
struct Probe {
    p: [f64; 3],
    n: [f64; 3],
    #[serde(default)]
    mirror: Option<[f64; 3]>,
}

#[derive(Serialize)]
struct Lit {
    direct: f64,
    walls: f64,
    mirrored: Option<f64>,
}

fn env(name: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("set {name}")))
}

#[test]
#[ignore = "a study harness: needs ETENDUE_CELL_SCENE, ETENDUE_CELL_POINTS, ETENDUE_CELL_OUT"]
fn white_cell_radiosity() {
    let mut scene: SceneSpec =
        serde_json::from_str(&std::fs::read_to_string(env("ETENDUE_CELL_SCENE")).unwrap()).unwrap();
    let probes: Vec<Probe> =
        serde_json::from_str(&std::fs::read_to_string(env("ETENDUE_CELL_POINTS")).unwrap())
            .unwrap();
    // The solve takes the box and its strips only, which do not hang on a robot: what stands in
    // the cell (and the robots it hangs on) is left out of the frame tree.
    scene.robots.clear();
    scene.targets.clear();
    scene.parts.clear();
    let graph = FrameGraph::build(&scene, &[]).unwrap();
    let world = graph.resolve(|_, _| Isometry3::identity());
    let pose = |name: &str| graph.index_of(name).map(|i| world[i]);
    let cell = solve_cell(&scene, "cell", pose, [DIVISIONS; 3]).unwrap();
    let r = &cell.radiosity;
    let enclosure = scene.enclosures.iter().find(|e| e.id == "cell").unwrap();
    let [sx, sy, sz] = enclosure.size_m;
    let area = 2.0 * (sx * sy + sy * sz + sz * sx);
    let rho = enclosure.reflectance;
    let cavity = r.emitted_w() * rho / (PI * area * (1.0 - rho));
    println!(
        "cell: {} strips ({:.3} W), left out {:?}; {} sweeps, bound {:.1e}; mean wall radiance \
         {:.5} W/(m²·sr), cavity Φρ/(πA(1 − ρ)) {:.5} (uniform ρ {rho}: exact only when every \
         face has it)",
        cell.strips.len(),
        r.emitted_w(),
        cell.left_out,
        r.iterations(),
        r.error_bound(),
        r.mean_radiance(),
        cavity,
    );
    let to_cell = cell.world_se3_cell.inverse();
    let lit: Vec<Lit> = probes
        .iter()
        .map(|probe| {
            let p = to_cell * Point3::from(probe.p);
            let n = to_cell * Vector3::from(probe.n).normalize();
            let e = r.irradiance(&p, &n);
            let mirrored = probe.mirror.map(|d| {
                let d = to_cell * Vector3::from(d).normalize();
                r.seen(&p, &d).map_or(0.0, |s| s.radiance())
            });
            Lit {
                direct: e.direct,
                walls: e.walls,
                mirrored,
            }
        })
        .collect();
    let mean = lit.iter().map(|l| l.direct + l.walls).sum::<f64>() / lit.len().max(1) as f64;
    println!(
        "{} points: mean irradiance {mean:.4} W/m² (π × cavity radiance {:.4})",
        lit.len(),
        PI * cavity
    );
    std::fs::write(
        env("ETENDUE_CELL_OUT"),
        serde_json::to_string_pretty(&lit).unwrap(),
    )
    .unwrap();
}
