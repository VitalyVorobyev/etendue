# etendue roadmap

The live plan: the current phase, what is proposed next, and what is deferred. Phases P0–P19 are
done; their plans, tickets and gates are in [`docs/history/plan-p0-p19.md`](../history/plan-p0-p19.md)
(the original pivot handoff). References elsewhere to "PLAN.md P<n>" for n ≤ 19 mean that file.
Gate results are in [`docs/measurements/`](../measurements/README.md), ADRs in
[`docs/adrs/`](../adrs/README.md).

## Done

| Phases | What | Gates |
|---|---|---|
| P0–P5 | package family, scene schema, kinematics and baking, web packages, geometric synthesis, Blender backend, closed loop and laser | all pass; G4.2 a characterisation; the image-level loop's gate is an open decision |
| P6 | design overlays and egui retirement | waived, folded into P10/P11 |
| P7 | authoring (rigs, printed targets, motion, sphere poses, laser images) | pass |
| P8–P13 | live editing, physical cameras (ADR 0008), heads, rigs, robot jogging, native calibration | pass |
| P14–P18 | component bank, cell builder, procedure bank, simulation lab, pose planning | pass |
| P19 | consolidation; release 0.3.0 (2026-11-13) | — |
| P20a–P20d2 | real data (below) | R1, T1 pass; P1 retired; T1-laser pass on the frozen-rig stage, joint open |
| — | calibration-rs 1.0.0-rc.1 from crates.io, no sibling checkout (2026-11-28) | every gate re-run, unchanged ([record](../measurements/calibration_rs_1_0.md)) |
| — | calibration-rs 1.0.0-rc.3 (2026-12-03) | CI gates, G0.1, G2.1 pass; results move within their limits ([record](../measurements/calibration_rs_1_0_rc3.md)) |
| — | calibration-rs 1.1.0 (2026-12-11) | CI gates, G0.1, G2.1 pass; the examples' reports are byte-identical to rc.3; R1, T1, G20e pass once a kept export's image root is rebased (P24a) ([record](../measurements/calibration_rs_1_1_0.md)) |
| P22a | robot self-occlusion in the ground truth, the generator and the planner (below) | G22a pass |
| P22b | stripe radiometry and SNR for exposure and laser-power planning (below) | G22b pass |
| P20e | the studio's Real workspace: a real dataset (or calibration-rs's export of its calibration) against its twin, and the planner's split-half check (below) | G20e pass |
| P23 | studio gaps: narrower re-renders, drafts kept, one kernel-error display, units; `export` and `project check` in the studio; URDF `<mimic>`; byte-stable robot build (below) | G23.1–G23.7 pass |
| — | calibration-rs 1.2.0 (P26a, 2026-12-13) | CI gates, G0.1, G2.1 pass; the examples' reports are byte-identical to 1.1.0; R1, T1 pass; the distortion-aware ring-grid pass exposed; G24.4 re-measured off and on: still FAIL on the three-camera rig ([record](../measurements/calibration_rs_1_2_0.md)) |
| — | calibration-rs 1.3.0 (P26b, 2026-12-13) | CI gates, G0.1, G2.1 pass; the examples' reports are byte-identical to 1.2.0; R1, T1 pass; a run kept with 1.2.0 must be calibrated again ([record](../measurements/calibration_rs_1_3_0.md)) |
| — | calibration-rs 1.4.0 (2026-12-16) | CI gates, G0.1, G2.1 pass; the examples' reports are byte-identical to 1.3.0; R1, T1 pass; calibration-rs's own default corner localizer for a chessboard and a PuzzleBoard is now the saddle point, which moves a real chessboard run's numbers (R1's two datasets: mean reprojection 0.135 → 0.124 px and 0.258 → 0.202 px); a run kept with 1.3.0 must be calibrated again ([record](../measurements/calibration_rs_1_4_0.md)) |
| — | calibration-rs 1.5.0 (2026-12-17) | CI gates, G0.1, G2.1 pass; six examples' reports byte-identical to 1.4.0; R1 bit-identical, T1 passes; a laser line on the pattern under a clear cover (`laser_scatter = pattern`, the truth's laser apexes) closes G5.3, which 1.4.0's top-face reading failed; the single-camera hand-eye takes the stated cover, so the covered ring-grid example and a head's hand-eye over a cover now pass ([record](../measurements/calibration_rs_1_5_0.md)) |
| P26b | one detection path: `etendue detect` through calibration-rs's detectors, calib-targets directly only where they do not reach (marker board, PuzzlePole, a ChArUco border other than 1 bit); one calib-targets in the lock; the old corner settings through 1.3.0's refiners; the PuzzleBoard on the saddle point | every kind's corners and calibration as before, bit for bit, or better (the PuzzleBoard, 5× nearer); no gate changed ([record](../measurements/one_detection_path.md)) |
| P27 step 1 | real rigs as library components: `etendue real station`, a rig's units as built (library version 3), the nominal inspection ring, the laser assembly check (below) | G27.1 pass ([record](../measurements/g27_station_rigs.md)) |
| P27 step 3 | the station rendered: `etendue station import` (calib-light's station document), a soft-edged light table (`edge_taper`), a display's pixels, a laser frame's own exposure, the nominal long-range ring; three sensors under one static light, each in its own working range | G27.2 pass ([record](../measurements/g27_2_soft_table.md)); one station serves all three ([record](../measurements/station_design.md)) |
| P24a–d | calibration-rs 1.1.0; renders as an absolute photometric simulation: scene photometry, the camera equation, the light table, surfaces and covers; `etendue real replay` (below) | G24.1–G24.3 pass; G24.4 (revised 2026-12-12, rotation and translation restated 2026-12-13, both judged without the reference camera's principal-point turn) pass on `kuka_1`, the six-camera coded dataset and the three-camera rig with the distortion-aware pass on; fail on the three-camera rig with it off (translation, both targets) |

### P24 — Renders as an absolute photometric simulation of a real cell

**Why.** A render was a picture of the right geometry with made-up light. P24 makes it a
measurement: radiance from a physical light and surface, through the lens and the sensor, to
digital numbers, so that a real cell's images can be predicted, and a real calibration replayed
under light it did not have.

- **P24a — calibration-rs 1.1.0** (#105). CI gates, G0.1, G2.1 pass; R1, T1, G20e pass
  ([record](../measurements/calibration_rs_1_1_0.md)).
- **P24b — scene photometry** (#104): surfaces (white and black reflectance, a specular
  interface, a cover), lights with a shape and a power, in the scene documents.
- **P24c-2 — the camera equation** (#106): `etendue render --photometric`, a sensor part behind
  the lens, radiance to electrons with the falloff, automatic exposure. **G24.2 pass** (worst
  0.023 % on renders).
- **P24c-1 — the light table, materials and the cover in the render** (#107). **G24.1 pass**
  (worst 0.072 %); **G24.3 pass** ((i) 0.0303 px at 256 samples, (ii) +0.01 %).
- **P24d — `etendue real replay`** (#108). A real run's calibration
  rebuilt as a scene (cameras as calibrated, the manifest's board in calibration-rs's target
  frame, the robot as its recorded poses, ADR 0003 amendment), lit by a light table and a cell
  file (`PhotometricCell`, `examples/cell_table*.json`), rendered photometrically (each camera a
  thin lens of its calibrated focal length, `optics::equivalent`), written as a calibration-rs
  dataset and calibrated the way the real data was (`real calibrate --config/--device-spec`,
  the cover per `--cover-model`). `replay_report.json`: levels, contrast and detections per
  camera, the calibration against its truth, the real run's residuals.
  - **G24.4** ([record](../measurements/g24_4_replay_closure.md)), revised on 2026-12-12 by the
    owner's decision after the first measurements (the original gate and verdicts kept in the
    record): (i) the replay calibrated from its true pixels recovers its truth (≤ 1e-3 px, mm;
    ≤ 1e-4°); (ii) with the detector, reprojection ≤ 0.1 px and the hand-eye within
    max(0.1 mm, 3σ_t) and max(0.01°, 3σ_r), σ the pose set's hand-eye error under the detector's
    random error (its repeatability across two renders); the rest of the detection error is
    bias. **(i) PASS** on all (1e-7 to 1e-8). **(ii) PASS** on `kuka_1` (0.087 mm, 0.0017°) and
    the six-camera tilted rig, re-measured eye-in-hand (0.024 mm, 0.0043°; its coded dataset
    0.066 mm, 0.0037°, original gate); **FAIL** on the three-camera rig, on bias: 0.293 mm with
    large rings (27 σ_t), 0.0181° with small (12 σ_r). The cause: calibration-rs 1.1.0 fits ring
    centres photometrically without the camera's distortion, which pulls large rings on a
    strongly distorting lens towards the principal point (0.086 px RMS at 40 px rings; 0.004 px
    with the distortion zeroed). The owner's remedy: smaller rings on such lenses
    (calibration-rs's backlog).
  - **calibration-rs 1.2.0's distortion-aware pass** (P26a; `[detector.ringgrid.distortion_aware]`
    in `real calibrate --config`, carried by the replay, the first pass in the report), on the
    same rendered closure images: the ring centres 0.082–0.089 → 0.026–0.027 px (large) and
    0.042–0.046 → 0.021–0.022 px (small) of their truth, focal lengths 0.82 → 0.20 px and 0.42 →
    0.16 px, rig position 0.24 → 0.036 mm and 0.13 → 0.032 mm; the hand-eye rotation stays over
    the limit (0.0167°, 0.0149°): (ii) still FAIL on both. The six-camera coded dataset: 0.059–0.063
    → 0.021–0.022 px, focal lengths 0.46 → 0.08 px, hand-eye 0.067 mm, 0.0039° → 0.014 mm,
    0.0066°: PASS both ways. 3.7–5.4× the calibration's run time. The gated rotation, worse on
    two of three, is the reference camera's principal-point error: the rig's frame is cam0's,
    and its δc turns the rig by δc/f; removed, 0.0015–0.0031° is left in every row, off and on.
    With the option the large rings' cam0 principal point is 0.24 px off (0.06 off), the worst
    camera's 0.175 px (0.352). Held at their truth (characterisation), the large rings' hand-eye
    with the option is 0.0004°, 0.039 mm.
  - **G24.4 (ii)'s rotation restated (2026-12-13, by the owner's decision after the
    measurements; the revised gate and its verdicts kept in the record):** the hand-eye rotation
    is judged on the principal-point-invariant rotation error, the hand-eye rotation error with
    the turn (δcy/fy, −δcx/fx) of the reference camera's principal-point error removed (a
    first-order correction, `real::replay::principal_point`), against max(0.01°, 3σ_r); the raw
    rotation is reported, not gated; the translation criterion is unchanged. `replay_report.json`'s
    closure judges it so. Re-evaluated on the kept 1.2.0 calibrations without re-rendering and on
    `kuka_1` re-run: invariant rotation 0.0015–0.0031° everywhere; **(ii) PASS** on `kuka_1`, the
    small rings (off, on) and the six-camera coded dataset (off, on); **FAIL** on the large rings,
    off and on, on the translation (0.292 mm; 0.123 mm, almost exactly the 0.0167° raw rotation ×
    the 0.42 m lever arm: with the turn removed 0.029 mm, not gated). The six-camera plain grid is
    not re-evaluated (no kept output).
  - **G24.4 (ii)'s translation restated (2026-12-13, by the owner's decision after the rotation's
    numbers; the earlier wordings and verdicts kept in the record):** the hand-eye translation is
    judged, like the rotation, with the reference camera's principal-point turn removed
    (`handeye_invariant_mm`), against max(0.1 mm, 3σ_t); the translation as calibrated and the
    rig position are reported, not gated. Re-judged on the same kept calibrations: **(ii) PASS**
    on `kuka_1` (0.087 mm), the six-camera coded dataset (0.067, 0.014 mm) and the three-camera
    rig with the distortion-aware pass on (large rings 0.029 mm, small 0.032 mm); **FAIL** on the
    three-camera rig with it off, both targets, on the translation: large rings 0.263 mm and small
    rings 0.135 mm, the focal lengths' bias (rig positions 0.243, 0.127 mm). The small rings off
    passed under the previous wording (0.059 mm as calibrated, the rotation's and the position's
    errors partly cancelling) and fail now.
  - **Open items from P26a:**
    - **The three-camera rig fails G24.4 with the distortion-aware pass off** (both targets, on
      the translation without the turn: 0.263 and 0.135 mm) and passes with it on.
    - The non-radial detection error left through the lens on renders (0.011 px tangential RMS;
      0.002 px on ideal images of the same views, measured outside this repository) moves that
      principal point: its cause not investigated; the repeatability (σ) of detections through
      the lens not measured.
    - The twin refuses a distortion-aware run (its views would need the second pass's
      detections); `real replay` refuses one whose second detection kept other views than its
      plain detections (it checks the views against the result's images).
    - The studio shows neither the first pass nor the option.
  - The six-camera rig is eye-in-hand: its first rows, measured on an eye-to-hand calibration
    (the bench entry's mode, wrong for it), are superseded; so is the characterisation below,
    which the cover study re-measures. With the right mode the coded dataset converges; the only
    calibration-rs issue left is the wrong mode's 4e20 px instead of a typed failure.
  - Characterisation (no gate, superseded by G24.5), the six-camera rig in
    `examples/cell_table.json` on the eye-to-hand truth: with no cover, Michelson 0.57,
    detections 0.025 px; under the 1.6 mm clear cover the calibration failed at Zhang's
    initialisation (256 samples): a prediction for P24f.
- **P24f — the cover study** (`p24f/cover-study`, in review). **G24.5** (characterisation, no
  gate; [record](../measurements/g24_5_cover_study.md)), on the six-camera rig's eye-in-hand
  truth with the light table fixed to the rig: no cover, 0.7 and 1.6 mm clear, 1.6 mm anti-glare,
  calibrated with the cover ignored, stated and estimated; the coded dataset bare and under
  1.6 mm clear. Test-only harnesses (`real::replay::{glare, recalibrate, geometry,
  repeatability}`); a report note for a covered cell under 1 024 samples, and
  `cell_table_cover.json` at 1 024; the book's [replay page](../../book/src/replay.md) and the
  cover's glare geometry in the camera-equation page.
  - With the cover stated or estimated every cover calibrates as well as the bare target;
    ignored, it costs up to 2.7 px of focal length and 6 to 24 times the hand-eye angle. A
    clear cover costs features in the table's mirror image (43 % of the target here; 66–67 %
    found against 72 % bare). Anti-glare loses none and had no misassigned view.
  - P24d's failure under the clear cover is the plain ring grid's anchoring, not render noise:
    where the mirror image's edge crosses the anchor dots, one view anchors wrongly in 3 of 10
    renders at any sample count, and one such image wrecks the rig hand-eye (calibration-rs
    screens no such image; whether that is an upstream item is the owner's call). The real cell
    had no table under its cover. The coded ring grid (no anchor) under the same cover: no
    gross detection in 120 images, calibrated as bare.
  - **Open items from P24f:**
    - `placement: auto` for an eye-in-hand rig: today it refuses, and the cell needs an
      explicit `{"frame": "rig", "pose": …}`; proposed, the table at the station pose in the rig.
    - In 15 of 95 views (two cameras) the replay's renders anchor no grid where the real images
      gave about 300 rings, in every cell, the closure included; the cause is not identified.
    - **Open decision (owner):** whether calibration-rs should screen a whole-image
      misassignment of a plain grid before the joint solve (one such image is not screened
      today); no upstream issue filed.
  - The biased "direct" cover transport was prototyped and dropped: 10 % low on the paper after
    its exact n² correction.
- **P24e — the studio's replay panel** (#109): the Real workspace's Replay view, a real run replayed
  under a light table from the studio.

### P22a — Robot self-occlusion

- *Status (2026-11-29):* done (`p22a/self-occlusion`, `docs/measurements/g22a_occlusion.md`).
  `etendue_synth::occlusion` tests each target point against the meshes the renderer draws (every
  robot link's visual GLB, every scene part), posed at the capture: a BVH per mesh, the segment
  from the camera's entrance pupil to the point (and from the laser to a stripe point). A hidden
  point is `blocked` in `gt.json` (v4, with the `occluders` tested) and in no observation; the
  sphere generator counts only unhidden points; the planner and `system_error` leave hidden
  sightings out. On by default (`--no-occlusion`); a mesh not built is not tested, with a warning.
  `@etendue/wasm` `setOccluder`, `occluderFrames`, `blockedTarget`; the studio loads the robot
  meshes into its session, and the Images view marks hidden corners. A calibration view with no
  four board points in general position is left out (the arm can leave three in a row).
  - **G22a(1):** analytic box shadows, 5 043 points, all as the closed form.
  - **G22a(2):** 1 889 sightings of `eye_in_hand_ur5e` and `eye_to_hand_ur5e`, 244 blocked, all
    agreeing with Blender's object-index pass. **Finding:** those two examples and
    `rig3_laser_ur5e` were already partly blocked; their ground truth disagreed with their renders.
  - **G22a(3):** G18.1/G18.2 unchanged (1.04, 1.05). From `rig3_laser_ur5e`'s candidates without
    occlusion (three blocked), 16 planned poses with occlusion: no blocked view, measured /
    predicted 0.98; the planner without occlusion picks a pose one camera sees 37 % of.
  - G0.1 0 mismatches (with an occluder probe), G2.1 904 KB.

### P23 — Studio gaps

- *Status (2026-11-29):* done (`p23/studio-gaps`, `docs/measurements/p23_studio_gaps.md`). The
  P19g leftovers and the smaller gaps of "Next" (items 5 and 6 of 2026-11-28):
  - **Re-renders** (G23.1): the Motion workspace followed the playhead from inside the App at
    20 Hz, re-rendering the whole studio during playback in every workspace; it now follows it
    only while jogging, and the step at the playhead only in Motion. Playback re-renders the App
    2–4 times in 3 s (from 12–19), an Optics slider drag 0 times (from 28): the Optics head and
    the Rigs rig are drafts outside the App (`state/draft.ts`), each pane subscribing.
  - **Drafts** (G23.2): the head and the rig are kept per project in local storage and come back
    after a reload; a stored draft of another shape is dropped.
  - **Kernel errors** (G23.3): `KernelError` in a pane, `toastFailure` after an action, both
    through `describeFailure`, replace 19 hand-built displays in five styles.
  - **Units** (G23.4): `src/units.ts` formats every figure with a unit (84 hand-rolled sites
    before, 0 after); exposures read in µs everywhere, a laser's waist distance in mm in the
    Library as in Optics.
  - **`export` and `project check`** (G23.5): Tauri commands on the `etendue_cli` library; the
    export's four files equal the CLI's byte for byte; File menu items in the desktop app only.
  - **URDF `<mimic>`** (G23.6): mimic joints in FK, the Jacobian and IK, not degrees of freedom;
    FK against a closed form within 1.1e-15; floating, planar and spherical joints are still
    refused, by name. G1.1 and G1.2 unchanged.
  - **Robot assets** (G23.7): `build.py` wrote the building machine's cache path into the igus
    ReBeL URDF; mesh URIs are `package://` again, and a build from another cache path leaves
    `git status` clean.

### P22b — Stripe radiometry and SNR

- *Status (2026-11-29):* done (`p22b/radiometry`, `docs/measurements/g22b_radiometry.md`).
  `etendue-core` follows a head's laser stripe from the laser's power to electrons in the peak
  pixel (uniform line, Gaussian beam across it, Lambertian surface square to the central ray,
  entrance-pupil collection, the pixel's share of the blurred stripe, QE at the laser's
  wavelength, shot, dark and read noise, full well) over the window, and gives the exposure or
  power a target SNR needs and those that saturate. Sensor parts gain `qe_curve` and
  `dark_current_e_per_s`. `@etendue/wasm` `headStripeMap`, `headStripeSummary`; the studio's
  Optics workspace maps SNR and signal, shows saturation and applies the recommendations. Book:
  "Stripe radiometry and SNR". G22b: three hand calculations within 6e-11, scaling exact to
  1.5e-16, recommendations within 2.3e-16, G0.1 0 mismatches, G2.1 856 KB.

### P20 — Real data: a simulated twin of a real calibration

**Why.** Every result so far is synthetic. The planner predicts σ, the sim lab measures scatter,
and the detectors are checked on renders. None of it says how a real cell behaves: the real
detector's noise, whether the camera model fits the real lens, whether the planner's σ holds. P20
calibrates real datasets and builds each one's **twin**: the same cell, the same robot poses and
the same seen points, simulated. The differences between the real calibration and its twin are
where etendue's simulation is wrong. (User decisions of 2026-11-11: a real-data track after P19,
and the twin first.)

**Data.** calibration-rs's real datasets with robot poses, described by its `dataset.toml`
manifests:
- `kuka_1`: public, one camera on a KUKA arm, a chessboard, 30 poses;
- `DS8`: public, three cameras on a Denso arm, 42 poses;
- `scheimpflug_rig` and `rtv3d`: private. Each is six Scheimpflug cameras with lasers, eye-to-hand,
  ChArUco, with real laser images.

**Private data.**
- A dataset is named by id in a git-ignored `local/datasets.toml` (id → manifest path).
- Committed measurements may name a private dataset and give aggregate numbers only: reprojection
  error, σ, ratios, verdicts.
- Images, robot poses, calibrated parameters and paths never leave the machine.
- Gates on private data run locally. CI runs the public ones where it can (`kuka_1` is in
  calibration-rs's LFS).

**Steps** (one PR each):

- **P20a — Calibrate a real dataset.** `etendue real calibrate <id | dataset.toml>`.
  - It runs calibration-rs's dataset runner (`calibrate_dataset`: detection, cached, then the
    manifest's workflow) and reports what a run without truth can: residuals per feature and per
    view, σ, the quality verdict, and the views the runner rejected, with reasons.
  - It is kept as a run, like a synthetic one, and `Report` gains a "no truth" form.
  - **Gate R1:** on `kuka_1` and `DS8`, the report's estimates and residuals equal calibration-rs's
    own run of the same manifest (the same code: any difference is etendue's).
  - *Status (2026-11-13):* done (`p20a/real-calibrate`). `etendue real calibrate <id |
    dataset.toml> -o <folder>` keeps a run (config version 2, `real` naming the manifest) with the
    detection cache in `<folder>/.detections`. R1 passes bit for bit on both datasets
    (`docs/measurements/p20a_r1.md`); it runs locally (`tests/r1.rs`, ignored), not in CI. R1
    found one difference, fixed: the per-feature errors are now calibration-rs's own.
- **P20b — The twin.** From a real calibration, `etendue-synth` builds a `GroundTruth` directly:
  - the calibrated cameras, rig and hand-eye as the truth;
  - the manifest's target as calibration-rs lays it out;
  - the real robot poses;
  - in each view, exactly the points the real detector found.

  No scene or robot model is needed, since a real cell's robot may not be in the library.
  Observations get noise at the level the real residuals imply (calibration-rs's `noise`), and
  the twin is calibrated with the same workflow and config, N trials.
  - **Gate T1:** the twin recovers its truth on exact data (the G5.1 limits), and its scatter over
    trials matches its predicted σ (std/σ within 15 %, as G17.1).
  - **Characterisation T2** (`docs/measurements/p20_twin.md`), real against twin, per camera:
    - residual RMS ratio;
    - residual whiteness: spatial structure across the image, and per view;
    - the real σ against the twin's scatter;
    - the real result's distance from the twin's estimate, in σ.

    A ratio near 1 with white residuals means the noise model and camera model hold. Structure
    means a model error, and its shape says which.
  - *Status (2026-11-13):* done (`p20b/twin`). `etendue real twin <run> --trials N -o <folder>`
    builds the twin (`etendue-synth::twin`; the views are the runner's input rebuilt from the run's
    detection cache), calibrates it with `auto` (the runner's workflow at its defaults) and keeps it
    as a run (config version 3, `twin` naming the real run, `gt.json` beside it). T1 passes on
    both: exact, and scatter judged as G17.1 (a rig's trials refine `cam_se3_rig`): `kuka_1`
    0.94–1.11, `DS8` 0.93–1.14. **Finding:** with the default rig hand-eye, which holds
    `cam_se3_rig`, `DS8`'s cx σ is understated (std/σ 1.21, 1.18, 1.92), G17.1's finding on a real
    pose set. T2 (`docs/measurements/p20_twin.md`): `kuka_1` RMS ratio 1.01 but mild spatial
    structure (2.3 against the twin's 0.7); `DS8` ratio 1.14–1.27, strong within-view structure
    (13–21 against 0.8–0.9), an outward radial residual at the JAI cameras' edges (k3 held), and
    view scatter 25 (real σ 5× the twin's). CI runs a twin of `closed_loop_ur5e` (`tests/twin.rs`);
    T1 on real data is local (`tests/t1.rs`, ignored).
- **P20c — The planner on real poses.** The P18 planner's σ for the real pose set (from the
  twin), against the real covariance and a split-half check on the real data: calibrate two halves
  of the views, and the difference of their estimates against √2·σ.
  - **Gate P1:** the planner's system σ is within 25 % of the split-half estimate on `kuka_1` and
    `DS8`. The bar is set after T2, and recorded as measured if it is mis-set.
  - *Status (2026-11-13):* measured (`p20c/planner-real`); **P1 fails on both, in opposite
    directions** (`docs/measurements/p20c_planner.md`). `etendue real split-half <run> -o <file>`
    predicts the planner's σ on the twin (`etendue-synth::plan::predict`, the real run's pixel σ
    and its robot pose error as a prior the planner marginalises), and pools the halves'
    differences over 10 splits. On the twins' own white observations the split-half σ reads 1.00
    (`kuka_1`) and 1.18 (`DS8`) times the planner's (±20–40 % per draw), and calibration-rs's σ is
    the planner's within 4 %. `kuka_1`: planner 0.46 mm, split-half 0.89 mm (0.52): the planner is a
    lower bound under view-correlated error, by about √(view scatter) = 1.67 (0.77 mm, within
    15 %). `DS8` (rig refined): planner 4.24 mm, split-half 2.02 mm (2.10): its system σ is the
    robot pose prior's (0.17 mm with exact poses), and the halves agree better than random robot
    errors of the size calibration-rs estimates would allow, while its intrinsics scatter 5× their
    planner σ. The bar is not re-set; CI checks the machinery on the `closed_loop_ur5e` twin
    (`tests/twin.rs`), P1 is `tests/p1.rs` (local).
  - **Decided (user, 2026-11-14):** P1's failure is merged as a finding. The bar stays at 25 % and
    P1 is judged again after P20c2.
- **P20c2 — The planner's noise model from real data.** P1 showed the planner's white-noise
  model is wrong on real cells in two ways. P20c2 fixes both, then judges P1 again with the same
  bar, splits and datasets.
  - **View-correlated error (`kuka_1`):** the planner gains a per-view error term. Its size is
    learnt from a real run's residuals: the T2 view scatter, or a per-view random pose offset
    fitted to them. The planner's σ then includes it. On synthetic twins it must stay what it is
    today: G18 and the CI twin test do not move.
  - **Robot pose σ (`DS8`):** check calibration-rs's estimated robot pose error, which is about
    2 mm per view, against what the data allows. The halves agree better than that error would
    permit. If calibration-rs's estimate is wrong, the fix is an upstream calibration-rs PR (ready
    for review; the user merges), and etendue adopts it at the next calibration-rs bump.
    Until then the planner takes the pose σ the data supports, documented.
  - **Gate P1** (unchanged): the planner's system σ is within 25 % of the split-half estimate on
    `kuka_1` and `DS8` (rig refined).
  - *Status (2026-11-14):* done (`p20c2/noise-model`). **P1 is retired as a gate (user decision,
    2026-11-14)**: with 30–42 views, a split-half estimate moves by 0.2–0.3 from one draw to the
    next and cannot resolve 25 %. It is kept as a characterisation: planner / split-half
    `kuka_1` 0.52 → 0.81 (agrees); `DS8` 2.10 → 0.90 or 0.63 depending on which run's `k`
    (unresolved) (`docs/measurements/p20c2_noise_model.md`). No more tuning of P1. `etendue_synth::plan::NoiseModel::learnt` takes a
    real run's pixel σ, robot pose error and view scatter `k`:
    - **Per-view term:** calibration-rs's view scatter (its delete-one-view jackknife on the run's
      residuals), each view's information divided by `k`. On `kuka_1` it brings every parameter
      group's split-half ratio to 1.0–1.3; a per-view pose jitter (equivalently a larger robot
      σ, which the calibration absorbs the same way) matches the system σ at 2× the robot σ but
      leaves the intrinsics 1.7–2× under. Off (`k = 1`) everything synthetic is bit for bit as
      it was; `scenario plan` is unchanged.
    - **Robot pose σ (`DS8`):** etendue reads calibration-rs's estimate correctly (rad, m, σ per
      gripper axis, right-multiplied, as `apply_robot_delta`). calibration-rs's
      variance-component estimate (`vision-calibration-optim` `problems/robot_poses.rs:209–265`
      at v0.18.0, the redundancy at lines 219 and 251) takes each correction's pixel part at its
      white size; with view-correlated residuals it is `k` times larger, and the excess is counted
      as robot error. Taken out (`Prediction::robot_prior_under_view_scatter`), `DS8`'s 1.65e-3
      rad / 2.05 mm becomes 7.7e-4 rad / the 1 µm floor; `kuka_1`'s barely moves. The
      calibration-rs fix (the same correction inside the estimate) goes upstream, with a synthetic
      view-correlated case that shows the bias.
    - **Sensitivity:** the correction rests on calibration-rs's own assumption that `k` inflates
      every direction alike. With the rig-refined calibration's `k` (37 against the run's 25) it
      removes all of `DS8`'s robot error and P1 reads 0.63.
- **P20d — Laser rigs.**
  - etendue's stripe detector (`detect/laser.rs`) becomes a `LaserPixelExtractor` for the dataset
    runner, so the private rigs' laser images calibrate their planes.
  - *Scope (user decision, 2026-11-14):* value first, no fine-tuning; the twin's laser moves to
    P20d2.
  - *Status (2026-11-14):* done (`p20d/laser-rigs`, `docs/measurements/p20d_laser.md`). `etendue
    real calibrate` passes `detect::laser::StripeExtractor` to the runner, so the laser topologies
    calibrate; the report gains each camera's plane and stripe residuals. A real laser image has no
    board image, so the extractor scans the manifest's axis and keeps only long continuous chains
    as thin as the stripe (`detect::laser::chained`): without it 7–22 % of the pixels were the
    board's dim light beyond the stripe's ends. `scheimpflug_rig` and `rtv3d` are one dataset (a
    symlink). Its laser stage ran on a v0.18 copy of its manifest and of its rig hand-eye export
    (an older calibration-rs's format) in `local/`. All 20 views, 0.66–0.85 px stripe RMS, and the
    planes agree with calibration-rs's reference run (its own extractor, the same upstream) to
    0.16–0.51 mrad and ≤ 6 µm. CI: `tests/laser_extractor.rs` (the extractor on `laser_ur5e`'s
    analytic stripes over a dim checkerboard).
- **P20d2 — The twin's laser.** The twin gains the laser: the real run's planes, and its stripes
  at the real poses, where the real extractor found them.
  - **Gate T1-laser** (no real data: the private rigs' paths are lost, and no public calibration-rs
    dataset has a laser): synthetic laser calibrations stand in for the real run. (a) exact: the
    twin recovers its planes within 1e-6° and 5e-6 mm; (b) noisy: each plane's std over 200 trials
    within 15 % of its predicted σ (`d` and the normal's two components across it).
  - *Status (2026-11-29):* built (`p20d2/twin-laser`, `docs/measurements/p20d2_twin_laser.md`).
    `etendue real twin` reads `rig_laserline_device` and `rig_handeye_laserline` runs
    (calibration-rs 1.0 exports); `etendue_cli::real::twin_of` twins any export with the views it
    took. Each real stripe pixel becomes the nearest point of the true stripe
    (`etendue-synth::twin::laser`), stored as the laser-stripe ground truth. A
    `rig_laserline_device` twin is calibrated by that stage on its truth as the frozen rig. Plane
    parameters join `param_stats` and `versus`, beside the stripe residuals.
    - **`rig_laserline_device`** (the private rigs' stage): T1-laser **passes**, planes to 6e-13°
      exact, std/σ 0.97–1.09.
    - **`rig_handeye_laserline`** (joint): T1-laser **fails** on the normal, as calibration-rs's
      findings, not the twin's (its stripes are on its planes to 1e-12 m). (a): the joint solve
      stops at its convergence tolerance (1.2–1.7e-6 px, as T1's real twins), planes 1.0–1.9e-5°
      (within G5.3 by 500×). (b): 1.17–3.73 on the normal, cx, cy and the hand-eye rotation
      alike (`d` 0.99–1.06): the joint covariance holds `k3`, `p1`, `p2` at the noisy warm start's
      values, P20b's held-rig finding in the joint solve. Upstream fix proposed: refine `p1`, `p2`
      in the joint stage.
  - **Open decision (user):** the joint solve's T1-laser bars (keep, or (a) at G5.3 as T1 exact
    uses G5.1), and the upstream PR. The private rigs are re-run with the commands in the record
    and `book/src/cli.md`.
- **P20e — Studio.** Open a dataset by id, calibrate it, and show the real report beside its
  twin's: residual maps, σ, verdicts.
  - *Scope (2026-11-29):* what calibration-rs 1.0.0-rc.1 supports. Its project format and its
    run-comparison and residual-map APIs are on its unreleased main only, so the reframed P20e's
    "calibration-rs project as input" and P21 wait for its next release (see "Next").
  - **Gate G20e** (set before measuring): on `kuka_1` and `DS8`, the numbers the studio shows are
    `etendue real twin`'s report bit for bit: a Rust test of the studio's commands against the
    CLI (local data), and a studio e2e on the CLI's reports with a mocked native layer (CI); the
    studio e2e green with the new specs; a manual desktop smoke described in the record.
  - *Status (2026-11-29):* done (`p20e/studio-real`, `docs/measurements/g20e_studio_real.md`).
    G20e **passes**. The studio's Real workspace (desktop only) picks a dataset by id or folder,
    calibrates it or reads calibration-rs's export of it (`etendue real calibrate --export`, new:
    `vcal run`'s `calibration.json` reads back as etendue's calibration byte for byte), twins it
    with progress and Cancel, and shows the twin report: noise model, per-camera residuals and
    whiteness, per-parameter estimate and σ against the twin's σ and scatter, verdicts, per-view
    residuals and residual maps. The planner panel runs `real split-half` on the dataset's poses.
    `etendue real twin` now writes the report it shows (`twin_report.json`,
    `etendue_cli::real::TwinReport`, `schemas/real_twin.schema.json`). Planning *new* poses for a
    real cell is not offered: it needs the cell's robot model and candidates, which a dataset does
    not carry.

**Not in P20:** real-image import into a scene (the twin needs none), and robot models for
real cells.


### P25 — One optics and blur model, and blur in the images

**Why.** A study (P25) compared etendue's blur model with real calibration data from four
workspaces (etendue, calib-light, calibration-rs, vision-guidance):
- The book turned a blur diameter into σ by 1/2.355. calibration-rs's detectors report the
  covariance of a best-fit Gaussian PSF including the pixel (`PointBlur`), about 0.27·c on a
  defocus disc whose second-moment σ is 0.25·c; Airy's best-fit σ is 0.42·λ·N_w.
- Real cameras need pupil magnification 2.2–3.0 to put the plane of best focus right; with
  m_p = 1 it is 13–20° off. `PhysicalCamera` refused the compound tilts real cameras have.
- The tilted circle of confusion was first order (6.5 % RMS, 12–15 % max at 15°).
- Renders are pinhole: the replay over-detects, mostly for want of blur.
- Three workspaces kept their own copy of thin-lens depth of field. The owner decided on one
  home: a leaf crate extracted from `etendue-core::optics`.

- **P25a — one optics and blur model, in its own crate** (`p25a/optics-crate`, in review).
  `crates/etendue-optics` (nalgebra and libm only; ADR 0012): the lens and pupils, the tilted
  sensor, the plane of best focus, the exact defocus footprint (second moments and centroid, in
  closed form, any tilt and m_p), Airy as σ = 0.42·λ·N_w, the pixel's 1/12, and the blur budget
  in the detectors' vocabulary, `Σ = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I`.
  The pupil is filled uniformly (closed form), by an isotropic point source or by a Lambertian
  surface (`PupilWeighting`; a quadrature exact to rounding). The crate converts the focus
  distance between the datum, the front principal plane and the entrance pupil, and calibrated
  against physical tilt (exact about one axis; about both, the camera's skew as the error, at most
  1.3e-2 of f over 15°/1°, m_p 0.5–3). Its API is the crate root, its growing types
  `#[non_exhaustive]`. `etendue-core` keeps the calibration-rs bridge and re-exports it;
  `PhysicalCamera` no longer dereferences to its optics. A compound tilt behind m_p ≠ 1 has
  optics and blur; its pinhole stays refused (a skew no frame removes). The book's blur page
  states the vocabulary. **G25.1 pass**, every weighting (σ 2.3e-12 max, centroid 2.5e-12 px,
  focus plane 9.0e-15; the old circle of confusion 13.7 % RMS, 47.6 % max as σ;
  [record](../measurements/g25_1_psf_model.md)); G0.1, G10, G11 re-run
  ([record](../measurements/p25a_rerun.md)).
- **P25b — image blur in the replay** (`p25b/image-blur`, PR 1 in review). A per-pixel PSF from
  `etendue-optics` (the defocus footprint's moments and centroid, Airy, the camera's floor),
  applied in linear radiance to the remapped sensor image before the sensor model; depth analytic
  from the target plane, from the Z pass elsewhere (occluders by the Z pass). The kernel is the
  footprint's shape (a projective disc, moments made exact), drawn by a polar rule through the
  Keys cubic (moments exact at every sub-pixel phase), scattered at the coarsest supersampling
  level that resolves it. Its reference: pupil sampling, each pupil sample a homography of one
  sharp render (exact for a planar target). `etendue-synth::blur` (`BlurCamera`, `PsfField`,
  `BlurOperator`, `blur::reference`); the photometric document's `blur`; the replay cell's
  version 2 `blur` (each camera keeps its calibrated projection, `blur_optics`). Blur off is byte
  for byte. The frame's margin is rendered and blurred with it. **G25.2 fails on the detector
  criteria** (as first stated; restated twice on 2026-12-13, PASS in every judged case, below) in 28 of 72 cases at 4× (the images within 0.31 % of the contrast of the exact ones
  over the whole frame, 1.09 % at 2×; the replay's default is 4×, 1.6 s per 720×540 image; centres up to 0.016 px on a coded ring grid and
  0.027 px on a chessboard, mostly at σ 4 px and 15°, and sets differing by marginal features),
  **G25.3: k not a constant** (1.05–1.37 over σ and target; defocus-only
  tables for the boards within 0.6 % RMS up to 5°, not wired in;
  [record](../measurements/g25_2_blur_operator.md)). **G25.4 pass** (Cycles' depth of field, σ
  within 0.58 %, a systematic excess; [record](../measurements/g25_4_cycles_dof.md)); **G25.6
  pass** (|c| ≤ 0.014; [record](../measurements/g25_6_blur_shift.md)). PR 2 (`p25b/real-blur`, in review): `etendue real blur`
  fits each camera's pupil magnification, focus, tilt azimuth, one detector ratio and the floor from
  a real run's measured blur. `real replay --robot-poses corrected` uses the calibration's corrected
  robot poses (the 14 px twin offset). `placement: auto` now places an eye-in-hand rig's table at
  its station. The G25.5 comparison reads a replay against its truth.
  **G25.5 fails** on the six-camera rig ([record](../measurements/g25_5_real_blur.md)):
  - plain dataset, four replay arms (first render; no specular; the calibration's cover; recorded
    poses): every arm fails. Median σ fails on 1–2 cameras (−7 to −12 %), counts on 4–6 cameras
    (to −91 %), maps on all (per view least 0, pooled 0.25–0.88); per-feature 0.10–0.20 px at the
    corrected poses passes at 0.2 px and fails at 0.15 px on 3–4 cameras (0.10–0.28 px at the
    recorded poses). The detector anchors no grid in 58–65 of 114 blurred replay images (18 real);
    the cover arm loses the most.
  - coded dataset: σ median −2.1 to +3.7 %, counts −1 to −5 % pass; per-feature 0.21–0.27 px and
    maps (per view 0.52–0.86, pooled 0.83–0.85) fail.
  - focus plane: with the azimuth free, agreement by construction (not tested); at the calibrated
    tilt the lens model's plane is 2.8–13.3° from the free plane on every camera: fails.
  - in-focus rigs: the three-camera rig's median σ +5.1 to +6.2 % fails on all three cameras, and
    its map correlation (pooled 0.82–0.91) on 2 of 3; `kuka_1` passes.

  The detector ratio differs between the two patterns: under shared optics the coded k is higher
  by +0.027 to +0.133 per camera (1.9–5.8 view-clustered standard errors). At equal σ cameras 1–3
  need the same k on both, cameras 4 and 5 do not.
  - **Open items from P25b PR 2:**
    - The plain board's lost views (cameras 0, 1, 4, 5): not specular light, not the cover, not
      the origin dots' contrast. Where only the replay loses a view its dots appear 13–16 % wider
      than the real ones, and at equal dot contrast or width the real images still anchor far more
      often. The sharp replay loses the same 8 views on cameras 1 and 4 with every ring rejected.
      Not settled; nothing filed upstream until it is.
    - The real images are lit by a light tied to each camera (3.3–4.1× brighter toward the bottom
      of every image); the cell's annulus lights them evenly. Not modelled.
    - One k per camera does not hold across patterns on cameras 4 and 5. Above 4 px the model
      under-predicts the real σ by 0.13–0.30 px, against 0.04–0.09 px for the detector on the
      model's images. The tilt azimuth turn of 3–14° is not explained.
    - The replay's detector ratio on its renders differs from the assumed one (plain 1.106–1.122
      against 1.138, coded 1.211–1.221 against 1.147); the fitted floor holds the detector's own
      minimum, which the replay adds again.
    - A covered blurred replay takes its blur depth from the cover's top face, 1 mm nearer than the
      image the lens sees.
    - calibration-rs should export the corrected robot poses (its export states the per-view
      deltas only) or its `se3_exp`: etendue applies the deltas with a mirror of the crate-private
      function (`real/twin/robot.rs`).
  - **Open items from P25b PR 1:**
    - G25.2's detector criteria restated by the owner (2026-12-13, after the measurements; the
      gate table above, the original text in the record) and re-measured on calibration-rs 1.2.0:
      first **FAIL** in 22 of 72 cases at 4×, 21 on (b) against the noise floor (residuals at most
      0.0049 px), 1 on (d). (b) and (d) restated again the same day (residual RMS ≤ 0.01 px: the
      floor shrank as the images agreed; median σ within 5 %, G25.5's tolerance) and re-judged from
      the kept run: **PASS** in all 68 judged cases at 4× (worst residual 0.0067 px; worst median
      σ 3.64 %, plain ring grid, 15°, far, σ 1 px); 4 coded cases not judged (no stable feature).
      At 2× the image criterion still fails (47 of 72); 4× is the replay's default.
    - G25.3: FAIL and open: no constant detector ratio exists; the ratio is fitted per camera from
      a real run (P25b PR 2) and judged by G25.5.
    - On a 15° sensor at σ 2–4 px, chessboard corners keep a translation along the tilt against
      the reference (−0.0016…−0.0032 px focused beyond, +0.0027…+0.0029 px before; floor
      ≈ 0.0005 px); its source is not settled.
    - G25.6: cam_right's |c| is about 3× the centroid-only prediction (0.0137 against 0.0043);
      the source is not found.
    - G25.4: Cycles' σ exceeds the production σ by 0.5–0.6 % systematically (1.0052, 1.0058;
      standard error ≈ 0.0002), inside the gate; not explained.
- **P25c — release** of the crate and the blur (etendue's version train). 0.4.0 breaks
  `etendue-core`'s optics API (the CHANGELOG lists it): `PhysicalCamera` without `Deref`
  (`optics()`), `plane_of_best_focus` infallible (a `FocusPlane`), `tilt()` → `physical_tilt()`,
  `#[non_exhaustive]` lenses and results with builders, `CardinalPoints` without `sensor`.
- **P25d — calib-light and vision-guidance adopt the crate.** calib-light-physics's
  `defocus_coc_px` / `effective_psf_*` become adapters over it (its focus reference is the lens,
  `e = 0`); `vg-sim` bumps its pins and takes per-pixel depth of field (its F41).

**Gates (owner-approved, 2026-12-12; G25.2's detector criteria restated by the owner on
2026-12-13, after the measurements, (b) and (d) again the same day, the earlier text kept in its
record).**

| Gate | What | Threshold | Status |
|---|---|---|---|
| G25.1 | Model vs pupil trace | σ 1 % RMS, 3 % max; centroid 0.002 px; focus plane 1e-9 | pass |
| G25.2 | Production blur vs pupil-sampling reference on a ring grid | image difference 0.5 % of contrast (the whole frame, at 4×), unchanged; per case, over the features stable on the reference (neither unstable nor marginal): (a) the centre differences' common shift (the translation of an affine fit) ≤ 0.005 px, (b) their residual RMS after the fit ≤ 0.01 px, (c) identical detection sets, (d) detector σ within 5 % (median); a case with nothing stable to judge is reported, not counted; *first restated* (b) ≤ 1.5 × the detector's noise floor, (d) 2 %; *originally* centres 0.005 px per feature, same detection set, σ 2 % | PASS as restated (2026-12-13, calibration-rs 1.2.0, re-judged from the kept run): all 68 judged cases at 4× (worst residual 0.0067 px, worst median σ 3.64 %); 4 coded cases not judged (no stable feature). First restatement: FAIL, 22 of 72. As originally stated: FAIL, 28 of 72 |
| G25.3 | Detector constant per target kind | ±0.02 | FAIL and open: no constant detector ratio exists; the ratio is fitted per camera from a real run (P25b PR 2) and judged by G25.5 |
| G25.4 | Untilted Cycles depth of field vs production σ | 3 % | pass |
| G25.5 | Real σ field | per-camera median ±5 %; per-feature RMS 0.15–0.2 px | FAIL (2026-12-13): six-camera plain median −1.0 to −4.7 % on 5 cameras, −11.8 % on one; coded per-feature 0.208–0.271 px; three-camera rig medians +5.1 to +6.2 %. Per-feature plain 0.106–0.189 px: passes read as ≤ 0.2 px, fails 0.15 px on 4 of 6. Every plain replay arm (no specular, cover, recorded poses) fails too |
| G25.5 | Real focus plane | 2° from the blur-fitted plane | Not tested with the azimuth free (agreement by construction); FAIL at the calibrated tilt (2.8–13.3° on every camera of both datasets); the replay's free plane 0.0–0.1° from the real one |
| G25.5 | Real detection | per-camera count ±10 %; per-view map correlation ≥ 0.9 | FAIL: six-camera plain counts −2.7 to −90 % (views lost), map r per view least 0, pooled 0.26–0.88; coded counts −1.0 to −4.9 % (pass), map r per view 0.52–0.86, pooled 0.83–0.85; three-camera rig pooled 0.82–0.91. Every plain replay arm fails; 58–65 of 114 blurred plain images anchor no grid (18 real) |
| G25.6 | Ideal-optics blur shift c | ≤ 0.02 | pass |

**Open, not gated.** The origin of the measured blur shift c (20–60× the ideal-optics value, of
constant sign); the floor's origin (lens or display); the f-number, which only `k_d · A` fixes.
One candidate is now sized: a point near the lens fills the pupil unevenly (by solid angle), which
moves the blur's centroid by `Δ/σ ≈ (3/4) (f/N) sin θ / L` for a point source at field angle θ
and distance L (`(f/N) sin θ / L` for a Lambertian surface facing the lens): about 1.5e-3 for
16 mm at f/8, 0.3 rad, 0.3 m; up to 3.7e-2 only on G25.1's widest, closest points (f/2 at half
the focus distance). It points along the field direction and changes sign across the plane of
best focus, so on its own it is neither large nor of constant sign for a small-aperture
close-range camera.

## Now: P27 — The calibration station on the real rigs

**Why.** The station that calibrates the three-camera rig and the six-camera six-laser rig (one
static light table, a robot presenting an e-paper display under a cover) was studied on invented
geometry: cameras posed by look-at with arbitrary roll, a flat sensor, a made-up ring grid. The
real six-camera rig is built so that each laser's line runs along its camera's image rows and the
six planes close a hexagon around the rig's axis; a station study that does not have that is of
another device. P27 puts the calibrated rigs, the real targets and a designed light into one
scene, renders it, and shows it in the studio. calib-light designs the light; etendue renders and
verifies. The objective is a good calibration with a buildable setup over the required volume
(a cylinder of radius 150 mm, 50 to 300 mm ahead of the pupils, target tilt up to 24°), with
degradation tolerated near its border, not formal coverage.

**Steps.**
1. **Real rigs as library components** (done). `etendue real station` writes a kept real run's
   rig as a library rig with its units as built, in the rig's symmetric frame, with lasers from
   calibrated planes; `ring6_laser` and `ring3` are the public nominal twins; the laser assembly
   is measured by `etendue-core::assembly`. Gate G27.1.
2. **Light design in calib-light**: the rig components and pose sets imported; static candidates
   (diffuser table, indirect bowl, direct ring, polarised) judged by predicted detection and
   ring-centre bias per camera and pose; output a station document and a bill of materials.
3. **Rendered proof and target choice** (done; [record](../measurements/station_design.md)):
   photometric renders of the station at each rig's true resolution, with blur; `detect` and
   `calibrate` against the truth; a sweep of ring-grid pitches on the display's pixel grid; the
   twin check against the real images. For it: `etendue station import`, a target's `display`,
   a laser frame's own exposure (`laser_frame`), and a third sensor, the nominal long-range
   ring `ring6_laser_long`.
   - **Working ranges.** A sensor is judged in its own range, not in the station's whole
     envelope: the six-camera six-laser sensor from 75 to 175 mm (stated by its owner; counted
     from the pupils' plane, the housing's front not being recorded), the long-range ring from
     175 to 275 mm, the three-camera rig where its focus holds (rendered 100 to 300 mm).
   - **One light for all.** The soft-edged table, static and all on, serves the three sensors;
     only exposures differ. The six-camera sensor is the weakest (80 % of its whole markers,
     against 96 and 98 %), limited by its focus and the marker size, not by the light.
   - **Ring centres as the real runs take them** (correction of 2026-12-16): the renders are
     detected with photometric centres (`--ringgrid-centers photometric`); the first version's
     ellipse centres made a +0.14 px v bias and 0.28 px reprojection on the six-camera sensor
     (now none and 0.06 px). The twin reproduces the real noise floor, not its structure:
     pupil walk, PSF asymmetry and the display's bow and marker errors are not simulated.
4. **Studio**: a camera wall beside the 3-D scene, the scene's lights as viewport lights, lasers
   clipped to the working range with the stripes on the target, real ring-grid codewords, an
   Illuminate view of the imported station.

**Gates.**
- **G27.1** (step 1; [record](../measurements/g27_station_rigs.md)): on the nominal ring, over its
  working range, every stripe within 1° of its camera's image rows at the stripe's point nearest
  the principal point and in the image; the six lines a regular hexagon (sides within 1 %) centred
  on the axis. CI runs it. A real rig's component is measured the same way locally: its stripe
  angle is gated at 1°, its polygon is reported (it is as built).
- **G27.2** (step 3; [record](../measurements/g27_2_soft_table.md)): the recommended table has
  soft edges, so `LightShape::Annulus` takes an optional `edge_taper` (raised-cosine ramps at
  both edges, calib-light's profile; absent, a uniform ring). Its rendered irradiance against
  the analytic integral (`radiometry::annulus_taper`), G24.1's set-up and 2 %: **pass**, worst
  0.047 %.
- Steps 2 to 4 state their other gates when they start.

**Open.**
- A rig as built is placed by the CLI and scripts; the studio's cell builder still expands a
  library rig's layout only (step 4).
- With stated optics a calibrated camera's two focal lengths become their geometric mean: a
  physical camera with square pixels has one. Behind a pupil magnification other than 1 a tilted
  sensor gives two, but `PhysicalCamera` refuses a compound tilt there, and the calibrated tilts
  are compound.

## P28 — Ambient light and the white cell

**Why.** The light table mirrors in a clear cover: a camera sees the ring's image on the black
ink, which the glare criterion (`radiometry::mirror`, P27) measures and the soft edges only
soften. The light of the world is not only the table's, either: until now a uniform ambient was
a render setting (`--ambient`, the studio's `DEFAULT_AMBIENT`), not part of a scene. A candidate
that removes the mirror image instead of managing it is a matte white 1 × 1 × 1 m cell, the
robot inside, lit indirectly by LED strips on all its surfaces, so that the light reaches the
target from everywhere at once (a uniform veil, with no edge for a detector to find). It is
studied at 405 nm (the lasers and cameras; white paint reflects only about 0.56 there, PTFE or
BaSO₄ 0.9 and more) and at 525 nm, comparing wall materials without tuning to either. The
cell's size is also less than the light table's ring.

**Steps.**
1. **Ambient in the scene** (this change). `SceneSpec::ambient` (radiance in W/(m²·sr), uniform
   over the sphere, a colour; absent, none; no version bump, the field is optional as the
   taper was). A photometric render takes it as the world (`--ambient` and a replay cell's
   `ambient_radiance` override it; a picture render keeps its 1); the studio's photometric renders
   take it instead of 1; the glare criterion adds `π·L` to the target's irradiance and
   `R(θ)·L` to the cover's veil (tier 3 only; a uniform veil has no edge); the studio draws it
   with the lights and has one row for it.
2. **An enclosure as a scene entity** (done). `SceneSpec::enclosures` (`EnclosureSpec`: the
   interior `size_m`, the origin at the centre of the floor, a matte `reflectance` below 1,
   `faces` to change or open single ones; optional, no version bump); the strips are `area`
   lights, which emit their `power_w` as radiant watts, one-sided and Lambertian (measured). A
   robot and a part take an optional `reflectance`. The render builds the walls and follows the
   diffuse bounces they need (`render.diffuse_bounces`, for 1e-4 of the walls' light: 179 at
   ρ = 0.95, where the 8 of other photometric renders lose 63 %). The reference is
   `etendue_core::radiometry::radiosity` (closed-form view factors, exact direct light, a
   bounded Jacobi solve), on a scene through `etendue_synth::cell`. The studio draws the cell.
   The glare criterion (`radiometry::mirror`) was **not** extended to a cell: it is built on
   flat emitters' footprints, and a cell's veil is the walls' radiance along each mirror ray,
   which the radiosity gives directly (`Radiosity::seen`, `irradiance`); `etendue glare` and the
   studio's Reflections state that an enclosure is not judged. Step 3 works from the radiosity
   and the renders.
3. **The study** (done; [record](../measurements/g28_white_cell.md), a characterisation):
   uniformity of the target's irradiance over the working volume with the robot inside, the
   veil the cover shows, the LED power for a wall material at 405 and 525 nm, against the
   table's. **Finding: the premise does not hold.** The covered target reflects 4 % of a bright
   surround everywhere (veil 0.38 of the white level, contrast 2.2:1 at 405 nm), and it
   mirrors the sensor's housing against the bright floor, an edge five times the table's; on
   renders the cell detects and calibrates as the table does (six-camera sensor 80.3 % against
   80.4 % of whole markers), for 2.6× (PTFE) to 4.4× (BaSO₄) the table's power at 405 nm (48×
   with TiO₂ paint). Recommendation: keep the soft table; a closed cell, if wanted for other
   reasons, needs a dark floor round the sensor where the target's mirror looks. The cell's
   frames are rendered in a uniform-world surrogate (the full cell's path-traced noise is 20×
   the sensor's at 256 samples), checked against the full cell. **Re-judged in P29**
   (2026-12-21, [record](../measurements/p29_white_cell_rejudged.md)): this tested one cell; the
   white cell is not rejected on accuracy (see P29 step 4).

**Gates.**
- **G28.1** (step 1; [record](../measurements/g28_1_ambient.md)): (a) a Lambertian target of
  reflectance ρ under ambient only renders at ρ·L within 2 %; (b) under a clear cover
  (n 1.52), near normal incidence, the veil on a black patch is Fresnel's R·L within 2 %
  (the cover is a slab open below, so one interface and no inter-reflection: the expected value
  is the single face's). Status: see the record.
- **G28.2** (step 2; [record](../measurements/g28_2_enclosure.md)): a rendered cell against a
  radiosity solve: the walls' radiance and the target's irradiance within 3 % at a wall
  reflectance of 0.56, 0.90 and 0.95 (an empty closed 1 m cell, four cove strips; the centre of
  each face and two small cards). Status: see the record.

## P29 — Renders that can judge an illumination set-up

**Why.** The noise in a photometric render is the path tracer's, not the sensor's. Under a
cover the pattern was lit only along caustic paths, which next-event estimation cannot sample
(15 % per pixel on white paper at 256 samples, against the sensor's 0.66 %), and the white
cell's light arrives after many bounces (20× the sensor's noise at 256 samples). The twin of a
real calibration reproduces its noise floor, not its residual structure. The objective is a
reprojection error below 0.1 px for the three-camera and the six-camera six-laser rigs, on renders
realistic enough to rank illumination set-ups against each other.

**Steps.**
1. **Light through the cover by next-event estimation** (1a, done; [record](../measurements/g29_1_cover_shadow.md)).
   `RenderSettings::cover_light` (`next_event`, the default, or `caustic`, the reference):
   camera rays still refract and see the cover's mirror image; shadow rays and rays leaving the
   pattern cross its top face in a straight line weighted by Fresnel's transmittance and `1/n²`,
   the internal reflection stays a mirror, the sides refract; the pattern's specular layer is
   widened to what straight light must meet. Russian roulette spares the first four bounces,
   and the light table is cut into 16 bands, a tapered one with one material per band.
   **G29.1: FAIL as set, on both parts.**
   - Levels: black under the table at 24° is +1.02 % against the 1 % limit (the specular layer's
     remap at an oblique view). The other clear rows are within 0.83 %.
   - Noise: 0.19–1.0× the sensor's at 256 samples on the station's frames, against the 1/3
     limit. Meeting it would take about 2 300 samples per pixel.
   - The laser frame's stripe and depth views match the caustic render's within the render's
     own noise.
   - 1b. **The enclosure by final gather:** bake the walls' radiance, render the walls as
     emitters. Done: every pose bakes its walls' maps (15.6 mm texels, every bounce traced,
     then one gather) and renders the walls as emitters of them; the default for an enclosure
     (`--enclosure-light`), brute force kept as the reference. **G29.2: (a), (b) PASS, (c)
     FAIL as set.**
     - Levels: G28.2's cases within 1.54 % of the radiosity (the ceiling at ρ 0.56, as G28.2's
       brute-force render); the furnished cell within 0.81 % of 16 384 samples.
     - Noise: 0.91–1.64× the template sensor's at 256 samples (0.47–0.82× the real cameras'),
       15–25× quieter than brute force; about 6 300 samples would meet 1/3. Most of the black's
       variance is the cover's veil, sampled as a random branch at camera rays.
     - Gather 10–17 s a pose; a frame 9–15 s after it.
   - 1c. **`etendue real noise`:** the real pixel noise, measured from captures.
   - 1d. **The measured sensor, white render noise, the noise gates re-judged** (done). The owner
     decided (2026-12-19): apply the matched sensor values; judge a render's noise against the
     measured real noise, by a restated criterion (the image's total noise at most 10 % above
     the real camera's: render σ ≤ 0.46 × the real σ at the same level, at 256 samples, white
     and black; the 1/3-of-template criterion stays in the records with its FAIL); target
     calibration-rs 1.5.0 as it is. Done:
     - the station documents take the measured readout (`etendue station import --sensor`);
     - supersampling 2 by default (CLI and the studio's final frame);
     - a camera ray at a clear cover split into its mirror and its refraction (two view layers,
       summed), levels unchanged;
     - a blur's margin derived when not stated.
     **G29.1 (b) and G29.2 (c) PASS as restated** (0.04–0.23× and 0.25–0.39× the six-camera
     cameras' σ); both still FAIL as first set, and G29.1 (a) still reads +1.04 %. Not done: blur
     entries in the generated station documents (the station document gives no lens or focus, and
     its camera ids are not the scene's), and blur in a replay by default (the twin's gates were
     measured sharp). The laser frames' noise is not resolved (0.53–0.71× the model).
2. **The cell editable in the studio**, with a white floor.
3. **Blur:** 3a a studio control for the blur and its preview; 3b a study of the PSF's
   asymmetry and the pupil walk; 3c the production model. **3c deferred** by the owner's
   decision (2026-12-19) to target calibration-rs 1.5.0 as it is, with no upstream work.
4. **The station's arms rendered again** with all of it (done;
   [record](../measurements/p29_station_realistic.md)). The four arms (soft table; white cell, white
   floor; the cell with a dark disc; white kit) on both rigs, the fitted real lenses, the measured
   sensor, 256 samples, two full renders each (a third cancelled for its cost; no sensor-only
   re-roll path exists), reduced pose sets (8 and 6 poses).
   - **Mean reprojection below 0.1 px in every arm**: three-camera 0.017–0.021 px, six-camera
     0.056–0.078 px. The table is best on both rigs; on the six-camera rig A < B90d < B90 < C90,
     every pair resolved over the seed scatter.
   - **The reprojection hides the model's error**: 0.065 (three-camera) and 0.090 px (six-camera)
     per axis against the truth, in every arm. calibration-rs's photometric ring centre is biased
     toward the image centre by the lens distortion (∝ marker size²), and the calibration absorbs
     it. calibration-rs 1.5.0's `detector.ringgrid.distortion_aware` brings the model error to
     0.017–0.020 / 0.056–0.062 px; the real runs do not use it (a decision for the owner).
   - The render's own noise is 1–8 % of the image's variance. Supersampling 2 is about 80 % of a
     frame's time and moved the noise-free centre error by 0.002 px on two poses (untested on a
     full arm).
   - **Distortion-aware ring detection** (done; [record](../measurements/p29_distortion_aware.md)).
     The owner's decision (2026-12-20): wire it if it is the recommended procedure for the real
     set-up. Verdict: recommended with conditions for the three-camera rig (calibration-rs keeps
     it opt-in; on the real captures the centres move as the pull predicts and the rig's two
     targets agree in focal length, 0.60 → 0.04 px; the hand-eye rotation is not improved; about
     5× the run time); not shown on the six-camera rig's real captures, whose two targets disagree
     far beyond the pull (principal point 2.5 px, hand-eye 0.28°) with or without it: **open**,
     find what differs between those two calibrations. `etendue calibrate --distortion-aware` and
     a procedure's `distortion_aware` run calibration-rs's own second detection around etendue's
     procedures, off by default; on step 4's renders it reproduces calibration-rs's run (model
     error 0.015–0.018 / 0.064–0.072 px). Turned on in the station's procedures and the
     three-camera real configurations (local); the six-camera real ones stay plain.
   - **The white cell re-judged** (done; [record](../measurements/p29_white_cell_rejudged.md)).
     The ranking above is of the residual; the white cell had been tried in one implementation.
     Six idealised arms (where the LEDs sit, the kit's colour, the floor), then serviceable
     set-ups with the machine in the render and a 150 mm service keep-out, six-camera rig, one
     seed. The light changes the centre error after affine (soft table 0.048 px, cells
     0.063–0.099 px, set by the cover's veil), not the model against the truth (0.089–0.091 px
     plain, 0.059–0.062 px `distortion_aware` in every set-up). **The soft table stays the
     recommendation**: luminous r 160–420 mm (buildable outer 360 mm), 30 mm below the pupils,
     13.0 W (10.0 W buildable). **The white cell is not rejected on accuracy**; it loses on centre
     error, power (32–88 W at walls of 0.90) and the walls' reflectance (167–712 W at 0.56).

**Gates.**
- **G29.1** (step 1a; [record](../measurements/g29_1_cover_shadow.md)): on G24.3's set-up, against
  the converged caustic render (4096 samples, two seeds), the white and black levels under the
  clear cover within 1 %, under the light table and under ambient only, level and tilted 24°
  (the anti-glare cover reported); render noise at 256 samples at most 1/3 of the sensor's
  (station IMX287 template) at white and black, from two seeds of a noise-free 16-bit render.
  **Status: FAIL as set** (2026-12-19). Levels: black at 24° under the table is +1.02 %. Noise:
  0.19–1.0× the sensor's, so about 2 300 samples per pixel would be needed. **Noise restated by
  the owner** (2026-12-19, step 1d): render σ ≤ 0.46 × the real camera's (six-camera law; the
  three-camera reported). **PASS**, 0.04–0.23×; levels re-run with the split, +1.04 %, FAIL.
- **G29.2** (step 1b; [record](../measurements/g29_2_final_gather.md)): a rendered enclosure by
  final gather within 3 % of the radiosity solve on G28.2's cases and of a 16 384-sample render
  on the furnished cell (target white and black, a wall seen directly, the veil); its noise at
  256 samples at most 1/3 of the sensor's (station IMX287 template), white and black, from two
  seeds of a noise-free 16-bit render. **Status: (a), (b) PASS, (c) FAIL as set** (2026-12-19).
  Levels within 1.54 % (radiosity) and 0.81 % (brute force). Noise 0.91–1.64× the sensor's, so
  about 6 300 samples per pixel would be needed. **(c) restated by the owner** (2026-12-19, step
  1d): render σ ≤ 0.46 × the real camera's. **PASS**, 0.25–0.39× the six-camera cameras'; (b)
  re-run with the split, worst −0.82 %, PASS.

## P30 — Illumination optimised on the computed light field

**Why.** The owner wants to optimise a cell's illumination interactively and by search, without
a Blender render per trial: compute the light field and iterate. Every live estimate so far left
out the light a white cell's walls return (the exposure meter, the glare criterion's contrast),
while the radiosity of a matte box lit by strips was validated against Blender (G28.2, G29.2)
but not reachable from the studio. Blender stays the confirmation of a chosen set-up.

**Steps.**
1. **A cell's light field computed live** (this step). `etendue-synth::light_field`: per camera
   and planar target at a pose, the target's irradiance (direct from every annulus and area
   light, from the walls of the solved enclosure, ambient), the veil mirrored in its cover (the
   strips' mirror images, the walls', the ambient light's), the print's white and black toward the
   camera through the cover, the contrast with the veil; min, median and max. The enclosure is
   solved once per set-up of its box and strips (`cell::CellSetup`), the walls' irradiance exact
   on a 5 × 5 lattice over the pattern and bilinear between. The glare criterion's contrast tier
   takes the walls (`mirror::evaluate_in` with a `Surround`; without one bit for bit as before).
   The wasm session keeps the solve (`solveCell`, `lightField`, `cellPatches`, `cellIrradiance`;
   `mirrorGlare` with the frames). The studio meters the walls' light, draws each wall at its
   computed radiance, counts the walls in Reflections and reads each camera's irradiance (direct
   / walls) in its tile. Measured: a solve on G28.2's 16³ patches takes **about 470 ms** in wasm
   (Node, the release build; 8³: 33 ms), so the studio solves after a commit settles (250 ms), not
   on a slider tick, and keeps the last solve while one is due; moving a robot or a camera does
   not solve again; a light field is 2–3 ms a view. On `examples/white_cell_ur5e` (strips facing
   the ceiling) the card on the floor had no light at all in the live numbers; with the walls it
   takes 5.93 W/m² (median; 5.88–5.95 over it), all from the walls, its white 1.10 W/(m²·sr)
   through the cover, and the walls' veil (0.073 W/(m²·sr), twice the black's radiance) brings
   its contrast from the print's 30.2 to 6.3–10.7 (min–median) at the first capture; 6.2 at worst
   over the captures. Left out: nothing shades anything (the robot, the rig and the targets
   neither shade the walls nor take their light: the empty cell's light, an upper bound; G28.2
   note 3), matte walls, only `area` lights bounce, only the first enclosure; `etendue glare`
   still reports an enclosure as not judged.
2. **A light score per view**: levels in DN from the measured sensor (P29 step 1d), saturation,
   signal-to-noise, the predicted centre noise; gated against P29 step 4's renders.
3. **Editors**: the strips, the enclosure's size, a floor region with its own reflectance.
4. **Named variants of a cell** with a score table, and their renders kept side by side.
5. **Search on the light field**: vary chosen parameters, rank, apply; Blender only to confirm.

**Closed (2026-12-20).** The illumination search is closed by [P29's exposure and pitch
checks](../measurements/p29_exposure_and_pitch.md): on the six-camera rig the markers found are set
by blur relative to the pattern's pitch, not by light (2.5× exposure finds fewer; a 6 mm pitch finds
80 % against 69 %). Light-design tooling lives in calib-light (its `docs/illumination_concepts.md`
and `docs/measurements/cell_yield_refit.md`); etendue judges its results.

