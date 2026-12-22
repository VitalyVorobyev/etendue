# etendue roadmap

What a user can do now, what they will be able to do next, and what is deferred. A step is written
as what it lets someone do, and it is done when they can do it. How each finished phase was built
and measured is in [`docs/history/`](../history/): [P0–P19](../history/plan-p0-p19.md),
[P20–P30](../history/plan-p20-p30.md) (references elsewhere to "PLAN.md P<n>" mean those). Gate
results are in [`docs/measurements/`](../measurements/README.md), decisions in
[`docs/adrs/`](../adrs/README.md).

## What works today

- **Design a cell**: cameras with real optics, lasers, rigs, robots, targets, lights, enclosures,
  from a library of components; move any of them in the 3-D view.
- **Program the robot**: jog, teach, plan poses by the calibration accuracy they give.
- **Simulate**: exact ground truth, and photometric renders with blur, a glass cover and a real
  sensor's noise.
- **Calibrate** with calibration-rs and compare with the truth; replay a real calibration in
  simulation.

## The aim now: a tool for trying ideas

The review of 2026-12-22 found that fidelity had outrun use. The renders can be trusted; the path
from an idea ("what if this light were larger?") to an image and a detection is long, spread over
three workspaces and two applications, and most of it starts Blender again. The steps below make
that path short. In order; one pull request each.

| Step | What a user can do after it | State |
|---|---|---|
| 1. Fix the view | Move an element and keep seeing the rest; see lasers the way they fire | done |
| 2. Projects that explain themselves | Open a project and read what it is for and what came out, in plain language | done |
| 3. The Cell workspace | Change the light, the cell and the exposure with the 3-D view and a camera's image side by side; everything about data and calibration is in **Evaluate** | done |
| 4. Try, render, detect | Render one camera in seconds, change the detector's settings on that image, compare attempts | done |
| 5. Instant light changes | Change a light's power, exposure or gain and see the image in a few seconds, without a render; a cell with an enclosure still renders | done |
| 6. Light design in etendue | See a predicted score for the open cell, live, and ask for a better light; see how a target reflects, with polarising films on the light and the camera | done |
| 7. Polarisation in the cell | Put a polarising film on a light and on a camera and render the image through them (ADR 0016) | done |
| 8. The predicted score with films | See the predicted score follow the films; today it says it does not cover them | next |

**Decisions behind it** (the owner's, 2026-12-22):
- One **Cell** workspace replaces Scene, Simulate and Light.
- calib-light's light predictor and search move into etendue as a crate. That reverses the split of
  2026-12-20 (ADR 0013 for light design, and ADR 0014); ADR 0015 says so.
  calib-light's crates stay an active repository.

**How steps 4 and 5 are judged:** the time from a change to the image and the detection, measured on
the six-camera station cell; and a re-mixed image equals a fresh render at the same powers, within
the render's noise.

## Paused until step 8 is done

- More work on the render's noise, and the blur gates still open (G25.x, in the history).
- calibration-rs 1.6.0: adopted when it is released.
- Replacing etendue's copies of calibration-rs's analysis (`residual_map`, `compare_runs`,
  `discount_view_scatter`), and a calibration-rs project as the input of a twin.
- The real station's confirmation of the lighting study waits for real captures.

## Deferred (not planned; do not scaffold)

Motion blur and rolling shutter (on-the-fly capture), a Mitsuba 3 backend, a telecentric
projection model (upstream to calibration-rs first), and collision checking. Also:
- MTF;
- a Monte Carlo sweeps UI;
- OPW branches in wasm and the reach envelope;
- calibration in the browser (calibration-rs optim without `getrandom` and `rayon`);
- `ApertureModel` upstream;
- **What calibration-rs's detectors still lack** (its backlog: DETECT-MARKER-BOARD,
  DETECT-PUZZLEPOLE, DETECT-TARGET-LAYOUT; the rest unfiled). etendue detects around each with
  calib-targets at calibration-rs's release, and drops the workaround when the release has it
  (`one_detection_path.md`):
  - detector configs for the marker board and the PuzzlePole;
  - a target-layout accessor (a target's points as calibration-rs lays them out);
  - a ring-grid layout and codeword accessor;
  - the corner pass as public API (etendue rebuilds the Radon locator, with a test against
    calibration-rs's);
  - `border_bits` in the ChArUco `TargetSpec` (a board printed with a wider marker border goes to
    calib-targets' ChArUco detector).
- **Adopt calibration-rs's target frame** (backlog, the owner's decision of 2026-12-13: etendue's
  frame stays for now). The contracts differ: etendue's target faces +Z with its origin at the
  board's centre and print-down −Y; calibration-rs's real data and calib-light face −Z with +Y
  print-down; calib-targets puts the origin at a board corner. Today the two frames meet in one
  place only, `real/replay/target.rs` (Rx(π) plus a shift, checked to 1e-9 m). Sized at 40–60
  files and 800–1 500 lines: scenes, projects and library cells need a version bump with a
  migration; the ground truth's and the datasets' points change; the gates are re-run. The files,
  by group: `etendue-synth` `board`, `ringgrid`, `target_mesh`, `job`, `laser`, `poses`, `plan`,
  `gt`; the `etendue-scene` documents; `etendue-cli` `real/replay/target` and `detect`; Blender's
  shapes and `convert.py`; the studio's `targets.ts` and `RigView`; `closed_loop.py`; the 13
  example JSONs and the library and project examples; the book's frames and scenes pages; ADRs
  0002 and 0006.

## Publishing

- crates.io: `etendue-{optics,radiometry,scene,kinematics,synth,core,cli}`; `etendue-wasm` publishes only to npm.
  Every library crate is publishable now that calibration-rs comes from crates.io alone.
- npm: `@etendue/wasm` from this repo. The 3D and workbench packages are published from lab-ui
  under `@vitavision/*`. One version train per ecosystem.
- *Status (2026-12-14, v0.4.0):* GitHub release assets (`v0.3.0`, `v0.4.0`) build via `release.yml`,
  including macOS/Windows/Linux desktop bundles and `etendue-cli`. Publishing the workspace crates
  (starting with the leaves, `etendue-optics` and `etendue-radiometry`) to crates.io and `@etendue/wasm` to npm runs separately from
  `release.yml` once `calibration-rs` 1.4.0+ is published and crate tokens are configured.
