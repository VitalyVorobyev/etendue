# P20e: the studio's Real workspace (gate G20e)

The studio's Real workspace (desktop only) twins a real dataset and shows the real run against
its twin, on `etendue real`'s library code. G20e checks that what it shows is what the CLI
reports.

- **Gate G20e** (`docs/pivot/PLAN.md` P20e), set before measuring: on `kuka_1` and `DS8` (public,
  local),
  1. the real run and the twin report the studio's commands keep and return equal the CLI's
     (`etendue real calibrate`, `etendue real twin --trials 20 --seed 0`) **byte for byte** (a Rust
     test on the shared report type, `etendue_cli::real::TwinReport`);
  2. a studio e2e on those reports, with a mocked native layer (CI), reads back every number it
     checks exactly as the CLI wrote it;
  3. the studio e2e suite stays green with the new specs;
  4. a manual desktop smoke, described below.
- Beside the gate: a calibration read from calibration-rs's export (`real calibrate --export`)
  equals the calibration etendue runs, byte for byte, for etendue's own `result.json` and for
  `vcal run`'s `calibration.json`.
- Measured 2026-11-29, Apple M4 Pro, macOS, rustc 1.95.0; calibration-rs 1.0.0-rc.1 (crates.io),
  `vcal` 1.0.0-rc.1 (`cargo install vision-calibration-cli --version =1.0.0-rc.1 --locked`);
  Playwright Chromium on SwiftShader (the e2e configuration). Commit `adde6bf` (branch
  `p20e/studio-real`); the Rust part ran on its tree before a clippy fix that only drops a
  `.clone()` of a `Copy` value in `twin_report.rs`.

## Procedure

```bash
# 1 (and the export read-back); ETENDUE_WRITE_FIXTURES=1 also writes the e2e fixtures
VCAL=$(which vcal) ETENDUE_WRITE_FIXTURES=1 \
  cargo test --manifest-path web/apps/studio/src-tauri/Cargo.toml g20e -- --ignored --nocapture
# 2, 3
cd web/apps/studio && bun x playwright test
```

The Rust test (`src-tauri/src/real_tests.rs`) runs the CLI binary (release, from the checkout)
into `target/g20e/<id>/cli/{real,twin}`, then the functions the shell's `real_calibrate` and
`real_twin` commands run (`calibrate_real`, `twin_real`, in the shell's own build) into
`target/g20e/<id>/studio/`, and compares the files and the returned report's JSON. The shell
returns the report through Tauri's IPC as the same JSON (serde_json writes the shortest
round-trip form of every double; the webview's `JSON.parse` reads it back exactly).

The e2e fixtures (`web/apps/studio/e2e/fixtures/real_twin_{kuka_1,DS8}.json`) are the CLI's
`twin_report.json` of step 1; `real_split_half_kuka_1.json` is the shell's `real_split_half`
answer on `kuka_1`. Every number the workspace's tables show carries the report's value as
`data-value`; `e2e/real.spec.ts` compares them with the fixture's values as strings (JavaScript's
shortest round trip of the double, so equal strings are equal doubles).

## Results

**Verdict: G20e PASS** (all four parts).

### 1. The studio's commands against the CLI — PASS

`g20e_the_studio_twin_report_is_the_clis`, 487 s (the CLI in release; the shell's functions in
the shell's dev profile, dependencies at `opt-level = 2`):

| Dataset | Real run `report.json` | `twin_report.json` (file) | Report returned | Size | Views × cameras | Parameters | Cameras |
|---|---|---|---|---:|---:|---:|---:|
| `kuka_1` | identical | identical | identical | 36 643 B | 30 | 15 | 1 |
| `DS8` | identical | identical | identical | 103 989 B | 96 | 33 | 3 |

The two builds (release CLI, dev-profile shell) produce the same bytes.

**Export read-back** (beside the gate), `report.json` of the run read from an export against the
calibration etendue ran:

| Dataset | etendue's own `result.json` | `vcal run`'s `calibration.json` |
|---|---|---|
| `kuka_1` | identical | identical |
| `DS8` | identical | identical |

So `vcal run` and `etendue real calibrate` calibrate these manifests identically (R1's finding,
seen through the report), and a calibration-rs 1.0 export is twinned exactly as one etendue ran.

### 2. The e2e on the CLI's reports — PASS

`e2e/real.spec.ts`, 5 tests, all pass. On each dataset it reads back, as the CLI wrote them: the
noise model (pixel σ, robot rotation and translation σ, view scatter); per camera the RMS real and
twin, the ratio, both whiteness scores real and twin, the four radial rings; both runs' mean, RMS
and max and their verdicts (`kuka_1` pass / pass, `DS8` warn / warn); per parameter (15 and 33)
the estimate, real σ, twin σ, twin std and distance, and the two ratios computed from them; per
view the real and twin RMS of the first view of every camera; and one arrow per bin with points in
every residual map. It also checks the planner panel on `kuka_1`'s split-half check (planner
0.718 mm, real 0.771 mm, split-half 0.890 mm, ratio 0.81: P20c2's reading), the progress and
Cancel wiring, the export choice, the commands' arguments, the kept-run list, and that a browser
has no Real workspace. The fixtures' JSON is reflowed by `oxfmt` (`bun run format`); the values
are the CLI's.

The twin reports, for the record (public data):

| Dataset | Camera | RMS px real / twin | Ratio | Across the image real / twin | Within views real / twin |
|---|---|---|---:|---|---|
| `kuka_1` | cam0 | 0.1077 / 0.1081 | 1.00 | 2.33 / 0.85 | 1.28 / 0.67 |
| `DS8` | camera0 | 0.2124 / 0.1876 | 1.13 | 2.98 / 0.89 | 20.62 / 0.78 |
| | camera1 | 0.2220 / 0.1858 | 1.19 | 8.66 / 0.82 | 20.69 / 0.76 |
| | camera2 | 0.2326 / 0.1876 | 1.24 | 3.23 / 0.72 | 12.77 / 0.97 |

(T2's picture of `p20_twin.md`, on 20 trials, seed 0.)

### 3. The studio e2e suite — PASS

`bun run test:e2e`: 50 passed (the 45 before and the 5 new). Unit tests: 116 passed, 1 skipped
(`src/real/compare.test.ts` new). The shell's tests: 20 passed, 3 ignored (G20e among them).

## Manual desktop smoke

Not run: the app cannot be driven interactively from this session (`cargo app` and `desktop:dev`
block). What a smoke would do, and what covers each step instead:

1. `cargo app`, Real workspace: the dataset list shows `kuka_1` and `DS8` from
   `local/datasets.toml` (the shell's `real_datasets` on `etendue_cli::real::local_datasets`,
   unit-tested; the e2e checks that an id whose manifest is missing is listed and disabled).
2. **Twin** `kuka_1`: progress "Detecting: n of 30 images", then "Twin trials: n of 20"; Cancel
   stops it (`real::control`'s bridge from calibration-rs's `RunControl`, unit-tested for both
   progress and cancellation; the e2e checks the progress bar, the run surviving a workspace
   switch, and a cancel leaving no report and no error).
3. The report's four tabs show the CLI's numbers (gate parts 1 and 2).
4. **calibration-rs export** with `vcal run`'s `calibration.json`: the same report (the export
   read-back above).
5. **Check the planner**: the split-half check, progress per calibration, kept as
   `split_half.json` (the CLI's `real split-half -o` file; e2e on the shell's answer).
6. Restart, **Twinned before** ▸ `kuka_1`: the report read back from the datasets folder (e2e).
