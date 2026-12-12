# P25a re-runs: G0.1, G2.1, G10, G11 after the exact circle of confusion

P25a changed what `coc_px` returns for a tilted sensor (`4σ` of the exact defocus footprint, in
place of the disc at the sensor's axial position under the image; gate G25.1) and refactored
`PhysicalCamera::new` around `etendue-optics`'s `CameraOptics`. The rules ask for a re-run of every
gate on those paths: the wasm parity and size (G0.1, G2.1), the head (G10.1–G10.3) and the rigs
(G11.1–G11.3), which consume `coc_px`.

- **Before:** `caab095` (origin/main, before P25a). **After:** `d0a3867` (branch
  `p25a/optics-crate`).
- Measured 2026-12-12, Apple M4 Pro, Node 24.20.0 (wasm, release), `cargo test` (debug unless
  stated), both trees built from scratch. Other jobs shared the machine, so the timings are noisy;
  three runs each are given.
- **Result: every gate passes, before and after.** The figures that move are the tilted head's,
  as expected; nothing untilted moves.

## Procedure

```bash
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json      # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c          # G2.1
node crates/etendue-wasm/tests/node/g10_1_head.mjs                     # G10.1
node crates/etendue-wasm/tests/node/g11_3_coverage.mjs                 # G11.3
cargo test -p etendue-core --test head -- --nocapture                  # G10.2, G10.3
cargo test -p etendue-core --release --test rig_coverage -- --nocapture  # G11.2
cargo test -p etendue-scene --all-features --lib stereo                # G11.1
```

and a probe (not committed) that calls the same wasm package on G10.1's head fixture: the head's
map at its as-built setting, at the Scheimpflug setting and at half its tilt, the optimiser with
the tilt fixed and free, the section's depth-of-field lines, and G11.3's ring on 64³.

## Gates

| Gate | Limit | Before (`caab095`) | After (`d0a3867`) |
|---|---|---|---|
| G0.1 wasm = native, bits | 0 mismatches | — | **0** of 219,176 values |
| G2.1 `etendue_wasm_bg.wasm`, gzip -9 | ≤ 1,572,864 B | 923,888 B | **926,412 B** |
| G10.1 `headMap` 64 × 64 (median of 7; 3 runs) | ≤ 30 ms | 1.03, 1.34, 1.29 ms | **1.27, 1.35, 1.26 ms** |
| G10.1 `headSection` | — | 0.57, 1.02, 1.37 ms | 0.89, 0.87, 0.94 ms |
| G10.1 `headOptimise`, square sensor | — | 3.75 ms, 104 iterations | 4.05 ms, 104 iterations |
| G10.2 (`head` tests: hinge, plane on the laser plane, section) | 1e-9 | pass | **pass** |
| G10.3 thin window: optimised tilt off the hinge | ≤ 0.05° | 0.0009° | **0.0000°** (below the print's 1e-4°) |
| G10.3 deep window, square sensor: worst blur | never worse than start | 6.383 px at f/15.28 (start 20.352) | **6.383 px at f/15.28** (identical) |
| G11.1 stereo layout | 1e-12 | pass | **pass** |
| G11.2 overlap against the frusta | ≤ 2 % | 0.681 % | **0.681 %** |
| G11.3 coverage 64³ (median of 5; 3 runs) | ≤ 100 ms | 15.7, 17.3, 22.7 ms | **25.0, 24.1, 34.4 ms** |
| G11.3 voxels seen by 3 / measured | — | 1154 / 1974 | 1154 / 1974 |

G0.1 has no "before" against the new native build: it compares one build's wasm with the same
build's native. G11.3's coverage is about 1.5× slower: every voxel's blur is now the exact
footprint's moments (a square root and a 2 × 2 product) rather than one disc diameter. It stays
under a third of its budget.

## What moves with `coc_px`

Only tilted sensors' blur changes; the head fixture's as-built camera and G11.3's ring are
untilted, and their figures are identical.

| Head (IMX174 + LM25HC at f/4, StingRay at 0.35 m) | Before | After |
|---|---|---|
| As built: max CoC / max blur / mean blur over the 64 × 64 window | 46.117 / 46.132 / 28.521 px | identical |
| At the Scheimpflug setting (−14.131°): max CoC / blur | 0 / 1.1915 px | identical (the laser plane is the plane of best focus) |
| At half the Scheimpflug tilt (−7.066°): max CoC / max blur / mean blur | 9.724 / 9.797 / 4.407 px | **9.894 / 9.966 / 4.431 px** (+1.7 %) |
| Optimiser, tilt free, f/2–16: tilt, focus, f-number | −14.1260°, 0.349996 m, f/2 | −14.1313°, 0.350074 m, f/2 |
| Optimiser, tilt free: worst blur (start 1.1915 px), iterations | 0.5959 px, 634 | 0.5972 px, 823 |
| Optimiser, tilt fixed (square sensor) | f/14.79, 0.339964 m, 6.2478 px | identical |
| Section's depth-of-field lines at the Scheimpflug setting (points) | 41 near, 41 far | identical |
| Ring of 3 on 64³: seen by 1 / by 3 / measured | 15582 / 1154 / 1974 | identical |

- At half the Scheimpflug tilt the old first-order disc underestimated the blur by up to 1.7 %,
  in line with G25.1's 3.9 % RMS (σ) at ≤ 5°.
- With the tilt free the optimiser now lands 0.0001° from the hinge (before 0.005°), on a worst
  blur 0.0013 px (0.2 %) larger, after more iterations: at f/2 its objective is flat to about a
  thousandth of a pixel around the hinge, and the Nelder–Mead stops at another point of that
  plateau. It never ends worse than its start (G10.3).
