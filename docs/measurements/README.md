# Gate measurements

Every gate result, with the commit it was measured on (CLAUDE.md constraint 7). Records are not
edited after the fact. A later measurement gets a record of its own, and the index below says
which record is current. The gates are defined in `docs/pivot/PLAN.md` (P20 onward) and
`docs/history/plan-p0-p19.md` (P0–P19).

Status: **current** is the latest result of a gate that still stands. **Superseded** means a later
record re-ran it. A **characterisation** measures something without a pass bar, or is a gate that
was mis-set or retired by a user decision. **Historical** records code that is gone.

## Index

| Area | Record | Gates | Status |
|---|---|---|---|
| Dependency bumps | [calibration_rs_1_6_1.md](calibration_rs_1_6_1.md) | G0.1, G2.1, G4.2, G4.4, G13.1, the seven examples' reports and ring-grid renders on 1.6.1 with calib-targets 0.18.2, ringgrid 0.20.4 and chess-corners 2.2.1 | current: reports byte-identical to 1.5.0; ring-grid ellipse centres 0.045–0.064 → 0.005–0.014 px, every other detection as on 1.5.0; R1 and T1 not run |
| | [calibration_rs_1_5_0.md](calibration_rs_1_5_0.md) | R1, T1, G0.1, G2.1, G13.1 and the seven examples' reports on 1.5.0 | current for R1 and T1; else superseded by 1.6.1: six examples' reports byte-identical to 1.4.0; the covered ring grid's now passes (its single-camera hand-eye models the cover); R1 bit-identical to 1.4.0, T1 passes |
| | [calibration_rs_1_4_0.md](calibration_rs_1_4_0.md) | the same on 1.4.0 | superseded by 1.5.0 |
| | [calibration_rs_1_3_0.md](calibration_rs_1_3_0.md) | the same on 1.3.0 | superseded by 1.4.0 |
| | [calibration_rs_1_2_0.md](calibration_rs_1_2_0.md) | the CI gates, G0.1, G2.1, G13.1 and the six examples' reports on 1.2.0 (byte-identical to 1.1.0); R1, T1, P1, G20e and the full checks; G24.4 with the distortion-aware ring-grid pass off and on | superseded by 1.3.0 for the gates it re-ran |
| | [calibration_rs_1_1_0.md](calibration_rs_1_1_0.md) | the same on 1.1.0 (P24a: R1 found the kept export's image root) | superseded by 1.2.0 |
| | [calibration_rs_1_0_rc3.md](calibration_rs_1_0_rc3.md) | the same on 1.0.0-rc.3 | superseded by 1.1.0 |
| | [calibration_rs_1_0.md](calibration_rs_1_0.md) | every gate re-run on 1.0.0-rc.1 | current for the gates rc3 and 1.1.0 did not re-run |
| | [calibration_rs_0_18.md](calibration_rs_0_18.md), [0_12](calibration_rs_0_12.md), [0_11](calibration_rs_0_11.md), [0_9](calibration_rs_0_9.md) | re-runs on earlier releases | superseded by 1_0 |
| | [p19d_upstream_adoption.md](p19d_upstream_adoption.md) | what calibration-rs #256, #261, #268 changed | historical |
| wasm | [g0_1_wasm_parity.md](g0_1_wasm_parity.md) | G0.1 wasm = native, bit for bit | current (re-run in calibration_rs_1_5_0, on P29 step 3a's blur preview, on ADR 0013's radiometry crate and on its tilted irradiance: the probe's outputs byte-identical to main's) |
| | [g2_1_wasm_size.md](g2_1_wasm_size.md) | G2.1 size budget | current (re-run in calibration_rs_1_2_0) |
| | [g2_3_generator.md](g2_3_generator.md) | G2.3 sphere generator time | current |
| Kinematics | [g1_1_fk.md](g1_1_fk.md), [g1_2_ik.md](g1_2_ik.md), [g1_3_robot_assets.md](g1_3_robot_assets.md), [g1_4_motion.md](g1_4_motion.md) | G1.1–G1.4 | current |
| Studio | [g2_2_perf.md](g2_2_perf.md) | G2.2 playback frame time (GPU, local) | current |
| | [p8_edit_baseline.md](p8_edit_baseline.md), [g8_1_drag.md](g8_1_drag.md) | P8 baseline, G8.1–G8.2 live editing | current |
| | [g12_robot.md](g12_robot.md) | G12.1–G12.2 jogging | current |
| | [g14_bank.md](g14_bank.md), [g15_cell_builder.md](g15_cell_builder.md) | G14.1–G14.2, G15.1 | current |
| | [p23_studio_gaps.md](p23_studio_gaps.md) | G23.1–G23.7 re-renders, drafts, kernel errors, units, export and project check, URDF mimic, byte-stable robot build | current |
| | [instant_light.md](instant_light.md) | roadmap step 5: a render re-weighted to other light powers against fresh renders; the wait for a change of light | current: PASS |
| | [polarising_films.md](polarising_films.md) | roadmap step 7: films applied to a Blender render against Mitsuba 3's polarised light, `cargo test --release -p etendue-cli --test polarising_films -- --ignored` | current: PASS inside the cover's outline; one block on it over the bar |
| | [etendue_light.md](etendue_light.md) | roadmap step 6: `etendue-light` against calib-light marker by marker, its prediction against renders, the search for better lights | current: the port PASS; the prediction good to 3 points (characterisation) |
| | [try_render_detect.md](try_render_detect.md) | roadmap step 4: the wait for a render, a new detection and a comparison in the Cell workspace, on the six-camera station | characterisation |
| Synthesis | [g22a_occlusion.md](g22a_occlusion.md) | G22a robot self-occlusion: analytic shadows, ground truth against Blender, the planner | current |
| | [g3_1_remap.md](g3_1_remap.md), [g3_2_target_mesh.md](g3_2_target_mesh.md), [p3_3_target_geometry.md](p3_3_target_geometry.md) | G3.1, G3.2, P3-3 | current |
| Blender | [g4_1_convention.md](g4_1_convention.md), [g4_3_cross_backend.md](g4_3_cross_backend.md), [g4_4_targets.md](g4_4_targets.md) | G4.1, G4.3, G4.4 | current (G4.4 re-run in one_detection_path) |
| | [one_detection_path.md](one_detection_path.md) | P26b: `etendue detect` through calibration-rs's detector (1.3.0); before/after on G4.4's five kinds, P5-1b and the CPU-rendered detection tests | current: every kind's old corner setting gives the old corners to the bit; the PuzzleBoard defaults to the saddle point (0.011 against 0.058 px); no gate fails |
| | [g4_2_corner_bias.md](g4_2_corner_bias.md) | G4.2 corner bias | characterisation (mis-set) |
| | [p4_5_determinism.md](p4_5_determinism.md), [p4_6_sensor.md](p4_6_sensor.md) | P4-5, P4-6 | current |
| | [g24_1_annulus_irradiance.md](g24_1_annulus_irradiance.md), [g24_3_cover.md](g24_3_cover.md) | G24.1 the light table's irradiance, G24.3 the cover's shift and reflectance, and a covered ring grid's convergence over the table | current |
| Closed loop | [closed_loop.md](closed_loop.md), [g5_3_laser_closed_loop.md](g5_3_laser_closed_loop.md), [head_triangulation.md](head_triangulation.md) | G5.1, G5.3, G5.3b, G5.3c | current (re-run in calibration_rs_1_0) |
| | [closed_loop_images.md](closed_loop_images.md), [p5_1c_saddle_point.md](p5_1c_saddle_point.md), [g5_2_laser_width.md](g5_2_laser_width.md) | P5-1b image loop, P5-1c, G5.2 | current (its gate is an open decision); P5-1b re-run in one_detection_path (identical) |
| Optics | [g9_1_g9_4_camera_model.md](g9_1_g9_4_camera_model.md) | G9.1, G9.4 physical camera | current |
| | [g9_2_solver.md](g9_2_solver.md) | G9.2–G9.3 Scheimpflug solver | historical (removed in P19f) |
| | [g10_head_kernel.md](g10_head_kernel.md), [g11_rigs.md](g11_rigs.md), [scheimpflug_observability.md](scheimpflug_observability.md) | G10.1–G10.3, G11.1–G11.3 | current (re-run in p25a_rerun) |
| | [g22b_radiometry.md](g22b_radiometry.md) | G22b stripe radiometry and SNR | current |
| | [laser_under_cover.md](laser_under_cover.md) | a laser line on the top face of a covered target (`laser_scatter = cover_top`, an anti-glare top): ground truth and `etendue calibrate --cover-model` on exact observations | characterisation, no gate of its own: a rig and its laser close (G5.3's limits); a single head's plane closes, its hand-eye does not (0.71 mm: calibration-rs's single-camera hand-eye models no cover). Current for `cover_top`; for a clear cover see the next row |
| | [laser_ink_layer_scatter.md](laser_ink_layer_scatter.md) | a laser line under a clear cover, scattered on the ink layer (`laser_scatter = pattern`): the stripe against Snell's law in closed form, the laser plane each wrong assumption gives (true poses, and `etendue calibrate` on calibration-rs 1.4.0, which has only `cover_top`), the render's stripe against the pattern, and the real study's aggregates; 2026-12-17: `etendue calibrate` on calibration-rs 1.5.0, which reads the line on the pattern | characterisation, no gate of its own: closed form within 1e-12 m; read on the top face, a plane is −98 µm off on the example rig and −218 µm (0.085°) at a real six-camera rig's poses, against about −235 µm (0.087°) on the real frames; with no cover +160 µm against +163 µm; on 1.4.0 `etendue calibrate` failed G5.3 by that bias; on 1.5.0 (`pattern`, the truth's apexes) G5.3 passes on the example rig and head, and the private six-camera cell's detected planes go from 0.37–0.39 mm to 0.056–0.085 mm off |
| | [g27_station_rigs.md](g27_station_rigs.md) | G27.1 (P27 step 1): a rig's laser assembly, stripes against the image rows and the polygon of the planes, on the nominal inspection rings (`ring6_laser`, the long-range `ring6_laser_long`) and on a real rig's component (`etendue real station`) | pass on both nominal rings (CI); a real six-camera rig: stripes within 0.43° (pass), polygon sides within 3 % at 80 mm and 29 % at 190 mm (reported: over the nominal 1 %) |
| | [g27_2_soft_table.md](g27_2_soft_table.md) | G27.2 (P27 step 3): the irradiance of a light table with soft edges (`LightShape::Annulus::edge_taper`, raised-cosine ramps), rendered against its analytic integral, G24.1's set-up and tolerance | pass (worst 0.047 %, gate 2 %) |
| | [g28_1_ambient.md](g28_1_ambient.md) | G28.1 (P28 step 1): the scene's ambient light rendered: a Lambertian patch at ρ·L, the veil on a covered black patch at Fresnel's R·L | see the record |
| | [g28_2_enclosure.md](g28_2_enclosure.md) | G28.2 (P28 step 2): a rendered matte cell against its radiosity solve: wall radiance and target irradiance at ρ = 0.56, 0.90, 0.95; the bounce limit | see the record |
| | [g28_white_cell.md](g28_white_cell.md) | P28 step 3: the white cell (1 m, matte walls at ρ 0.56 / 0.90 / 0.95, LED strips in coves, the robot inside) against the soft light table on the station's poses: irradiance over the envelope with the radiosity as the empty-cell check, the cover's veil and its edges, detection and calibration (on synthetic renders), laser frames, LED power at 405 and 525 nm | characterisation, no gate: the cell detects as the table does (six-camera 80.3 % against 80.4 % of whole markers) for 2.6× (PTFE) to 4.4× (BaSO₄) the table's power at 405 nm, and its veil is 0.38 of the white level with an edge 5× the table's (the sensor housing mirrored against the floor); keep the table. Re-judged 2026-12-21 ([p29_white_cell_rejudged.md](p29_white_cell_rejudged.md)): one cell implementation only; the cell is not rejected on accuracy |
| | [g29_1_cover_shadow.md](g29_1_cover_shadow.md) | G29.1 (P29 step 1a): a covered pattern lit by next-event estimation through its cover against the converged caustic render (levels, table and ambient, 0° and 24°), and the render's noise at 256 samples against the sensor's on the station's frames | current: (b) restated by the owner (2026-12-19, P29 step 1d: render σ ≤ 0.46 × the real camera's): PASS, 0.04–0.23× the six-camera cameras' σ (0.02–0.12× the three-camera's) with supersampling 2, the cover's camera rays split and the measured sensor; (a) re-run with the split: black at 24° under the table +1.04 %, FAIL (gate 1 %); as first set FAIL: noise 0.19–1.0× the template's (gate 1/3; met at about 2 300), still 0.07–0.45× after step 1d; the laser frame's stripe and depth views match the caustic render within its noise |
| | [g29_2_final_gather.md](g29_2_final_gather.md) | G29.2 (P29 step 1b): an enclosure by final gather (walls' radiance baked per pose, walls rendered as its emitters) against G28.2's radiosity, against a 16 384-sample brute-force render of the furnished white cell (levels), and its noise at 256 samples against the sensor's | current: (c) restated by the owner (2026-12-19, P29 step 1d: render σ ≤ 0.46 × the real camera's): PASS, 0.25–0.39× the six-camera cameras' σ (0.13–0.21× the three-camera's) with supersampling 2, the cover's camera rays split and the measured sensor; (a), (b) PASS: within 1.54 % of the radiosity and 0.82 % of brute force (re-run with the split); as first set (c) FAIL: noise 0.91–1.64× the template's at 256 samples (gate 1/3; met at about 6 300), still 0.53–0.77× after step 1d; gather 9–17 s a pose, a 720 × 540 frame 57–66 s after it at supersampling 2 |
| | [station_design.md](station_design.md) | P27 step 3: the calibration station rendered for three sensors under one static light table (the two real rigs and the nominal long-range ring, each in its own working range): detection and calibration against the truth, levels against calib-light's predictions, soft against hard edges, clear against anti-glare, the target sweep, the twin check (on synthetic renders) | reported: one station serves all three; whole markers found 96 % / 80 % / 98 % with photometric centres (corrected 2026-12-16: the first version's ellipse centres made the six-camera v bias); levels within 2 to 6 % of the predictions (medians) |
| | [g25_1_psf_model.md](g25_1_psf_model.md) | G25.1 the defocus footprint (σ, centroid; uniform, point-source and Lambertian pupils) and the plane of best focus against a pupil ray trace | current |
| | [g25_2_blur_operator.md](g25_2_blur_operator.md) | G25.2 the production blur against the exact (pupil-sampled) image; G25.3 the detector constant per target kind; the operator's time per image | current: G25.2's detector criteria restated by the owner (2026-12-13), (b) and (d) restated again the same day (residual RMS ≤ 0.01 px, median σ within 5 %): PASS in all 68 judged cases at 4× (worst residual 0.0067 px, worst median σ 3.64 %; 4 coded cases not judged), re-judged from the kept run; first restatement on calibration-rs 1.2.0: FAIL in 22 of 72 cases at 4× (21 on the residual against the noise floor, 1 on σ; common shift ≤ 0.004 px and sets identical everywhere; 4 coded cases not judged); as first stated FAIL in 28 of 72 cases at 4× (images within 0.31 % of the contrast over the whole frame; 1.09 % at 2×; centres to 0.016 px coded, 0.027 px chessboard, 0.006 px plain hex grid; all 72 measured), G25.3 not a constant (k 1.05–1.37; board tables within 0.6 % RMS to 5°); 0.53 s per 720×540 image at 2× |
| | [g25_4_cycles_dof.md](g25_4_cycles_dof.md) | G25.4 Cycles' thin-lens depth of field against the production blur (Blender) | current: PASS, σ within 0.58 % (systematic, not noise) |
| | [g25_5_real_blur.md](g25_5_real_blur.md) | G25.5 a real camera's blur fitted from its run (`etendue real blur`) and the replay with it against the real images; one detector ratio per camera across two patterns; blur on and off; views that anchor no grid | current: FAIL on both six-camera datasets and every plain replay arm (first render, no specular, the calibration's cover, recorded poses: views lost, counts and maps; the lost views' cause not settled); coded: per-feature RMS 0.21–0.27 px and maps (per view 0.52–0.86) fail; focus plane not tested with the azimuth free, FAIL at the calibrated tilt; the three-camera rig's σ +5–6 % fails; shared-optics Δk +0.03…+0.13 (1.9–5.8 clustered errors) |
| | [g25_6_blur_shift.md](g25_6_blur_shift.md) | G25.6 ideal optics through render, blur, detection and calibration: the estimated blur shift within 0.02 | current: PASS, \|c\| ≤ 0.014 (0.0027, 0.0137) |
| | [p25a_rerun.md](p25a_rerun.md) | P25a's re-runs: G0.1, G2.1, G10.1–G10.3, G11.1–G11.3 before and after the exact circle of confusion | current |
| | [g24_2_camera_equation.md](g24_2_camera_equation.md) | G24.2 the camera equation: radiance to electrons, falloff, photon transfer (Blender part re-run on P24d's photometric settings) | current |
| Calibration | [g13_calibration.md](g13_calibration.md) | G13.1–G13.3 native calibration | current (G13.1 re-run in calibration_rs_1_2_0) |
| | [g16_procedures.md](g16_procedures.md), [g17_sim_lab.md](g17_sim_lab.md), [g18_pose_planning.md](g18_pose_planning.md) | G16.1–G16.2, G17.1–G17.2, G18.1–G18.2 | current (re-run in calibration_rs_1_0) |
| Real data | [p20a_r1.md](p20a_r1.md), [p20_twin.md](p20_twin.md) | R1, T1 (and T2) | current (re-run in calibration_rs_1_2_0) |
| | [p20c_planner.md](p20c_planner.md), [p20c2_noise_model.md](p20c2_noise_model.md) | P1 | characterisation (retired 2026-11-14); re-run on 1.1.0 in calibration_rs_1_1_0, where `DS8` moves; unchanged on 1.2.0 (calibration_rs_1_2_0) |
| | [p20d_laser.md](p20d_laser.md) | P20d laser rigs (no gate) | current; not re-run on 1.0 |
| | [p20d2_twin_laser.md](p20d2_twin_laser.md) | T1-laser (a), (b) | frozen-rig stage pass; joint solve fails (upstream finding, open decision) |
| | [g20e_studio_real.md](g20e_studio_real.md) | G20e the studio's Real workspace = `etendue real twin`, bit for bit | current (re-run in calibration_rs_1_2_0) |
| | [p29_real_noise.md](p29_real_noise.md) | P29 step 1c: real pixel noise against level from single frames (`etendue real noise`), validated on the sensor model, against the station's sensor template and the rendered station frames | characterisation, no gate: the template is too quiet, 1.8× in σ on the six-camera rig (K 0.028 against 0.00776 DN/e⁻ at 8 bits, read 7.5 e⁻, black 0 clipped) and 3.4× on the three-camera rig (K 0.097, read 8 e⁻, ceiling at 252); the rendered frames carry the template's noise pixel to pixel (ratio 1.02–1.04) plus noise correlated across pixels (whiteness 0.63–0.80, real 0.97–1.01); laser frames not resolved |
| | [p29_psf_asymmetry.md](p29_psf_asymmetry.md) | P29 step 3b: which lens effects a tilted camera's render lacks: third-order aberrations, a pupil walk and a clipped pupil in the pupil-sampling reference, imaged and detected as the real runs are, against the real captures' signatures (walk, κσ∇σ, blur shift, depth-reversing residuals) | study, no gate: the pupil walk (−6 mm per tan²θ) reproduces the non-central signature (recovered as −5.9 … −6.1 mm; 0.070 / 0.049 px to a central camera, real 0.062 / 0.049); spherical aberration, astigmatism, field curvature and vignetting leave a calibration nothing; coma leaves 0.02 … 0.07 px per wave that κ and c do not describe; κ −5 … −8 and the blur shift are NOT reproduced by any lens term (ideal lens: κ 0 … −0.7); proposal for 3c: the walk only, in projection and ground truth |
| | [p29_station_realistic.md](p29_station_realistic.md) | P29 step 4: the station's four illumination arms (soft table; white cell; white cell with a dark disc; white kit) rendered again on both rigs with P29's render (measured sensor, the real cameras' fitted lenses, next-event cover light, final gather, supersampling 2; 256 samples, two full renders each, reduced pose sets), detected and calibrated as the station record, plus calibration-rs's dataset runner plain and with `distortion_aware`; what a round costs | reported against the owner's 0.1 px: mean reprojection PASS in every arm (three-camera 0.017–0.021 px, six-camera 0.056–0.078 px; the table best on both, every six-camera pair resolved); but the model is 0.065 / 0.090 px per axis from the truth in every arm, set by a distortion bias of the photometric ring centre that the calibration absorbs; `detector.ringgrid.distortion_aware` (1.5.0) brings it to 0.017–0.020 / 0.056–0.062 px; render noise 1–8 % of the image's variance. Its ranking is of the centre error, not the calibration: see [p29_white_cell_rejudged.md](p29_white_cell_rejudged.md) |
| | [p29_exposure_and_pitch.md](p29_exposure_and_pitch.md) | P29: two one-seed checks on the six-camera soft-table arm of step 4: exposure ×2.5 (white 72 → 181 DN) and the ring grid at 6 mm pitch (×1.5, same display area), detected and calibrated as step 4; found share by clipping and by blur, measured against calib-light's per-capture prediction | characterisation, no gate: more light does not raise the share found (69.2 % → 57.9 %, unchanged at 87 % where nothing clips; the loss is clipping); found share falls with the markers' blur σ; 6 mm raises it 69.2 % → 79.9 % with the reprojection unchanged (0.056 px), prediction 68 → 80 %; one capture with a mirror-image band is not explained |
| | [p29_white_cell_rejudged.md](p29_white_cell_rejudged.md) | P29: the white cell re-judged on the six-camera rig: phase 1, six idealised arms (where the LEDs sit, the kit's colour, the floor); phase 2, serviceable set-ups with the machine in the render and a 150 mm service keep-out (soft table; wall wash with a dark kit and dark disc; wall wash with a white kit; ceiling coves by probes), rendered, detected and calibrated as step 4 (one seed); probes of a buildable table | characterisation, no gate: the light changes the centre error after affine (table 0.048, cells 0.063–0.099 px), not the model against the truth (0.089–0.091 px plain, 0.059–0.062 px `distortion_aware` in every set-up); the soft table stays recommended (r 160–420 mm, buildable outer 360 mm, 30 mm below the pupils, 13.0 / 10.0 W); the white cell is not rejected on accuracy, it loses on centre error, power (32–88 W) and the walls' reflectance |
| | [p29_distortion_aware.md](p29_distortion_aware.md) | P29: is calibration-rs 1.5.0's `detector.ringgrid.distortion_aware` the recommended procedure for the real rigs (real three- and six-camera captures, plain against aware: reprojection, parameter moves, the centres' outward shift, the two targets' agreement); `etendue calibrate --distortion-aware` verified on step 4's renders | characterisation: recommended with conditions (three-camera rig), not shown on the six-camera rig's real captures; `etendue calibrate` reproduces calibration-rs's run (model error 0.015–0.018 px three-camera, 0.064–0.072 px six-camera); no gate re-run (off by default) |
| | [g24_4_replay_closure.md](g24_4_replay_closure.md) | G24.4 `etendue real replay` closure: a real cell rebuilt, lit, rendered and calibrated against its real calibration; the light-table and cover characterisation | revised 2026-12-12 (exactness, then closure against the pose set's noise-driven σ): exact on all; `kuka_1` and the six-camera rig (eye-in-hand; its first, eye-to-hand rows superseded) pass; the three-camera rig fails on detector bias: ring centres pulled by the lens's distortion on large rings; the coded six-camera dataset converges eye-in-hand and passes; re-measured on 1.2.0 (2026-12-13) with the distortion-aware pass off and on: the pull mostly gone, the three-camera rig's hand-eye rotation still over the limit, FAIL; (ii)'s rotation restated by the owner (2026-12-13) as principal-point-invariant: 0.0015–0.0031° everywhere; PASS on `kuka_1`, the small rings and the coded dataset, FAIL on the large rings' translation (0.292 / 0.123 mm off / on); the translation restated the same day, judged without the turn too: PASS on `kuka_1`, the coded dataset and both three-camera targets with the pass on, FAIL on both three-camera targets with it off (0.263 mm large, 0.135 mm small rings, which passed before) |
| | [g24_5_cover_study.md](g24_5_cover_study.md) | G24.5 the cover study: an E-Ink target's protective cover over the light table (clear and anti-glare, the calibration's cover model, plain and coded ring grids), and render noise against the cover's physics | characterisation, no gate, on the six-camera rig's eye-in-hand truth: with the cover stated or estimated every cover calibrates as the bare target; ignored, 6–24× the hand-eye angle; a clear cover costs features in the table's mirror image; the plain ring grid is anchored wrongly in a view where the mirror image's edge crosses its anchor (3 of 10 renders), and one such image wrecks the calibration; the coded ring grid under the same cover had none and calibrated as bare |

## How to re-run

Most gates run in CI (`cargo test --workspace`, the closed-loop and wasm jobs). These are the ones
with a command of their own. Blender, GPU and real-data gates run locally only. Each record
repeats its full procedure.

```bash
# wasm (after node crates/etendue-wasm/scripts/build-npm.mjs)
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json      # G0.1: 0 bit mismatches
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c          # G2.1: ≤ 1572864
node crates/etendue-wasm/tests/node/g2_3_generator.mjs                 # G2.3 ≤ 100 ms
node crates/etendue-wasm/tests/node/g10_1_head.mjs                     # G10.1 ≤ 30 ms
node crates/etendue-wasm/tests/node/g11_3_coverage.mjs                 # G11.3 64³ ≤ 100 ms
node crates/etendue-wasm/tests/node/g12_2_jog.mjs                      # G12.2 (G12.1 is in the G0.1 probe)
(cd web/apps/studio && bun run test:perf)                              # G2.2, headed Chromium on the GPU

# Kinematics
cargo test -p etendue-kinematics --all-features --test gates -- --nocapture   # G1.1, G1.2 (incl. OPW)
cargo run --release -p etendue-kinematics --example g1_2_ik                   # full G1.2 report
cargo test -p etendue-kinematics --test motion -- --nocapture                 # G1.4
uv run --locked --project tools/robot-assets tools/robot-assets/build.py --report docs/measurements/g1_3_robot_assets.md   # G1.3
uv run tools/fixtures/fk_fixture.py                                           # G1.1 fixtures (Pinocchio)

# Synthesis and optics
cargo test -p etendue-synth --test g3_2 -- --nocapture                        # G3.2
cargo run --release -p etendue-synth --example g3_1_remap                     # G3.1
cargo test -p etendue-core --release --test rig_coverage -- --nocapture       # G11.2
cargo test -p etendue-optics --test g25_1_psf_model -- --nocapture            # G25.1
cargo test --release -p etendue-cli --test g25_2_blur -- --ignored --nocapture --test-threads 1   # G25.2
cargo test --release -p etendue-cli --test g25_3_detector -- --ignored --nocapture --test-threads 1   # G25.3
cargo test --release -p etendue-cli --test g25_6_blur_shift -- --ignored --nocapture # G25.6
P29_TARGETS=ring cargo test --release -p etendue-cli --test p29_psf_study p29_psf_study -- --ignored --nocapture   # P29 step 3b (study)
cargo test --release -p etendue-cli --test g25_time -- --ignored --nocapture       # P25b blur time per image
cargo test -p etendue-synth --lib occlusion -- --nocapture                    # G22a(1)

# Blender (local; the pinned version is in etendue.toml)
cargo test --release -p etendue-cli --test remix -- --ignored --nocapture     # a render re-weighted to other light powers against fresh renders
cargo run --release -p etendue-cli -- measure g4-1 -o target/g4_1             # G4.1, Blender side
(cd web/apps/studio && bun x vitest run --project browser)                    # G4.1, web side
cargo run --release -p etendue-cli -- measure g4-2 -o target/g4_2             # G4.2
(cd web/apps/studio && bun x vitest run --project browser src/probe/g4_3.browser.test.ts)   # G4.3 (after g4-2)
cargo run --release -p etendue-cli -- measure p4-5 -o target/p4_5             # P4-5
cargo test -p etendue-synth --release --test ptc -- --nocapture               # P4-6
cargo test --release -p etendue-cli --test g24_2_render -- --ignored --nocapture   # G24.2 (Blender half; the Rust half:
cargo test -p etendue-synth --features images --release --test g24_2 -- --nocapture  #   this, which CI runs too)
python3 -m unittest discover -s crates/etendue-cli/blender/tests              # Blender conventions
cargo test --release -p etendue-cli --test g22a_render -- --ignored --nocapture   # G22a(2), robot meshes built
cargo test --release -p etendue-cli --test g24_1_light_table -- --ignored --nocapture                 # G24.1
cargo test --release -p etendue-cli --test g27_2_soft_table -- --ignored --nocapture                  # G27.2
cargo test --release -p etendue-cli --test g28_1_ambient -- --ignored --nocapture                     # G28.1
cargo test --release -p etendue-cli --test g28_2_enclosure -- --ignored --nocapture                   # G28.2
cargo test --release -p etendue-cli --test g29_1_cover_shadow -- --ignored --nocapture                # G29.1
cargo test --release -p etendue-cli --test g29_2_final_gather -- --ignored --nocapture                # G29.2 (a)
cargo test --release -p etendue-cli --test white_cell_radiosity -- --ignored --nocapture              # P28 step 3: the empty cell's radiosity at given points (env inputs)
cargo test --release -p etendue-cli --test g24_3_cover -- --ignored --nocapture --test-threads 1      # G24.3
cargo test --release -p etendue-cli --test g24_3_convergence -- --ignored --nocapture                 # G24.3's convergence table
cargo test --release -p etendue-cli --test g25_4_blender -- --ignored --nocapture                     # G25.4
cargo test --release -p etendue-cli --test ringgrid_print                     # ring-grid prints: ringgrid finds every marker
# calibration-rs's ring-grid detector on a rendered dataset (etendue gt + etendue render into DIR)
ETENDUE_RINGGRID_DATASET=DIR cargo test --release -p etendue-cli --test ringgrid_print -- --ignored --nocapture

# Closed loop (G5.1, G5.3, G5.3b gated on exact input; CI runs them)
etendue gt examples/closed_loop_ur5e/scene.json examples/closed_loop_ur5e/scenario.json -o target/gt
etendue calibrate target/gt [--camera ID] [--noise n.json --trials N] -o report.json
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py report.json target/gt [--camera ID]   # G13.1
uv run --locked --project tools/closed-loop tools/closed-loop/closed_loop.py target/gt [--camera ID]         # the wheel's loop
# P5-1b image loop (Blender): gt, render linear at s = 4, detect, calibrate from features
etendue render examples/closed_loop_ur5e/{scene,scenario}.json -o target/gt --supersample 4 --samples 16 \
  --sensor examples/closed_loop_ur5e/sensor_linear.json
etendue detect target/gt [--corners saddle_point|radon_locator|radon|chess]   # one_detection_path.md: before/after
uv run --locked --project tools/closed-loop tools/closed-loop/closed_loop.py target/gt --features target/gt/features.json
# A laser line on a covered target: on its top face (laser_under_cover.md), on the ink layer (laser_ink_layer_scatter.md); CI runs them
cargo test -p etendue-cli --test calibrate_cover -- --nocapture
cargo test -p etendue-synth --test laser_cover
cargo test -p etendue-cli --test laser_scatter -- --nocapture
# the same plane study of a dataset on disk (gt.json; the detector's stripes when laser_features.json is there)
ETENDUE_LASER_SCATTER_DATASET=DIR cargo test -p etendue-cli --test laser_scatter -- --ignored --nocapture
cargo test --release -p etendue-cli --test g18_plan -- --include-ignored --nocapture   # G18
cargo test --release -p etendue-cli --test g22a_plan -- --ignored --nocapture          # G22a(3)

# Real data (local; ids in the git-ignored local/datasets.toml)
cargo install vision-calibration-cli --version =1.5.0 --locked          # vcal
vcal sample fetch kuka_1 && vcal sample fetch ds8                           # their manifests' paths go in local/datasets.toml
VCAL=$(which vcal) cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture   # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture       # T1, T2
cargo test --release -p etendue-cli --test twin_laser -- --include-ignored --nocapture   # T1-laser (no real data)
cargo test --release -p etendue-cli --test p1 -- --ignored --nocapture       # P1 (characterisation); ETENDUE_P1_SEEDS
VCAL=$(which vcal) cargo test --manifest-path web/apps/studio/src-tauri/Cargo.toml g20e -- --ignored --nocapture   # G20e (Rust part)
etendue real station runs/<id> -o stations/<id> [--lasers <planes.json>]         # G27.1 on a real rig: the component,
ETENDUE_STATION_RUN=runs/<id> [ETENDUE_STATION_PLANES=<planes.json>] \
  cargo test -p etendue-cli --test station -- --ignored --nocapture          #   its checks and numbers
etendue real calibrate kuka_1 -o runs/kuka_1                                 # G24.4 (Blender too): the real run,
etendue real replay runs/kuka_1 --cell examples/cell_closure.json -o replay/kuka_1   #   its replay (closure in replay_report.json)
etendue real calibrate <id> --config <changes> [--device-spec <spec.json>] -o runs/<id>   # a private rig, the same
etendue real replay runs/<id> --cell examples/cell_table.json -o replay/<id>_table      # G24.4's characterisation
etendue real replay runs/<id> --cell examples/cell_table_cover.json [--cover-model none] -o replay/<id>_cover
etendue real replay runs/<id> --cell <cell.json> --samples 1024 -o replay/<cell>        # G24.5 (characterisation): one cell,
ETENDUE_REPLAY_OUT=replay/<cell> ETENDUE_REPLAY_RUN=runs/<id> ETENDUE_REPLAY_COVER_MODEL=none \
  cargo test --release -p etendue-cli --lib replay::recalibrate -- --ignored --nocapture   #   another cover model (none, stated, estimate)
ETENDUE_REPLAY_OUT=replay/<cell> cargo test -p etendue-cli --lib replay::glare -- --ignored --nocapture   #   the glare and the detector
etendue real blur runs/<id> --cell <bare cell> -o blur/<id>                                # G25.5 (Blender too): the fit,
etendue real replay runs/<id> --cell blur/<id>/cell.json --robot-poses corrected -o replay/<id>_blur   #   its replay,
etendue real blur runs/<id> --cell <bare cell> -o cmp/<id> --replay replay/<id>_blur       #   the comparison
ETENDUE_BLUR_RUNS=runs/<plain>,runs/<coded> ETENDUE_BLUR_CELL=<bare cell> [ETENDUE_BLUR_REPLAYS=<replays>] \
  cargo test --release -p etendue-cli pattern_dependence -- --ignored --nocapture        #   one ratio across two patterns
```

Private datasets are named by id only; anything committed gives aggregate numbers only.