## Next (proposed 2026-11-28, awaiting the user's decision)

**Where etendue stands.** calibration-rs 1.0 owns the real-calibration workflow: projects, run
history, seeds, the dataset runner, `compare_runs`, `residual_map`, `discount_view_scatter`,
and its own Calibration Studio. What only etendue does is cell, optics and rig design; robot
kinematics and motion; synthetic data with ground truth (analytic and rendered); the pose
planner; the simulation lab; and the twin of a real calibration. The proposal keeps etendue on
that side: it reads calibration-rs's runs as input, and it does not grow a second
real-calibration workflow.

**Feature gaps, by value to a user.**
1. ~~Real data is CLI-only~~: the studio's Real workspace (P20e) twins a dataset or calibration-rs's
   export of its calibration. A calibration-rs *project* as input is not done; the project
   format is released (crates.io since 1.0.0-rc.3; etendue pins 1.1.0).
2. The private laser rigs' twins are not re-run (their paths are lost); the joint laser solve's
   σ is understated upstream (P20d2).
3. ~~The ground truth and the planner ignore the robot's self-occlusion~~ (P22a). Collisions are
   still not checked.
4. No MTF (radiometry and SNR landed in P22b).
5. ~~P19g's UX leftovers~~ and ~~`export` and `project check` in the studio, URDF `<mimic>`~~:
   done in P23. Floating, planar and spherical URDF joints are still refused.

