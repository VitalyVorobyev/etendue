# calibration-rs 1.0.0-rc.1: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | 0.18.0 | **=1.0.0-rc.1** | crates.io only: the `[patch.crates-io]` to a sibling checkout and every CI clone are gone |
| `vision-calibration` wheel | 0.18.0 | 1.0.0rc1 | PyPI, used by `tools/closed-loop` |
| calib-targets (umbrella) | 0.16.1 | 0.16.3 | its sub-crates stay at 0.16.1 |
| ringgrid | 0.13.2 | 0.16.0 | detector stack, nalgebra 0.35 |
| tiny-solver | 0.18.7 | 0.19.0 | nalgebra 0.34.2 |

nalgebra stays at 0.34.2 (0.35 for the detector stack only), and the wasm graph still has no
`getrandom`.

Before this change the sibling checkout was already at 1.0.0-rc.1 plus unreleased work. Its
version no longer matched the `0.18.0` requirement, so cargo ignored the patch and every local
build used crates.io's 0.18.0. CI cloned the `v0.18.0` tag. Both built 0.18.0, so the
comparisons below are against crates.io 0.18.0.

## When and where

- Measured 2026-11-28, Apple M4 Pro.
- etendue branch `deps/calibration-rs-1.0`, commit `e0f57b8` (on P20d's branch, PR #89). It is
  compared with `main` at `bccbbfe` (calibration-rs 0.18.0 from crates.io), built in a temporary
  worktree.
- Gate R1's `vcal` is `cargo install vision-calibration-cli --version =1.0.0-rc.1 --locked`. The
  public datasets come from `vcal sample fetch kuka_1` / `ds8`; no calibration-rs checkout is
  involved.

## What changed for etendue

- **Compile.** `CameraParams`, `TargetSpec` and its variants, `RigView`, `RigViewObs`,
  `RobotPoseMeta` and `LaserExtractionSpec` are `#[non_exhaustive]`, so they are built with their
  constructors. `Topology` is now `ProblemKind` (same JSON). The single-camera hand-eye is
  `gripper_se3_cam` / `cam_se3_base`. `robot_deltas` + `robot_pose_sigma` became
  `robot_refinement`. The planar and laserline exports are flat (`camera`, `laser_plane`).
  Residuals name their `view`.
- **Configs (`procedure/patch.rs`).** calibration-rs groups each config by stage, and every stage
  has its own `reprojection_loss`. A stage's robust loss in etendue goes to all of them. Losses
  and robot poses are tagged (`{"kind": "huber", …}`, `{"kind": "exact"}`), and `merge` replaces
  a value whose patch names another variant. `fix_poses` moved under `optimize`. The joint laser
  workflow's solver is now the top-level `solver`.
  - **One change of behaviour.** In 0.18 the laser workflows (`laserline_device`, the joint
    `rig_handeye_laserline` stage) did not consult `solver.robust_loss`, so a loss set on such a
    stage was silently ignored. It now reaches their `reprojection_loss`. No built-in procedure or
    example sets one, so nothing below moves.
- **Seeds.** Hand-eye seeds are tagged by `mode`; the rig seed is `{"poses": …}`; laser planes are
  `laser_plane` / `laser_planes_cam`; the laserline device input is `{"views": …}`.
- **Runs.** A calibration-rs export now carries `schema_version`. Reading a run calibrated before
  1.0 (`real twin`) says so and asks for it to be calibrated again. The planner reads both
  spellings of the hand-eye covariance labels, so runs kept before 1.0 still compare.
- **Datasets.** Every id resolves through the git-ignored `local/datasets.toml`, public ids
  included. etendue no longer looks for `../calibration-rs/data`.
- **Schemas.** `scene` and `library` gain the ring grid's optional `lattice`, `center_method` and
  `coding`. `TargetGeometry::extent_m` computes a rect lattice's extent and returns `None` for a
  lattice it does not know.
- **Python wheel.** `vc.CameraParams`, `vc.<problem>.run_calibration`, snake_case hand-eye modes,
  and the seeded joint laser run through a session given the payload.

## Reports, 0.18.0 against 1.0.0-rc.1

`etendue calibrate` on the six examples' ground truth. The noisy runs use 0.5 px, seed 3, 2 trials.

| Example | Exact | Noisy | Verdicts |
|---|---|---|---|
| closed_loop_ur5e | every row identical | every row identical | same |
| eye_in_hand_ur5e | every row identical | every row identical | same |
| eye_to_hand_ur5e | every row identical | every row identical | same |
| laser_ur5e | every row identical | every row identical | same |
| laser_scheimpflug_ur5e | every row identical | every row identical | same |
| rig3_laser_ur5e | every row identical | every row identical | same |

"Identical" means every row value is the same to the bit (max |Δ| 0). This matches calibration-rs's
own note that tiny-solver 0.19 changes no result outside some fisheye laser workflows.

## Gates

| Gate | 0.18.0 | 1.0.0-rc.1 | Result |
|---|---|---|---|
| G0.1 wasm parity | 0 mismatches | 0 mismatches (216 630 values) | PASS |
| G2.1 wasm size (gzip) | 835 KB | 844 KB (843 915 B; limit 1.5 MB) | PASS |
| G5.1 / G5.3 / G5.3b closed loops (CI) | PASS | PASS (identical rows) | PASS |
| G13.1 native rows = the wheel's | max \|Δ\| 5.5e-13 | max \|Δ\| 5.5e-13 (closed_loop, laser), 1.6e-13 (`--camera`) | PASS |
| G16.2, 8 built-in × example cases | PASS | PASS, every row identical | PASS |
| G17.1, rig refined, std / σ | 0.93–1.05 | 0.93–1.05 | PASS |
| G17.1, defaults, std / σ | 0.98–2.42 | 0.98–2.42 | unchanged finding |
| G18.1, closed_loop, 8 poses | measured 0.0377 mm (1.04) | 0.0362 mm planned, 0.0462 mm grid; measured 0.0377 mm (1.04) | PASS |
| G18.2, eye_to_hand, 8 poses | measured 0.0428 mm (1.05) | 0.0407 mm planned, 0.0499 mm grid; measured 0.0428 mm (1.05) | PASS |
| R1 `kuka_1` (local) | 30 / 30 views, mean 0.1347 px, 0 of 230 297 differ | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 298 differ | PASS |
| R1 `DS8` (local) | 33 / 42 views, mean 0.2565 px, rms 0.2216 px, 0 differ | 33 / 42, mean 0.2582 px, rms 0.2225 px, 0 of 218 273 differ | PASS |
| T1 exact (local) | PASS on both | PASS on both | PASS |
| T1 scatter, gated (local) | `kuka_1` 0.94–1.11, `DS8` 0.93–1.14 | `kuka_1` 0.94–1.11, `DS8` 0.94–1.14 | PASS |

R1 compares etendue with `vcal` of the same release, so it passes bit for bit again. Between
releases, `DS8`'s residuals move slightly (mean +0.0017 px): calib-targets 0.16.3 keeps more
corners on partly occluded boards. `kuka_1`'s do not move. Both numbers are aggregates of the
public datasets.

Other checks:
- `cargo test --workspace --locked`: every test passes; the shell's tests pass.
- clippy is clean, including `--all-features` per crate, wasm32 and the shell. `cargo doc` with
  `-D warnings` is clean once PR #89's doc fix is in.
- `cargo xtask check-layering` (both manifests), `check-file-size` and `emit-schemas --check` pass.
- Web: generate:types:check, check:deps, typecheck, lint, format, unit tests and build pass.
- Studio e2e: 36 of 36 pass.
- `tools/closed-loop` unit tests pass on the rc1 wheel.

**Not re-run.**
- The P20d private laser rigs. Their laser stage reads an upstream export that had to be
  converted by hand to 0.18's format (`p20d_laser.md`). The converted copy lived only in a
  removed worktree's `local/`, and 1.0 needs another conversion anyway (`schema_version`, flat
  exports).
- The image-level loop (P5-1b, Blender), whose detectors moved only by calib-targets' patch
  release.

## Procedure

```bash
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # six examples
etendue calibrate ds/<e> -o <v>/<e>.exact.json                                             # v = 0.18 build, 1.0 build
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
etendue calibrate ds/<e> --procedure <built-in> -o g16_<built-in>_<e>.json                  # G16.2
etendue calibrate ds/closed_loop_ur5e --noise noise100.json --trials 200 [--procedure rig_free.json]   # G17.1
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
cargo test --release -p etendue-cli --test g18_plan -- --include-ignored --nocapture                  # G18
cargo install vision-calibration-cli --version =1.0.0-rc.1 --locked                                    # vcal
vcal sample fetch kuka_1 && vcal sample fetch ds8                                                      # → local/datasets.toml
VCAL=$(which vcal) cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture             # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture                                # T1, T2
```
