# calibration-rs 1.1.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.0.0-rc.3 | **=1.1.0** | crates.io |
| `vision-calibration` wheel | 1.0.0rc3 | 1.1.0 | PyPI, used by `tools/closed-loop` |
| ringgrid (calibration-rs's detectors) | 0.16.0 | 0.19.2 | detector stack, nalgebra 0.35 |
| radsym (ringgrid's) | 0.4.3 | 0.4.4 | its box-image-pyramid 0.4.2 leaves the tree |

calibration-rs 1.1.0 is tag `v1.1.0`, commit `7c92dfc444ec1ad6b469ff27c176f764b42dc65e`. The bump
also takes in 1.0.0-rc.4 and 1.0.0. Neither breaks the API from rc.3, and 1.1.0 is additive. It adds
robust rig init (`rig.pose_averaging`) and holds k1 and k2 in the linear stage
(`intrinsics_init.hold_fixed_k1_k2`). Both are opt-in and off by default.

These do not move: projective-grid (one copy, 0.14.6), calib-targets (calibration-rs's detectors
on 0.17.0, etendue's own requirements on 0.16, so both are still in the tree), and nalgebra (0.34.2,
with 0.35 for the detector stack only). The wasm graph still has no `getrandom`. The shell's lock
moves the same nine packages as the root lock, and nothing else.

## When and where

- Measured 2026-12-11, Apple Silicon, macOS, rustc 1.95.0, wasm-pack 0.15.1.
- etendue branch `deps/calibration-rs-1.1.0` (the uncommitted bump on top of `main` at `b5513fa`).
  It is compared with `main` at `b5513fa` (calibration-rs 1.0.0-rc.3), built in a separate
  worktree.

## What changed for etendue

Nothing in etendue's code. The bump changes the four requirements, both locks and the wheel.
The JSON schemas and TS types are unchanged (`emit-schemas --check`).

## Reports, 1.0.0-rc.3 against 1.1.0

`etendue calibrate` on the six examples' ground truth (exact, then 0.5 px noise, seed 3,
2 trials). The ground truth is the same from both builds, byte for byte.

| Example | Exact: rows identical | Noisy: rows identical | Verdicts |
|---|---|---|---|
| closed_loop_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| eye_in_hand_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| eye_to_hand_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| laser_ur5e | 33 of 33 | 66 of 66 | PASS, same |
| laser_scheimpflug_ur5e | 37 of 37 | 74 of 74 | PASS, same |
| rig3_laser_ur5e | 48 of 48 | 96 of 96 | PASS, same |

All twelve report files are byte-identical between the two builds. The worst gated row stays at
0.18 % of its limit (eye_in_hand_ur5e). This is expected: 1.1.0's new behaviour is opt-in, and
rc.4's ringgrid 0.19 changes only ring-grid detection, which the analytic examples do not run.

## Gates

| Gate | 1.1.0 | Result |
|---|---|---|
| G0.1 wasm parity | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 913 346 B (limit 1 572 864); `main` built here gives 910 469 B, so the bump adds 2 877 B | PASS |
| G5.1 closed loops (closed_loop, `--camera cam_left`, eye-in-hand, eye-to-hand) | PASS | PASS |
| G5.3 / G5.3b laser closed loops | PASS | PASS |
| G13.1 native rows = the wheel's (1.1.0) | max \|Δ\| 2.2e-13 (closed_loop), 1.6e-13 (`--camera`), 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug, the seeded route, local) | PASS |

Other checks:
- `cargo test --workspace --locked`: 329 passed, 0 failed, 8 ignored.
- clippy is clean with `-D warnings`, for the workspace and for wasm32. `cargo fmt --check` is clean.
- `cargo xtask check-layering`, `check-file-size` and `emit-schemas --check` pass.
- The CLI smoke test (`validate` and `bake` of the six examples) and `project check examples` pass.
- `tools/closed-loop` unit tests pass on the 1.1.0 wheel.

**Not re-run.** These stay as measured on rc.3 ([calibration_rs_1_0_rc3.md](calibration_rs_1_0_rc3.md))
or on rc.1 ([calibration_rs_1_0.md](calibration_rs_1_0.md)):
- G16.2, G17.1, G18.1, G18.2 and the P20d laser rigs. They are slow and need no private data, but
  this bump moves no report row on the examples, and 1.1.0's changes are opt-in, so they were left
  to the next bump that moves results;
- R1 and T1. They need the git-ignored `local/datasets.toml` and `vcal` 1.1.0, which this
  machine's run did not set up. rc.4's ringgrid 0.19 changes ring-grid detection, so a real
  ring-grid dataset may move;
- the per-crate `--all-features` clippy and tests, the Blender script tests, `cargo doc`, the web
  checks and the studio e2e. CI runs them on the PR.

P24a re-ran these, and found R1 failing: see [P24a](#p24a-r1-t1-p1-g20e-and-the-full-checks).

## P24a: R1, T1, P1, G20e and the full checks

### When and where

- Measured 2026-12-11, Apple M4 Pro, macOS 27.2, rustc 1.95.0, bun 1.4.2, node 24.20.
- etendue branch `p24a/calibration-rs-1.1`, commit `826b7d6` (on `main` at `f04dd9f`, this
  record's bump). R1's and G20e's `vcal` is `cargo install vision-calibration-cli --version =1.1.0
  --locked`, into a scratch root. `kuka_1` and `DS8` come from `vcal sample fetch`.

### What changed upstream that touches etendue

The section above names only ringgrid 0.19 for rc.4. The full list since rc.1 that etendue meets:
- **The export's image manifest (rc.2).** An export carries `diagnostics.image_manifest`, the
  image of each view it used. The dataset runner leaves its root at `.`, the dataset folder;
  `vcal run -o` restates it for the folder it writes to (`ImageManifest::rebased`). etendue kept
  `.` in its run folder, where it names the wrong folder. **R1 failed on it:** on `kuka_1` every
  number agreed (max |Δ| 0) and the one string `export.diagnostics.image_manifest.root` differed
  (`.` against the dataset's absolute folder). `etendue real calibrate` now rebases from the
  dataset folder to the run's, and `--export` from the export's folder to the run's. This was in
  the tree since rc.3 (#99); R1 was last run on rc.1.
- **Opt-in models (rc.4, 1.1.0).** A transparent cover over the target (`target.cover` in the
  planar and rig configs, `target_cover` in a manifest), a blur shift of feature centres
  (`target.blur_shift`), ring-centre covariance (`[detector.ringgrid] covariance`), robust rig
  initialisation (`rig.pose_averaging`) and `intrinsics_init.hold_fixed_k1_k2`. etendue sends none
  of them, and its procedures do not offer them (P21's business). `strict` reads them exactly
  where calibration-rs does: a unit test (`calibrate::upstream`) checks each new key passes on
  the workflows that read it and is refused on the others. A default calibration-rs does not write
  back (`rig.pose_averaging = {"kind": "mean"}`, `hold_fixed_k1_k2 = false`) is refused too; the
  test pins that, and `strict`'s documentation says to send only non-defaults.
- `target_cover` is on the manifest (`DatasetSpec`), not on `TargetSpec`, which etendue-scene
  embeds: the schemas do not drift (`emit-schemas --check`, `generate:types:check`).
- The detector stack and the nalgebra split are as above; `check-layering`'s detector list
  (calib-targets, projective-grid, ringgrid) is unchanged.

### Gates

| Gate | Before (record) | 1.1.0 (P24a) | Result |
|---|---|---|---|
| R1 `kuka_1` | 30 / 30 views, mean 0.1347 px, rms 0.1077 px, 0 of 230 298 differ (rc.1) | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | PASS (after the fix; 1 differed before it) |
| R1 `DS8` | 33 / 42 views, mean 0.2582 px, rms 0.2225 px, 0 of 218 273 differ (rc.1) | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | PASS |
| T1 exact | PASS on both (rc.1) | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm (limit 0.05) | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.94–1.11, `DS8` 0.94–1.14 (rc.1) | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials) | PASS (bar 0.85–1.15) |
| P1 (characterisation), planner / split-half | `kuka_1` 0.806, `DS8` 0.899 (rig refined) (P20c2, calibration-rs 0.18) | `kuka_1` 0.837 (view scatter 2.76); `DS8` 0.537 (rig refined and default workflow alike; view scatter 36.9, learnt robot error at its floor) | not a gate |
| G20e (Rust part, `VCAL` set) | identical (rc.1) | real run, twin report and returned report identical; etendue's `result.json` and `vcal run`'s `calibration.json` read back as the calibration, on both | PASS |
| G0.1 wasm parity | 0 mismatches | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 913 346 B | 913 346 B | PASS |

The real-data numbers are aggregates of the public datasets. The numbers compared grow with the
export (rc.2's image manifest, rc.3's fuller diagnostics). Between rc.1 and 1.1.0 `DS8`'s mean
residual moves by −0.0001 px; `kuka_1`'s does not move.

**P1 moves on `DS8`.** P1 is a characterisation since 2026-11-14 (its rows outside 25 % are
printed, not failed), and was last measured on calibration-rs 0.18 (`p20c2_noise_model.md`). On
1.1.0 `kuka_1` reads as before (0.806 → 0.837). On `DS8` the real covariance's view scatter rises
from 25.2 to 36.9 and the learnt robot rotation error falls to its floor, 1e-5 rad (from 7.75e-4
rad; the translation was at its floor, 1 µm, already), so the planner's system σ falls to 1.246 mm
against a split-half σ of 2.319 mm (0.537; it was 0.899). The
releases between (rc.3's stopping rule and refined rig extrinsics in the rig hand-eye, rc.3's
calib-targets 0.17) were not bisected. The model behind P1 is the planner's (P21 may replace its
robot correction with calibration-rs's `discount_view_scatter`), so this is recorded, not acted on.

T2 (printed by T1): `kuka_1`'s real σ / twin std is 1.51–1.78 and the view-scatter variance
factor 2.76, as in `p20_twin.md`; `DS8`'s is 6.7–8.1. T1-laser and the P20d laser rigs were not
re-run.

### Checks

The checks block of `CONTRIBUTING.md`, on this commit:
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo doc`
  (`-D warnings`), wasm32 clippy: clean.
- `cargo test --workspace --locked`: 330 passed, 0 failed, 8 ignored (329 + the new `strict` test).
- `--all-features` clippy and tests per crate (core, scene, kinematics, synth): clean, pass.
- `cargo xtask check-layering` (both manifests), `emit-schemas --check`, `check-file-size`: pass.
- The shell: clippy clean; tests 20 passed, 0 failed, 3 ignored.
- Web: generate:types:check, check:deps, typecheck, lint, format:check, unit tests (studio 116
  passed, 1 skipped; book demos 10 passed) and build pass. Studio e2e: 50 passed, 1 skipped (the
  P22a image test, which needs the git-ignored robot meshes, as in CI). The book demos' build,
  `mdbook build` and their e2e (11) pass.
- The Blender script's tests (6) and `tools/closed-loop`'s (7, on the 1.1.0 wheel) pass.

### Procedure (P24a)

```bash
cargo install vision-calibration-cli --version =1.1.0 --locked --root <scratch>           # vcal
VCAL=<scratch>/bin/vcal cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture   # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture                     # T1, T2
cargo test --release -p etendue-cli --test p1 -- --ignored --nocapture                     # P1
VCAL=<scratch>/bin/vcal cargo test --manifest-path web/apps/studio/src-tauri/Cargo.toml g20e -- --ignored --nocapture   # G20e
```

## Procedure

```bash
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # six examples
etendue calibrate ds/<e> -o <v>/<e>.exact.json                                             # v = rc.3 build (main), 1.1.0 build
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
cmp rc3/<e>.exact.json v110/<e>.exact.json                                                 # likewise .noise.json
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