**Proposed phases.**
- **P21 — Adopt calibration-rs 1.0's analysis, delete etendue's copies.** *No longer waits on a
  release:* `compare_runs`, `residual_map` and `discount_view_scatter` were not in 1.0.0-rc.1, and
  are on crates.io since 1.0.0-rc.3 (etendue pins 1.1.0).
  - `discount_view_scatter` replaces etendue's robot-prior correction (`etendue-synth`
    `plan/robot_sigma.rs`, `Prediction::robot_prior_under_view_scatter`).
  - `analysis::residual_map` replaces T2's whiteness score (`etendue-cli` `real/versus.rs`).
  - `compare_runs` compares twin and real.
  - `compare_camera_models` and `ParameterCovariance::variance_factor` back split-half.
  - Gate: the P20 tables are unchanged, or each change is explained, while code is deleted. It
    may settle DS8's open P1 reading with upstream's own estimator.
- **P20e, reframed — the twin of a calibration-rs project.** What rc.1 allows is done (P20e
  above: a dataset, or a calibration-rs run export, twinned in the studio). Left (it waited for
  calibration-rs's project format, which was not in 1.0.0-rc.1 and is on crates.io since
  1.0.0-rc.3):
  - The input is a calibration-rs project or run folder, not a dataset id that etendue
    calibrates itself. `real/resolve.rs` and the kept-real-run path shrink.
  - Run inspection is handed to calibration-rs's Studio.
- **P22 — Physical fidelity for planning.** Done: self-occlusion (P22a) and radiometry and SNR
  (P22b).

### Deferred (not planned; do not scaffold)

Motion blur and rolling shutter (on-the-fly capture), a Mitsuba 3 backend, a telecentric
projection model (upstream to calibration-rs first), and collision checking. The voxelized
working volume left this list on 2026-10-19 (P11). After P8–P13:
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
