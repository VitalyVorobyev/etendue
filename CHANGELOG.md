# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.1] - 2026-12-31

### Added

- **`etendue-optics`: a camera from its image distance, and its map to pixels.**
  - `CameraOptics::from_image_distance` places the lens by the distance from its rear principal plane
    to the sensor, and gives the focus distance as the result: for a shim, a moved flange or thermal
    expansion. It also covers magnifications above 1.
  - `CameraOptics::pixel_homography` is the exact map from directions at the entrance pupil to pixels.
    `PhysicalCamera` derives its pinhole from it, with unchanged results.
  - `CameraOptics::with_principal_point` moves the principal point and keeps the rest.

## [0.5.0] - 2026-12-25

### Added

- **Polarising films in the cell.** A `film` on a flat light and on a camera, in the scene file and in
  the studio's Inspector. Renders show what the films do to a clear cover's glare, and turning a film
  updates the image without a new render. The predicted score does not cover films yet and says so.

- **Studio: a robot, materials and machine you can read in the 3-D view.** All display only; the
  camera previews are unchanged.
  - A FAIRINO robot in the maker's scheme (white, orange-ringed joint caps, grey sleeves, bare
    aluminium flange), found on the link meshes from the URDF's joint axes; other one-material
    robots in a generic cobot scheme; every robot with an orange-peel paint and a clear coat.
  - Parts' glTF materials drawn by name from a display library (brushed aluminium extrusion,
    powder coat, stainless, opal, clear polycarbonate, PCB, LEDs…; the names are in the book).
  - Light tables drawn with their soft edges and `area` lights as glowing faces, at their radiance.
  - The floor is the shop floor: a cell standing on its mounting plane gets a machine base 0.8 m
    high under it (not in the scene); a cell on its own frame stands at its feet.
  - **Annotations**, a **Section** through the rig's axis and the **Service envelope** (the
    sensor's keep-out, 150 mm by default) in the 3-D view's toolbar.
  - The reader's holder on the flange gains a release lever.

- **Book: References.** An annotated bibliography (calibration, targets and defocus, hand-eye,
  sensor and light, kinematics and motion, rendering), each entry checked against its DOI or
  publisher page, linked from the model pages that use the idea.

- **Light design in etendue (ADR 0015).** **Predicted**, under Cell's **Camera image**, follows every
  edit with the share of a coded ring grid's markers the detector is expected to find, by capture and
  by camera, and says what limits it; a map shows where the light falls on the target. **Suggest lighting** searches for better lights in the same cell,
  applied as one undoable edit. `etendue light score` and `etendue light suggest` do the same on the
  command line. The predictor is calib-light's, moved into the new crate `etendue-light`.

- **How a target reflects.** **See how it reflects**, on a target in Cell and in the Library, opens its
  surface under one light and one camera: what it sends in every direction, the contrast and the
  mirrored light against the camera's angle, and polarising films on the light and the camera, each
  with its axis, transmittance and extinction. calib-light's material view, with the reflection between
  films computed exactly (`etendue-radiometry`: `Film`, `film_reflectance`, `ggx_film_reflection`,
  `film_diffuse_transmission`) in place of fixed factors. Renders do not take films yet.

- **`etendue-radiometry`** (ADR 0013): the light transport and readout in a leaf crate
  (`nalgebra` 0.34 and `libm` only, serde behind a feature), the ecosystem's single home for them
  as `etendue-optics` is for the lens: a pixel's signal and noise, Fresnel and a print under a
  cover, Lambertian annuli with soft edges, the radiosity of a matte box, and the mirror
  criterion, which now sees through a camera's pixel rays (`RayView`) instead of calibration-rs's
  `CameraModel`. Moved from `etendue-core::radiometry`, which re-exports it under every existing
  path; results are bit-identical (G0.1). ADR 0013 also states the ecosystem's dependency rules
  (calibration-rs, etendue, calib-light, vision-guidance) and the list of calib-light's copies to
  replace.
- **What calib-light needs from `etendue-radiometry`** (ADR 0013, groups B and C): the exact
  irradiance of a disc, an annulus and a soft annulus on a tilted element
  (`disc_irradiance_at`, `annulus_irradiance_at`, `tapered_annulus_irradiance_at`) and of an
  n-gon (`polygon_irradiance`), with the horizon cut; s and p Fresnel amplitudes and
  reflectances and a conductor's; the print over an air gap, with the cover's absorption and the
  print's glossy front (`PrintTransfer::air_gap`, `with_absorption`, `with_front`) and the cover's
  refraction shift; the GGX pieces (`ggx_ndf`, `smith_g1`); `raised_cosine_ramp`; `Plane::new`;
  the camera equation in plain numbers; `curve_at`; point and cosine-power LEDs; the EMVA 1288
  readout's mean and variance and the ADC's digitisation (`Readout`). The leaf's data types that
  may grow are `#[non_exhaustive]` with constructors (`SensorNoise::new`, `Emitter::new`,
  `EmitterShape::annulus`, `Print::new`, `Pattern::new`, `GlareCriteria::new`,
  `BoxCavity::new`, `RectEmitter::new`), and its prefixed names are the definitions' own;
  `etendue-core`'s paths are unchanged.
- **A ring grid's distortion-aware detection in `etendue calibrate` (P29).** `--distortion-aware`,
  or a procedure's `"distortion_aware": true`, runs calibration-rs 1.5.0's
  `detector.ringgrid.distortion_aware` around etendue's procedures: the procedure on the plain
  detections, each calibrated camera's images detected again through the lens it gave
  (calibration-rs's own `detection_detail_through`), the procedure again on those detections.
  The report records the first pass (`first_pass`), the run's options the flag
  (`distortionAware`); a camera whose first calibration fails a quality check, or from which
  calibration-rs builds no lens model, keeps its plain detections, and a failed second
  calibration leaves the first as the result. `features.json` now records the detector's
  settings (`detector_settings`), which the pass detects again with. Off by default. On P29's
  rendered station rigs the model error against the truth falls from 0.060 to 0.015–0.018 px
  (three cameras) and from 0.10 to 0.064–0.072 px (six cameras), mean 2-D, as calibration-rs's
  own run gives; on the real three-camera rig the two targets' focal lengths agree to 0.04 px
  (median camera) instead of 0.60 px (on the six-camera rig a larger disagreement of the two
  targets hides it).
- **A rig's measured readout in `etendue station import` (P29 step 1d).** `--sensor <rig>=<file>`
  replaces the design's conversion gain, read noise, black level and bit depth by the values
  `etendue real noise` matched on the real camera (`bits`, `gain_dn_per_electron`,
  `read_noise_e`, `black_level_dn`); every frame's exposure is scaled by the design's gain over
  the measured one, so the design's levels stay. The report records the file and the factor.
  The station's six- and three-camera documents now carry their measured readouts; the
  restated noise criterion of G29.1 (b) and G29.2 (c) (render σ ≤ 0.46 × the real camera's)
  passes with step 1d's defaults.
- **A camera ray at a clear cover split into its mirror image and its refraction (P29 step 1d).**
  Under next-event estimation (the default), Blender renders a second view layer that takes a
  camera ray at a polished cover as its mirror only, weighted by Fresnel's `F`, while the scene's
  layer takes its refraction only, weighted by `1 − F`; `read_exr_combined` sums the view layers'
  `Combined` passes. The levels are unchanged (G29.1, G29.2 (b) re-run); the Glass BSDF's random
  draw between the two is gone from the render's noise. An anti-glare (rough) top is sampled as
  before, in the scene's layer.

- **An enclosure rendered by final gather (P29 step 1b, G29.2).** For each pose Blender bakes the
  radiance the enclosure's walls send back (every bounce traced, then one gather from walls that
  emit it, on 15.6 mm texels) and renders the walls as emitters of it. In a furnished white cell
  the levels are within 0.8 % of a 16 384-sample brute-force render, at 15–25× less noise than
  brute force at the same samples. It is the default (the job's `render.enclosure_light`,
  `etendue render --enclosure-light final-gather`, and so the studio's renders); `path-traced`
  is the reference. A laser frame reads the walls' albedo from an `EtendueAlbedo` AOV.

- **A camera's blur previewed without rendering (P29 step 3a, kernel).** `@etendue/wasm`'s
  `EtendueScene` gains `blurField` (the defocus footprint's covariance and centroid shift on an
  `nx × ny` grid over a camera's image of a flat target's plane, with the blur's Gaussian σ),
  `blurKernel` (the same at one pixel, with the kernel's outline: the projective disc the render
  draws) and `blurFocusLine` (where the plane of best focus crosses the target's plane, in
  pixels). They take the photometric document's values for the camera (`wavelength_nm`, its
  `blur` entry, its `optics`). `etendue_synth::blur::BlurCamera` and `PsfField` no longer need
  feature `images` (only the operator does); new `BlurCamera::psf_on_surface`,
  `BlurCamera::focus_line`, `blur::kernel_outline` and `CameraBlur::optics_for`. G0.1 covers
  them.
- **An enclosure in the scene (P28 step 2).** `SceneSpec::enclosures`: a rectangular cell with
  matte walls (`size_m`, a `reflectance` below 1, per-face overrides or `open` faces named
  `x_min` … `ceiling`; its origin at the centre of the floor), optional, the scene version stays 1.
  A render builds its walls, is photometric, and follows the diffuse bounces the walls need (the
  job's `render.diffuse_bounces`: 15 at 0.56, 87 at 0.9, 179 at 0.95, for 1e-4 of the walls'
  light; the 8 of other photometric renders would lose 63 % at 0.95). A robot and a part take
  an optional `reflectance` (a matte surface instead of the renderer's grey). `area` lights are
  confirmed to emit their `power_w` as radiant watts, one-sided and Lambertian. New
  `etendue_core::radiometry::radiosity`: the light of a matte box lit by strips (closed-form view
  factors, exact direct light), with `etendue_synth::cell` for a scene. The studio draws the
  walls, seen from inside only. The glare criterion does not judge an enclosure, and `etendue
  glare` and the studio's Reflections say so. Example `white_cell_ur5e`. Gate G28.2.
- **The scene has an ambient light (P28 step 1).** `SceneSpec::ambient` (`radiance` in W/(m²·sr),
  uniform over the sphere, optional linear RGB `color`; absent, none; the scene version stays 1).
  A photometric render takes it as the world, in its colour; `--ambient` and a replay cell's
  `ambient_radiance` override it, and a picture render keeps 1. The studio's photometric renders
  (Generate, Render this pose) take the scene's ambient instead of a fixed 1, which was more than
  half the light of a 2 W light table at 200 mm. The glare criterion adds the ambient's `ρ·L` to
  the print and its `R(θ)·L` to the cover's veil; the studio draws it with the lights, meters it
  and has one row for it in the scene overview. Gate G28.1.
- **Render this pose, in the studio.** From the Simulate camera wall: the playhead's pose
  rendered with Blender for every camera (the target frame, and each camera's laser frame with its
  own laser only) with the project's photometric document, then detected, into
  `datasets/_preview/<cell>`; the wall shows it, with its detections, while the playhead is at
  that pose. Exposure and gain of both frames and each light's power and on/off start at the
  document's and the scene's values and are marked as overrides when changed; the live preview's
  exposure follows the target frame's. A quick (32 spp) or final (256 spp) quality, progress,
  cancel, and the pipeline's error when Blender is missing or of another version. The shell's
  `generate_dataset` takes an optional `photometric` request (the document and the overrides).
- **The studio's camera wall shows the Blender renders and their detections.** A **Live preview |
  Rendered** switch on the Simulate wall: the cell's dataset (the one just generated, or the one
  already in the project's `datasets/<cell>`) at the capture nearest the playhead, target or laser
  frame, with the frame's exposure, gain, lights and samples, steps from capture to capture, a
  stated reason where a camera has no frame for the pose, and 1:1 zoom on a single tile. Over the
  frame, the detector's output against the truth: the residuals magnified (×N, labelled), missed and
  stray points marked, found/expected and the RMS in each tile's header, the extracted stripe
  against the true one on a laser frame, and the calibration's reprojection RMS per camera when the
  dataset has one. The shell reads a dataset with `dataset_index` and `dataset_capture`
  (`src-tauri/src/datasets.rs`), caching the ground truth and the detections.
- **A laser line under a clear cover scatters on the pattern.** A cover says where a laser line
  scatters (`laser_scatter`: `pattern` or `cover_top`); left out, a `clear` cover passes the line
  to the pattern and an `anti_glare` one scatters it on top. On the pattern, the laser's rays
  refract into the cover from the fan's apex, scatter on the ink layer, and are seen through the
  cover: `etendue gt` puts the stripe's points on the pattern and their pixels where the
  refracted rays leave the glass (`gt.json` version 6: `target.laser_scatter`, each laser's
  `camera_apexes`), `etendue render` draws the line with the brightness of the ink or paper
  under it, with an anti-glare top's own lobe beside it, and the studio's stripe overlay follows.
  `etendue calibrate` reads the line where the dataset has it (calibration-rs 1.5.0, below).
  **A scene with a clear cover and a laser changes:** state `"laser_scatter": "cover_top"` to
  keep the earlier model.
- **A glare check: where each camera sees the light mirrored in the target's cover.** The pupil
  mirrored in the cover's plane maps the pattern a camera sees onto the light's plane; its
  footprint there, against the emitting area, gives three tiers per camera and capture: a dark
  field (no reflection), an edge-free veil (no hard edge of the light in view, a gentle gradient
  across one pitch), and the contrast `(L_w + L_m)/(L_b + L_m)` the veil leaves (Fresnel's
  reflectance, the print under the cover, the light's own irradiance). `etendue glare` prints and
  writes it for a scene and its program, with the shares of views passing each tier, the worst
  view and the inner radius a ring light would need for a dark field. Geometric, on a clear
  cover: it ignores the cover's inter-reflections and lens flare (`etendue-core`
  `radiometry::mirror`, `etendue-synth::glare`).
- **Reflections in the studio.** A toggle on the Simulate camera wall: each camera's footprint
  on the light in the 3-D view (one colour per camera, the camera under the pointer drawn
  stronger, the part on the light filled), the veiled part of each image shaded with the lowest
  contrast in the tile's header, and over the program the share of views passing each tier with
  the worst view, a click on which moves the timeline there. It follows the playhead and edits of
  the light (`@etendue/wasm` `mirrorGlare`).
- **`etendue real station`: a real calibration's rig as a library component.** From a kept real
  run it writes a library rig whose units are the ones as built: every camera with its calibrated
  model and pose, in the rig's symmetric frame (the pupils' centroid at the origin, the mean
  viewing direction along +Z, camera 0 on +X); optionally as physical cameras (a thin lens of the
  calibrated focal length, the pinhole it derives); and its line lasers, from the run's laser
  planes or a plane file, each emitter placed in its plane beside its camera with a fan that
  covers what the camera images over the working range. It also writes where the run's views put
  the target, and the rig in numbers.
- **A rig as built in the library** (library items of version 3): a rig design may carry
  `as_built`, its cameras and lasers one by one, which it expands to instead of its layout.
  Versions 1 and 2 read as before.
- **`image_x: "tangential_cw"`** on a rig layout: the image +X clockwise along the ring and +Y away
  from the rig's axis, as an inspection ring read from outside mounts its cameras.
- **A rig's laser assembly, measured** (`etendue-core::assembly`): on surfaces square to the rig's
  axis, how far each laser's stripe is from its camera's image rows and how regular the polygon of
  the lines is. `etendue project check` notes it for every library rig with lasers, and
  `real station` for the rig it writes.
- **Two nominal rigs in the example library**: `ring6_laser` is now an inspection ring (six
  cameras with 8 mm lenses on sensors tilted −5°, pupils on a 66 mm ring, tilted 22.5°; six 405 nm
  line lasers whose lines run along the image rows and close a hexagon around the axis), and
  `ring3` a three-camera ring with 4° of convergence.
- **A light table with soft edges**: `edge_taper` on an `annulus` light (raised-cosine ramps at
  the inner and outer edge), in the analytic irradiance (`radiometry::annulus_taper`) and in the
  Blender emitter (gate G27.2). Absent, the ring is uniform as before.
- **`etendue station import`**: a calib-light station document becomes scene lights, a
  photometric document per rig (sensor, wavelength, lens transmission, exposures) and the
  design's predicted levels, with a report of where each sensor number comes from.
- **A target's `display`**: the pattern as a one-bit pixel display shows it (pixel pitch and
  resolution); renders draw each display pixel as ink or paper.
- **`laser_frame` in the photometric document**: laser images get their own exposure and gain,
  with the scene's light left on.
- **The calibration station, rendered** (`docs/measurements/station_design.md`): three sensors
  under one static light table, detection and calibration against the truth.
- **`ring6_laser_long` in the example library**: a nominal, invented long-range variant of the
  inspection ring for 175 to 275 mm ahead of the pupils (12 mm f/8 lenses focused at 250 mm,
  pupils on a 103.6 mm ring, sensors tilted −10.35° so that each camera's plane of best focus is
  its laser's plane). Gate G27.1 passes on it in CI.
- **A Projects workspace and a navigation rail in `etendue studio`.** The workspaces (Projects,
  Library, Scene, Simulate) move from the header to a rail on the left. Projects shows the open
  project's cells and, in the desktop app, the projects of the data root (`local/projects/*`,
  the examples) and the imported ones. A status bar names the project, the target and the cell.
- **A target's housing** (`housing` on a scene target and a library target): a plate, or one of
  four e-paper readers, drawn around the target in the studio, with a check that the pattern
  fits the reader's display. The target editor edits ring grids.
- **Detect again in `etendue studio`.** A rendered ring grid is detected again with the centres
  of the ellipses or the photometric ones, without rendering, and the two are set side by side.
  The Calibrate panel chooses the cover model.
- **Lasers over a covered target.** A laser line on a covered target is modelled on the cover's
  top face: `etendue gt` cuts the stripe there, `etendue render` draws it there (the top face
  scatters with the cover's Fresnel reflectance), and `etendue calibrate` states the cover and
  `laser_scatter = "cover_top"` to calibration-rs. Such a scene was refused before.
- **`etendue calibrate --cover-model auto|stated|estimate|none`.** By default the dataset's cover
  is now stated to every calibration-rs workflow that models one, so a covered synthetic dataset
  recovers its truth; `none` calibrates as before.
- **Ring grids in `etendue detect`**, through calibration-rs's ring-grid detector, with
  `--ringgrid-centers ellipse|photometric`. A view's check in `features.json` gains the mean
  offset, the scatter about it and the median and 95th percentile of the distance.
- **Soft-shadow PBR workcell lighting & optical hardware geometry (`vision-guidance` parity)**:
  - Soft PCF shadows (`2048×2048`), overhead suspended soft-box `RectAreaLight` luminaire, tuned
    procedural HDR environment, and steel riser plinths grounding world-mounted stations.
  - Per-sector 16-wedge emissive 405 nm `IlluminationStation` PTFE bowl with translucent bounce
    halo, brushed-aluminum outer chassis, chamfered top bezel, mounting flange bolts, and matte
    inner glare baffle collar.
  - Machined target backing housing, bevel trim, rear wrist boss, and physical refractive cover
    glass (`MeshPhysicalMaterial`) on **Scene** targets (`studioStyle`), plus machined laser diode
    emitter barrels with brass collimator collars and extruded aluminum `RigMountPlate` rings.
- **Interactive 16-sector LED ring & desktop quick-import in `etendue studio`**:
  - `SectorRingControl` interactive SVG 16-sector LED controller with `Uniform / Shot A / Shot B`
    presets and power slider in **Scene › Inspector**.
  - Desktop quick **Import…** button in the header alongside **File**.

### Changed

- **The studio's 3-D view looks like the cell, not a sketch.** Its exposure is its own: capped so
  the brightest large matte surface (an enclosure's walls at their solved radiance, white paint lit
  as the target is) lands near 0.8 of display white, where a white cell and a white robot's links
  used to wash out as a pale silhouette; the camera previews keep the exposure keyed on the
  target's white. Display aids of the view only: one key light casting soft shadows (the robot,
  parts, rig hardware and target cast and take them), a faint studio environment for metal, the
  walls' probe at 40 % on what stands in the cell. A robot is drawn in a satin, clear-coated paint
  of its own colours; a part whose glTF states its materials in those (the previews keep the
  `reflectance` grey); an e-paper target as its reader (rounded, bevelled body, recessed display
  under a thin bezel, raised buttons, the holder on the flange); an enclosure in a frame of
  aluminium profiles that keeps it legible from outside. The viewer's floor is the enclosure's
  floor, and darker. The camera previews are byte-identical: what the view adds is lifted off the
  scene, or put back in its physical material, for each preview draw.
- **The studio's 3-D view stands the cell in a studio.** A floor under the lowest thing in the
  cell (an enclosure's floor, a part's mesh such as a machine frame, else the robot's base) fades
  into a backdrop graded from the horizon up, in the theme's shades, instead of a grey plane in a
  black void. The robot's normals are smoothed across its casings' soft edges (faceting and seams
  gone; the camera previews draw the meshes as loaded). Cameras and lasers are drawn as industrial
  housings: a finned 29 mm body with a C-mount lens (aperture and knurled focus rings, a recessed
  front glass) and a cable gland, a finned 16 mm laser module with its line window, on posts from
  a plate under their glands. A white cell is keyed on its walls' brighter patches again, so the
  robot's key-lit and shaded sides both stand apart from the walls.

- **The studio's 3-D view has one realistic style**, lit by the cell itself: **Physical**,
  **Presentation** and **Schematic** are gone (a kept choice is forgotten silently). An enclosure's
  solved walls now light everything, the robot and the rig included, as a light probe (the walls'
  radiance seen from the targets' mean position on order-2 spherical harmonics, within about 1 % of
  the kernel's irradiance there), not only the target as a uniform fill; walls stay drawn at their
  solved radiance. The view maps light with AgX, so white walls no longer clip while dark parts go
  black; the camera previews keep their linear response. The view's controls are one bar of icon
  toggles with tooltips (frustums, axes, the laser hexagon, auto exposure, an info mark saying what
  the view assumes), and the gizmo's Move, Rotate, Local and Snap are icons too. In a laser frame
  the 3-D view keeps the target frame's exposure and the station at full power; the previews alone
  take the laser frame, and they now dim the walls' light with the strips (it was left at the
  target frame's level, so a laser frame's card read grey instead of black).
- **Depth cues in the studio's 3-D view**: screen-space ambient occlusion (three.js's GTAO) darkens
  creases, joints, contact with the floor and room corners, and a one-pixel outline separates a
  surface from what stands behind it, so a white robot reads against white walls. A display aid of
  the 3-D view only: the camera previews, the meter and every number are unchanged (previews
  byte-identical); off on software WebGL. Computed at CSS-pixel resolution and again only when the
  camera or the scene moves (lighter while moving, refined when still).
- **Studio, a quiet Results panel**: the Results fold shows three labelled figures (Found,
  Centre error, Reprojection), says which ring centres they are of (one control to re-detect with
  the other), and keeps the per-camera table, bias, scatter and P95 behind "Per camera" and
  tooltips; Reflections is one line with the three tiers and the caveats in its hint. A camera
  tile's header reads `found 137/257 · centre error 0.13 px · reprojection 0.10 px`, the light
  (E, walls) moving into the glare badge's tooltip and the resolution into the name's. "Found"
  counts the markers each camera has in view (the shell's dataset index gains `inView`), not every
  marker of the board in every view.
- **Supersampling 2 by default** (`etendue render --supersample`, the studio's final frame; its
  quick look keeps 1), from 1 (P29 step 1d): at 1 the remap blends neighbouring render pixels into neighbouring camera pixels,
  so the render's noise in an image was correlated (whiteness 0.39–0.61, a real camera's
  0.97–1.01); at 2 it is 0.74–1.03, its σ about 0.6×, for 2.5–3.6× the time. A replay without
  blur keeps 1, as its gates were measured.
- **A blur's margin derived when the document states none** (P29 step 1d). `blur.<camera>.margin_px`
  (and a replay cell's `blur.margin_px`) is optional: absent, the render takes 32 px or, when the
  blur could reach farther at any of its views, the least margin it stays within; given, it binds
  as before.
- **A cell's own photometric document.** `<cell>/photometric.json`, when present, is the document
  the studio renders the cell with (Render this pose, Generate), over the project's
  `photometric*.json`, which remain the fallback by the cell's cameras: two documents for the
  same cameras (405 nm and 525 nm) are told apart per cell. `etendue project check` checks it
  against the cell's cameras. The studio says which document is in use and why. ADR 0009 §6.
- **The studio's Generate renders photometrically.** With the cell's photometric document, as
  Render this pose does, the scene's ambient light as the world; a picture (a white world of
  radiance 1, sRGB or a sensor model) is a choice in the panel's **Images**. Generate no longer
  replaces a dataset silently: it says what the output folder holds (views, captures, when
  written) and runs on **Replace**.

- **calibration-rs 1.6.1**, with its detectors at their newest releases: calib-targets 0.18.2,
  projective-grid 0.15.1, ringgrid 0.20.4, radsym 0.8.1 and chess-corners 2.2.1.
  - Ring-grid ellipse centres are about ten times closer to the truth: 0.045–0.057 px RMS becomes
    0.005 px on rendered boards, and 0.064 becomes 0.014 px under a clear cover. Photometric
    centres do not move.
  - A plain ring grid on a square lattice is labelled in many more views (1459 instead of 932 of
    1500 rendered ones); no label is wrong.
  - A run kept with an earlier release must be calibrated again. The examples' reports do not move.
- **calibration-rs 1.5.0.** `etendue calibrate` tells each laser workflow where the dataset's
  laser line scatters on a covered target (`laser_scatter`: `cover_top` or `pattern`) and, for a
  line on the pattern under a clear cover, each laser's apex in its camera's frame from the ground
  truth (the laserline device's `laser_apex`, the joint rig laser workflow's
  `laserline.laser_apexes_cam`, a rig laserline device's `laser_apexes_cam`). A `pattern` dataset's
  laser planes now close on the truth: G5.3 passes on the example rig and head, where 1.4.0's
  top-face reading left them about 0.1 mm short of the light
  (`docs/measurements/laser_ink_layer_scatter.md`). The note on such a dataset is now printed only
  under `--cover-model none`. The single-camera hand-eye workflow takes the dataset's cover
  (stated; `estimate` holds it), and so does a triangulation head's hand-eye stage, so a head's
  hand-eye over a cover closes too; `etendue real replay` of a single-camera hand-eye run (and
  the studio's replay) takes the stated cover. A real run's laser workflow is calibrated from its manifest as before:
  its `target_cover.laser_scatter` and apexes are the manifest's to state. Detections and the
  examples' uncovered reports do not move (`docs/measurements/calibration_rs_1_5_0.md`).
- **calibration-rs 1.4.0**, whose default corner localizer for a chessboard and a PuzzleBoard is
  the saddle point: a real run of such a target detects differently, and a run kept with 1.3.0
  must be calibrated again. `etendue detect --corners chess` stays ChESS's centre of mass.
- **Etendue Studio UI decluttering & workflow layout**:
  - **Scene › Inspector** puts dynamic runtime state (**Illumination station**, **Target cover
    state**, robot pose/joints, `Placement`) first, adds clear scene-overview workflow CTAs, and
    collapses **World** and **Hardware specs** (with a direct link to **Library**) by default.
  - **Scene › Camera Views** now renders in a non-overlapping side-by-side split beside the 3-D
    viewport instead of an overlapping picture-in-picture inset.
  - **Simulate** moves the 2-step **Simulation Workflow** deck cleanly into the left panel above
    **3-D Viewport / Observations** (with clear browser observation preview & totals).
  - **Head Designer**, **Stripe**, and **Rig Designer** collapse secondary configuration folds with
    live summaries and pin **Save** / **Place in cell** in a sticky bottom bar; **Navigator**
    removes the redundant secondary add toolbar.

### Fixed

- **A robot whose meshes state no metalness is drawn as paint, not black metal.** glTF takes
  an unstated metalness as 1, and bare metal has no diffuse colour, so a robot whose meshes carry
  only a URDF colour (the FAIRINO FR5) or no material at all (the igus ReBeL) came out as a black
  silhouette in the studio, whatever the cell's light. The studio now loads such a material as
  paint (metalness 0, roughness 0.6; a mesh without a material is 0.8 grey), and
  `tools/robot-assets` writes it so (`paint.py`); a material that states its metalness (the UR5e's,
  the ABB's) is kept as it is, and their rebuilt meshes are byte-identical.
- **The irradiance of a ring light on a tilted target** (the mirror criterion's tier-3 contrast,
  `etendue glare`, the light field and the studio's meter and Reflections): the target was taken
  as parallel to the ring, 6.4 % too bright at 20°, 15 % at 30°, 33 % at 45°; it is now exact at
  its true normal, with the part of the ring below its horizon cut off. A level target's numbers
  are bit-identical. A rectangular light's irradiance had no horizon cut either (9.6 % low for an
  element 0.1 m over a 0.4 m panel tilted 70°).
- **The studio draws a scene's parts from their meshes.** The 3-D view (Scene, Simulate) drew a
  part only as its frame's axes; it now loads its glTF mesh, relative to the scene, in a plain
  matte grey of its `reflectance`. A mesh that does not load leaves the axes, without an error.
  After Save as, part meshes and robot manifests follow the scene to its new folder. Example
  `white_cell_ur5e` has a part (a fixture stand).

- **The studio's renders find a scene's part meshes.** Writing a scene elsewhere (a dataset,
  Render this pose, Save, the motion export) rebased its robot manifests but not
  `parts[].mesh`, so a cell with relative part meshes failed to render. Both are rebased now.

- **The calibration station record detects ring centres as the real runs do**
  (`docs/measurements/station_design.md`). Its renders were detected with `etendue detect`'s
  default ellipse centres, which put a +0.14 px bias along v and 0.28 px of reprojection on the
  six-camera sensor; detected again with `--ringgrid-centers photometric` (no new render), the
  bias is gone and the reprojection is 0.06 px. The twin check is corrected with it: the renders
  are easier than the real images, not harder, because the simulation does not yet have the
  real lenses' pupil walk, an asymmetric blur or the display's bow and marker errors.
  `etendue detect`'s default is unchanged.

## [0.4.0] - 2026-12-14

### Added

- **Textured 3-D workcell & PBR robot meshes**: `etendue studio` renders a textured lab bench and
  surface materials (`materials="source"` PBR URDF/OBJ materials) alongside animated robot paths
  and memoized viewport updates.
- **405 nm `indirect_annular` station & multi-sector replay** (`calib-light` parity): `LightKind`
  adds `indirect_annular` (`bowl_with_side_wall`: concave PTFE reflector bowl, vertical outer
  side wall, inner matte-black baffle collar, and 16-sector `sector_weights` for 2-shot
  complementary dark-field illumination) plus `direct_ring` in both scene geometry and
  photometric cell schemas.
- **Redesigned 3-workspace Studio UI (`Library`, `Scene`, `Simulate`)**:
  - **Library** organises `Components`, `Head Designer`, `Rig Designer`, and `Stations & Robots`,
    replacing raw JSON blobs with visual target/optics/head/rig editors and **Add to scene**.
  - **Scene** separates live dynamic controls (poses, joints, target cover state, station sector
    shots) from collapsed **Hardware specs**, with bottom **Camera Views** and **Motion** docks.
  - **Simulate** unifies **Active 3D Scene** generation/calibration with **Real Dataset & Replay**,
    including persistent desktop **Import…** (`dataset.toml`, `calibration.json`, `scene.json`)
    and **Preview 3D Rig**.
- **Hexagonal / polygonal ring-laser layout & `ring6_laser` preset**: `LaserLayout` adds
  `aim_radius_m` (defaulting to `radius_m` for rings of 3+ cameras so laser planes form a regular
  polygon around the working point rather than all intersecting in the middle; configurable as
  **trace radius** in the rig layout panel), with a built-in `ring6_laser` library preset and an
  updated `rig3_laser_ur5e` triangle trace.

- **`etendue real blur`** (P25b): a real camera's blur, fitted from its calibration run. From the
  blur calibration-rs's detectors measured at every feature (`PointBlur`) and the calibration's
  geometry, per camera: the pupil magnification and focus distance (the plane of best focus), the
  azimuth of the physical sensor tilt about the axis, the detector ratio at the stated f-number
  (only ratio · aperture is identifiable) and the floor; a deterministic Nelder–Mead on a soft-L1
  loss. The board is seen through the cover the calibration states and with its blur shifts.
  `blur_report.json` gives each fit with Gauss–Newton and view-clustered (jackknife) standard
  errors, the parameters' correlation matrix and whether every search converged, residuals over
  bands of σ (one ratio per camera, or not), even and odd views, a floor-only fit, the plane of
  best focus the blur puts free of any lens model, and how far detections lie from their
  projections with the recorded and the corrected robot poses; a camera it cannot fit is listed
  as undetermined; `cell.json` is the cell with that blur, and with the calibration's cover when
  the cell has none. A camera in focus over the run gets its floor alone. With
  `--replay <replay>` a replay of the run is compared with it (gate G25.5), the replay read against
  its own truth whether or not its calibration succeeded: σ per camera and per matched feature,
  detections per camera, the detection maps' correlation per view (least, median) and pooled, the
  free planes, the ratios, the residuals and noise laws (`blur_comparison.json`; a replay's report
  carries the same as `blur` when the real run measured its blur). A replay cell's per-camera blur
  takes `tilt_azimuth_deg`.
- **A replay cell's `blur.margin_px`** (32 by default), and a blur that could reach past the margin
  is refused before the render rather than after it: the targets exactly, everything behind them
  at infinity.
- **`etendue real replay` warns** when the real calibration models a cover and the cell draws none,
  and its cover-samples note counts a blurred cell's supersampled pixels (`samples · supersample²`
  per output pixel).
- **`etendue real replay --robot-poses corrected`**: the views posed by the robot poses as the real
  calibration corrected them (calibration-rs refines each view's pose), which its hand-eye and
  target pose were found with; the replay's dataset gets those poses. The report says which
  (`robot_poses`, recorded by default).

- **Defocus and diffraction blur in synthetic images** (P25b). A photometric document's `blur`
  (per camera: a floor σ, a margin, and optionally optics other than the camera's own, of its
  pixel pitch) blurs that camera's images in linear radiance, after the remap and before the
  sensor: each pixel's PSF is the defocus footprint of the point its chief ray meets (on a flat
  target's plane exactly, elsewhere at the render's depth), drawn as the projective disc it is,
  with the Airy Gaussian and the floor. The render covers a margin around the frame (32 px by
  default), so the light the blur brings in from beyond it is there; a blur that reaches past the
  margin is refused. `etendue-synth::blur` (feature `images`): `BlurCamera` (and
  `BlurCamera::with_margin`), `PsfField` (any simulator's per-pixel covariance and centroid),
  `BlurOperator` (builders; `apply_with_margin`), and an exact reference for planar targets
  (`blur::reference`, feature `blur-reference`). A replay's cell
  (version 2; version 1 still reads) takes a `blur` section: pupil magnification, focus and its
  reference, f-number, floor, detector ratio, supersampling (4× by default), per-camera overrides; each camera
  keeps its calibrated projection (`etendue-core::optics::blur_optics`). A document without blur
  renders byte for byte as before. Gates G25.2, G25.3, G25.4, G25.6
  ([records](docs/measurements/README.md)).

- **`etendue-optics`** (P25a, ADR 0012): the lens and blur model in a leaf crate (`nalgebra` 0.34
  and `libm`; `serde` optional), published with the workspace from 0.4.0 for calib-light and
  vision-guidance to call. `CameraOptics` (an ideal thick lens with pupils, focused, behind a
  sensor tilted up to 45° about either axis or both); the defocus footprint of a point
  (`defocus_footprint`: its covariance in px² and its centroid's offset from the chief ray), exact
  for an ideal lens at any tilt and pupil magnification, with the entrance pupil filled uniformly,
  by an isotropic point source or by a Lambertian surface (`PupilWeighting`); the plane of best
  focus in closed form; the blur budget in calibration-rs's detector vocabulary (`blur_budget`:
  `Σ = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I`, `σ_airy = 0.42 λ N_w`); the focus distance
  from the datum, the front principal plane or the entrance pupil (`FocusReference`); calibrated
  against physical sensor tilt (`physical_tilt_from_model`, `model_tilt_from_physical`). Gate
  G25.1 checks the footprint and the focus plane against a pupil ray trace
  ([record](docs/measurements/g25_1_psf_model.md)).

- **The studio's Real workspace** (desktop, P20e): a real dataset (an id of `local/datasets.toml`
  or a picked folder) calibrated by etendue or read from calibration-rs's export of it, twinned
  with progress and Cancel, and shown against its twin: the noise the twin was observed with,
  each camera's residuals and whiteness real against twin, each parameter's estimate and σ beside
  the twin's σ and scatter, both verdicts, residuals per view and residual maps; and the planner's
  split-half check on the dataset's poses. Its numbers are `etendue real twin`'s report bit for
  bit (gate G20e).
- **`etendue real calibrate --export <calibration.json>`**: reads a calibration calibration-rs ran
  (`vcal run`'s export) instead of calibrating; the dataset is detected, not solved, and the run is
  twinned like one etendue calibrated. `vcal run`'s export of `kuka_1` and `DS8` reads back as
  etendue's own calibration byte for byte.
- **`etendue real twin` writes `twin_report.json`** (`etendue_cli::real::TwinReport`, schema
  `schemas/real_twin.schema.json`): the real run against its twin in one document, which the
  studio shows.
- **`etendue real calibrate <id | dataset.toml> -o <folder>`** (P20a): calibrates a real dataset
  (a calibration-rs `dataset.toml` of images and robot poses) with calibration-rs's dataset runner
  and keeps the run: residuals per feature and per view, σ, the quality verdict and the views left
  out, with no truth to compare against. A dataset is named by its manifest, by an id in the
  git-ignored `local/datasets.toml`, or as `kuka_1`/`DS8` from a calibration-rs checkout beside
  etendue. Its estimates and residuals equal calibration-rs's own run of the manifest bit for bit
  (gate R1).
- **`etendue real twin <run> [--trials N] [--seed S] [--exact] -o <folder>`** (P20b): builds the
  twin of a real calibration (`etendue-synth::twin`): its result as the truth, its robot poses, and
  in each view the points its detector found, observed with the noise the real residuals imply
  (calibration-rs's reprojection σ and its robot pose error). The twin is calibrated with the real
  run's workflow and configuration over seeded trials and kept as a run, and the real run is set
  against it (`etendue_cli::real::versus`): residual RMS, whiteness across the image and within
  views, σ against the twin's scatter. Gate T1 and characterisation T2 on `kuka_1` and `DS8`:
  `docs/measurements/p20_twin.md`.
- **`etendue real split-half <run> [--random K] [--seed S] [--procedure <id | file>] -o <report.json>`**
  (P20c): checks the pose planner's σ on a real calibration's own poses. The planner's system σ and
  per-parameter σ, predicted on the twin (`etendue_synth::plan::predict`), are set against the real
  calibration's covariance and a split-half estimate: halves of the real views calibrated
  separately, the difference of their estimates against the planner's `√(σ_A² + σ_B²)`, pooled over
  the interleaved split, the halves in capture order and `K` seeded random splits. Gate P1 on
  `kuka_1` and `DS8`: `docs/measurements/p20c_planner.md`.
- The planner can marginalise each view's robot pose correction under a prior
  (`etendue_synth::plan::RobotPrior`), as calibration-rs refines robot poses by default;
  `scenario plan` is unchanged (exact poses).
- **The planner's noise model learnt from a real calibration** (P20c2):
  `etendue_synth::plan::NoiseModel` (pixel σ, robot prior, and a per-view term, the view scatter
  `k`: each view counts for `1 / k` of its white information) and `NoiseModel::learnt`, which takes
  a real run's pixel σ, robot pose error and view scatter, and leaves out of the robot error the
  part of the pose corrections that is view-correlated pixel error. `etendue real split-half`
  predicts with it, and reports P20c's model (white views) beside it. P1 is now a characterisation, not a
  gate: `kuka_1` agrees, `DS8` is unresolved (`docs/measurements/p20c2_noise_model.md`). With `k = 1` (the default, and
  every synthetic prediction) nothing changes; `scenario plan` is unchanged.
- **Real laser rigs** (P20d): `etendue real calibrate` calibrates the laser topologies
  (`laserline_device`, `rig_laserline_device`, `rig_handeye_laserline`). etendue's stripe detector is
  calibration-rs's laser-line extractor (`etendue_cli::detect::laser::StripeExtractor`, cache name
  `etendue-stripe-v1`): the scan axis the manifest names, and only the centres on long continuous
  chains as thin as the stripe (`detect::laser::chained`), since a real laser image has no board
  image to subtract. The report has each camera's laser plane and stripe residuals (`real.lasers`:
  views, pixels, RMS from the laser line in px and from the plane in m), and the command prints
  them. On the private Scheimpflug rig the planes agree with calibration-rs's reference run to
  0.5 mrad (`docs/measurements/p20d_laser.md`).
- **URDF `<mimic>` joints** (P23): `etendue-kinematics` moves a mimic joint with its master
  (`multiplier · q + offset`, chains composed) in FK, the Jacobian and IK; it is not a degree of
  freedom and the manifest does not list it. Floating, planar and spherical joints are refused by
  name.
- **The studio's `etendue export` and `etendue project check`** (P23, desktop app): File ▸ Export
  ▸ Motion to a folder writes the CLI's four files from the cell as edited, and File ▸ Check
  _project_ lists the project check's problems. `etendue_cli::project::inspect` returns them.
- **Studio** (P23): the Optics head and the Rigs rig are kept per project across reloads;
  playback and design sliders re-render only the panes that show them; kernel errors show one
  way; every figure's unit is formatted in one place (exposures in µs throughout).
- **Robot self-occlusion** (P22a): the ground truth, the sphere generator and the pose planner
  test every target point against the meshes the renderer draws (each robot link's visual GLB,
  each scene part), posed at that capture (`etendue_synth::occlusion`: a BVH per mesh, the
  segment from the camera's entrance pupil to the point, and from the laser to a stripe point). A
  hidden point is `blocked` in `gt.json` (version 4, which lists the `occluders` tested) and in no
  observation; the generator counts only unhidden points, and the planner leaves hidden sightings
  out of its information. On by default; `--no-occlusion` on `gt`, `scenario sphere` and
  `scenario plan`; a mesh that is not built is not tested (a warning). `@etendue/wasm`:
  `setOccluder`, `occluderFrames`, `blockedTarget`; the studio loads the robot meshes into its
  session and the Images view marks hidden corners. Gate G22a: exact on analytic box shadows,
  1 889 of 1 889 sightings agree with Blender's object-index pass, the planner's σ holds (0.98)
  and it picks no blocked view (`docs/measurements/g22a_occlusion.md`).

- **Distortion-aware ring-grid detection** (calibration-rs 1.2.0): `etendue real calibrate
  --config` takes a `[detector]` table laid over the manifest's detector settings, such as
  `[detector.ringgrid.distortion_aware]`, which calibrates, detects the ring grid again through the
  calibrated lens and calibrates again. The report holds the first pass (`real.first_pass`: per
  camera its features and RMS error, whether the result detected it through its lens, or why it
  kept its plain detections, and a second calibration that failed), and the command prints it.
  `real replay` calibrates with it too, reports each camera's detections as the result used them,
  and carries the first pass in `replay_report.json`. It improves the ring centres and what
  depends on them; on etendue's replays the gated hand-eye rotation got worse on two of three
  datasets, carried by the reference camera's principal point
  ([record](docs/measurements/g24_4_replay_closure.md)).
- `real replay` and `real twin` check a run's views against the images its result used (the
  export's `diagnostics.image_manifest`), not only their number; a distortion-aware run whose
  second detection kept other views than its plain detections is refused
  (`DistortionAwareViews`). `real import` refuses a manifest that sets the distortion-aware pass,
  with what to do.

### Fixed

- A calibration view whose board points fix no homography (four or more, but no four with no
  three on a line, as the arm can leave) is left out, instead of failing Zhang's initialisation
  for the whole camera.

- `tools/robot-assets/build.py` wrote the building machine's absolute cache path into the igus
  ReBeL URDF's mesh URIs; they are `package://` again, and a rebuild leaves the tree unchanged.

- `etendue real calibrate` (and `--export`, and the studio's Real workspace) kept calibration-rs's
  export with its image manifest's root at `.`, which in the run's folder names the wrong folder.
  The root is restated for the run's folder, as `vcal run -o` does, so the kept export equals
  vcal's again (gate R1; [record](docs/measurements/calibration_rs_1_1_0.md)).

### Changed

- **Breaking (`etendue detect`, P26b): one detection path, calibration-rs's.** A chessboard,
  ChArUco board or PuzzleBoard is detected by `vision-calibration-detect` through the dataset
  runner's own entry point, the code and release `etendue real calibrate` detects real images
  with; a marker board and a PuzzlePole, which calibration-rs has no detector for, by calib-targets'
  detectors at the release calibration-rs resolves (0.18.0), and so is a ChArUco board printed with
  a marker border other than 1 bit, which calibration-rs's ChArUco target cannot state. With the
  same corner settings the detections are the same as before, to the bit
  (`docs/measurements/one_detection_path.md`).
  - `--corners` takes `saddle_point`, `radon_locator` (ChESS finds the corners, Radon places
    them), `radon` and `chess`, for every kind, as calibration-rs's `[detector.chess_corners]`.
    The chessboard keeps the saddle point and the ChArUco board, marker board and PuzzlePole
    ChESS located by Radon; a PuzzleBoard now defaults to the saddle point too, about five times
    nearer the truth on the closed-loop renders (0.011 against 0.058 px RMS). `radon` on a
    ChArUco board, PuzzleBoard, marker board or PuzzlePole now means Radon alone; the old meaning
    is `radon_locator`, which now gives each Radon corner to one corner only (calibration-rs's
    rule).
  - ChArUco and marker boards stay on the Radon locator: on a real six-camera ChArUco rig it beats
    the saddle point (0.52 against 0.82 px reprojection RMS), the reverse of the renders.
  - `features.json` keeps its format; its `detector` string names calibration-rs's release and
    `[detector]` section, a view's `reason` is calibration-rs's, and the statuses follow its
    outcomes (not found, ambiguous, filtered).
  - etendue's direct `calib-targets-*` 0.16 crates are the `calib-targets` 0.18.0 facade, and
    `ringgrid` and `chess-corners` are pinned to calibration-rs's versions: one calib-targets and
    one projective-grid in both locks, which `cargo xtask check-layering` now enforces, with the
    calib-targets release `features.json` records.
- A replay cell's `placement: auto` now places the light table at an eye-in-hand rig's station,
  fixed to the rig (it was refused); the report's station geometry is in the table's frame.

- **Breaking (`etendue-core`, P25a):** the optics moved to `etendue-optics`, which
  `etendue_core::optics` re-exports.
  - `PhysicalCamera` no longer dereferences to its optics: `camera.optics().coc_px(…)`.
  - `tilt()` is `physical_tilt()`, beside `model_tilt()` (calibration-rs's tilt).
  - `plane_of_best_focus()` is infallible and returns a `FocusPlane` (point and normal).
  - `Lens`, `Focusing`, `BlurSettings` and the result types are `#[non_exhaustive]`: build a lens
    with `Lens::new(f, N)` and `with_principal_gap_m`, `with_entrance_pupil_m` or
    `with_pupil_magnification`.
  - `CardinalPoints` has no `sensor` field (it was always 0, the datum); the wasm `headSection`'s
    `cardinal_points` loses it too.
  - `coc_m`/`coc_px` are `4σ` of the exact footprint: unchanged without tilt, and with a tilted
    sensor up to 13.7 % RMS (47.6 % at worst, as σ) off the old first-order disc. The head's and
    rig's blur figures move with them ([record](docs/measurements/p25a_rerun.md)).
  - A sensor tilt beyond 45° about either axis is refused.

- **calibration-rs 1.3.0** (was 1.2.0; the `vision-calibration` wheel of `tools/closed-loop`
  likewise; the same detector stack) ([record](docs/measurements/calibration_rs_1_3_0.md)). It
  adds the corner refiners and the PuzzleBoard origin `etendue detect` uses, and changes no
  default. A run kept with 1.2.0 must be calibrated again before `real replay` or `real twin`
  read it (`OtherCalibrationRs`). A manifest's PuzzleBoard target takes `origin_row` and
  `origin_col` (the schemas follow).
- **calibration-rs 1.2.0** (was 1.1.0; the `vision-calibration` wheel of `tools/closed-loop`
  likewise; calib-targets 0.18, ringgrid 0.19.3, chess-corners 2.1.1 in calibration-rs's detector
  stack) ([record](docs/measurements/calibration_rs_1_2_0.md)). Its detection cache keys change,
  so a run kept with 1.1.0 must be calibrated again before `real replay` or `real twin` read it;
  they say so (`OtherCalibrationRs`) instead of blaming the images. A real run's report records
  the release (`real.calibration_rs`).
- **`cargo xtask check-layering`** reads `Cargo.lock` without changing it (`cargo metadata
  --locked`; the `cargo xtask` alias runs `--locked` too), and fails when part of calibration-rs's
  detector stack resolves onto the solvers' nalgebra 0.34, naming the recipe
  (`cargo update -p nalgebra@0.34.2`).
- **calibration-rs 1.1.0** (was 1.0.0-rc.3; the `vision-calibration` wheel of `tools/closed-loop`
  likewise). It is additive: the examples' reports are byte-identical, and the schemas are
  unchanged ([record](docs/measurements/calibration_rs_1_1_0.md)). Its ring-grid detection moves to
  ringgrid 0.19 (calibration-rs 1.0.0-rc.4), which keeps more markers on blurred captures.
- **calibration-rs 1.0.0-rc.3** (was 1.0.0-rc.1; the `vision-calibration` wheel of
  `tools/closed-loop` likewise). Its results move: a Levenberg–Marquardt solve now stops within
  0.01σ of its minimum, and the rig hand-eye refines the camera extrinsics by default
  (`handeye_optimize.refine_cam_se3_rig`), so the examples' exact reports land closer to the truth
  and every verdict is unchanged ([record](docs/measurements/calibration_rs_1_0_rc3.md)). A
  rig's intrinsics seed now goes to a seeded run rather than the config (`manual_init` is gone);
  the joint laser stage's `fix_target` is calibration-rs's `fix_target_pose`. A scene's or
  library's ring-grid target no longer takes `center_method` (a detection setting, now under
  calibration-rs's `[detector]`), and every target kind refuses unknown keys. A synthetic
  laserline-device dataset no longer lists robot poses in `dataset.json` (calibration-rs refuses
  them on that topology); `robot_poses.json` still carries them. The studio names the new quality
  check, parameter conditioning.

- `detect/laser.rs` is split by responsibility (`detect/laser/{mod,stripe,chain,extractor}.rs`);
  `extract_along` takes the stripe's direction, and `analytic_stripe` (the ground truth's stripe as
  polylines) is public. `Workflow` gains `rig_laserline_device` (the report schemas and the
  studio's labels with it).

- `etendue_synth::plan::predict` takes a `NoiseModel` in place of the pixel σ and robot prior, and
  `etendue_cli::real::split_half` likewise; the split calibrations are a step of their own
  (`calibrate_splits`, then `judge` against a model). A split-half report holds its `model` (and
  `white_model`, `planner_white_mm`) in place of `noise_px` and `robot`.

- A calibration report's per-feature errors are calibration-rs's own (`error_px`) rather than
  recomputed, which differed in the last bit for about one residual in six.
- A kept run's `config.json` is version 2 when the run is of a real dataset (it names the
  manifest under `real`); synthetic runs stay version 1, so an older etendue still reads them and
  lists a real run as unreadable, with the reason. A real run's twin is version 3 (it names the
  real run under `twin`).

## [0.3.0] - 2026-11-12

### Added

- **The stripe triangulation row** of a laser calibration report (G5.3c): every true stripe
  pixel triangulated with the calibrated camera, laser plane, hand-eye and robot pose, against the
  true point in the robot's base, rms and largest per camera; the largest is checked at 0.05 mm on
  exact data. It does not depend on how a Scheimpflug camera's projection splits between tilt,
  principal point and camera frame.
- **The studio's cell builder** (Setup ▸ New cell…): a stepper that makes a cell from library
  items — optics (a camera or a head), one camera or a rig design (with per-position names and
  cameras), eye-in-hand or eye-to-hand through a mount, a target sized against the field of view
  at the working distance, and a robot with its base and start pose. The cell shows in the 3-D
  view as it is built, the kernel checks what each camera sees of the target and aims the robot by
  IK, and the result is an ordinary scene with an empty program, one undoable edit. Bank and
  built-in items it uses are copied into a writable project. It recreates `eye_in_hand_ur5e` and
  `eye_to_hand_ur5e` exactly (`docs/measurements/g15_cell_builder.md`).
- Built-in library items for those examples: the mounts `flange_plate_30mm` and
  `board_holder_10mm`, the rig `stereo_80mm_parallel` and the camera `python1300_pinhole_right`.
- **The bank** (ADR 0010): a user library shared by every project, in the same layout as a
  project's library, with an `etendue-bank.json` manifest. `etendue library init|import|check|list`
  make, fill, check and list it; `list` shows each item from the layer it resolves to (project,
  bank, built-in). `etendue project check --bank` notes copies whose bank source has changed.
- **The studio's procedure editor** (Calibrate, and the Library workspace for procedure items):
  stages in order, each with its workflow and camera, the parameters held fixed per slot, its
  seeds, the options that apply to its workflow, and its solver. The kernel checks the procedure
  on every edit. A calibration runs a library procedure as it is or edited (by value; the run
  folder's name carries its id), and an edited one is kept in the project or the bank. A
  procedure passed by value is now checked as a library file's is, before anything runs.
- **The studio's Library workspace**: every item the open project sees (project, bank,
  built-in), filtered by text, kind and layer, with what hides what and which project copies are
  stale. Forms for sensors, lenses, lasers and mounts, a checked JSON editor for targets, cameras,
  heads and rigs, and name, description and source for every item. New, duplicate, rename,
  delete, import and export; use in project, save to bank, update a stale copy. The desktop
  shell's `remove_file` removes files only inside the folders it lets the studio write.
- **Calibration procedures** (ADR 0011): `etendue calibrate --procedure <id | file>` calibrates
  in stages: each stage is a calibration-rs workflow, now including planar intrinsics and rig
  extrinsics without a robot, with its camera model, the parameters it holds fixed, what else
  is free, its solver and its seeds (an earlier stage, the design, or the truth). Six built-ins
  (`intrinsics`, `stereo`, `handeye`, `rig_handeye`, `laser_head`, `laser_rig`) ship as
  `examples/library/procedures/`; `procedure` is a library kind. The report names its procedure
  and lists its stages (report version 3). Without `--procedure`, the choice by the dataset's
  shape is unchanged, bit for bit.
- **Calibration-pose planning**: `etendue scenario plan` chooses, from the sphere generator's
  feasible poses, the budget that minimises the predicted system σ (how far the calibrated cell
  would misplace a point known in the robot's base frame), with the σ after each pose and the
  thinned grid's for comparison. Eye-to-hand cells (the target on the robot) are planned too.
- **Suggest poses** (studio, Motion → Generate poses): a pose budget, the predicted system σ
  of the suggested poses and of the evenly thinned grid against the number of poses, and
  **Apply _n_ suggested poses**. `@etendue/wasm` `planPoses`; the plan report has the grid's
  curve (`grid_sigma_curve_mm`).
- **Eye-to-hand pose generation**: `etendue scenario sphere` places a target the robot carries
  in front of a fixed sensor, from the same spheres; `examples/eye_to_hand_ur5e/sphere.json` is
  its spec for the example.
- **The simulation report**: every target point's residual with its capture, camera and point;
  calibration-rs's predicted σ (`uncertainty`) and quality verdict (`quality`); and, over trials,
  `param_stats`: each parameter's truth, mean, spread, bias, RMSE and predicted σ. `etendue
  calibrate --trials N` prints them.
- **The simulation lab in the studio**: the Calibrate workspace's result has tabs. **Per view**
  lists every view's residual RMS (sortable); choosing one shows its capture in the camera view,
  each observed point with its reprojection and its residual magnified ×1–×1000, coloured by size,
  over the rendered image when there is one. **Parameters** (two or more trials) tables each
  parameter's truth, mean, bias, spread and calibration-rs's predicted σ, tints std/σ outside
  0.7–1.4, and draws a camera parameter's values over the trials with the truth and the ±σ band.
  **Solver** lists the procedure's stages and calibration-rs's quality checks; its verdict is a
  badge beside the result.
- Library items version 2: `source` (datasheet), `origin` (where a project's copy came from, with
  the source's content hash) and the `mount` kind (an adapter on a robot's flange). Version 1
  still reads.

### Changed

- **calibration-rs 0.18.0** (from 0.12.0; crates and the `vision-calibration` wheel), P19c/P19d.
  The hand-eye exports now carry their hand-eye as one tagged value (`handeye.mode`), so a run's
  `result.json` has the new shape. What moved in the reports is recorded in
  `docs/measurements/calibration_rs_0_18.md`.
- **The report and kept-run documents have JSON Schemas** (`schemas/calibration_run.schema.json`,
  `schemas/kept_runs.schema.json`), and the studio's types for them are generated from those
  schemas, as the scene documents' are. calibration-rs's quality verdict is typed, so its new
  `covariance_linearity` check now has a label in the studio.
- **A kept run that does not read is shown, with the reason** (a newer etendue's run, or a
  damaged one), instead of disappearing from the studio's list.
- **A laser rig's joint stage can start from a rig hand-eye stage, and laser planes can be
  seeded** (calibration-rs#256): a `rig_handeye_laserline` stage's rig seed takes a `rig_handeye`
  stage's result as a whole, and a new `planes` seed takes the design's planes or an earlier
  stage's, on both laser workflows. Measured in `docs/measurements/p19d_upstream_adoption.md`.
- **One table says which calibration workflow takes which option and seed** (P19e). The
  procedure check, `auto`, the CLI and the studio's procedure editor all read it (wasm
  `procedureRules`), so the editor offers exactly what the check accepts. "Refine intrinsics
  with the rig" is now offered and accepted on a rig-extrinsics stage, where calibration-rs has
  it. A procedure whose stage options calibration-rs would not read is refused before it runs.
- **calibration-rs's results are read through its own types.** `etendue calibrate` no longer
  reads the workflows' exports as untyped JSON with silent defaults: a field calibration-rs
  renames is a compile error. A config, seed or input key that calibration-rs does not read is now
  an error naming it, where it was silently dropped.
- **Docs brought up to date** (P19a): the README and the book's studio chapter describe the
  Library workspace, calibration procedures, the simulation lab and Suggest poses; the roadmap
  records the upstream calibration-rs PRs as merged and adds P19, a consolidation phase.
- `etendue detect` finds a chessboard's corners with chess-corners' ChESS and its saddle-point
  refiner instead of Radon, and the studio's dataset generation with it. On the closed-loop renders
  it is about five times more accurate (0.012 against 0.058 px RMS), and the hand-eye from the
  detected corners is 7 times closer to the truth. These are synthetic images; the other target
  kinds keep Radon. `--corners radon|saddle_point` chooses for every kind
  (`docs/measurements/p5_1c_saddle_point.md`).
- **calibration-rs 0.12.0** (was 0.9.0, through 0.11.0), **calib-targets 0.16.1** (was 0.15.5)
  and **chess-corners 2.1** (was 1.2). The Python cross-check uses the `vision-calibration` 0.12.0
  wheel (one `Camera` class).
- calibration-rs 0.12 measures `view_scatter` by leaving out one view at a time, so the predicted
  σ in reports (`uncertainty`, `param_stats`) changes. On the laser examples it moves by up to
  4 %; the estimates are unchanged (`docs/measurements/calibration_rs_0_12.md`).
- A camera with calibration-rs 0.12's fisheye models (the equidistant projection, Kannala-Brandt
  distortion) is refused by scene and library validation: etendue's optics, render remap and
  calibration seeds assume a pinhole.
- Camera intrinsics are `{fx, fy, cx, cy}`: calibration-rs dropped skew and the
  `"type": "fx_fy_cx_cy_skew"` tag. Older scenes still load (the extra keys are ignored); the
  examples, the library and the schemas use the new shape.
- `etendue calibrate` uses calibration-rs 0.11's workflow defaults. Rigs now refine intrinsics in
  the rig and hand-eye bundle adjustments, and robot-pose refinement and the laserline losses
  follow the new defaults. The Scheimpflug laser example (`laser_scheimpflug_ur5e`) now passes
  the closed-loop check on exact data.
- The corner-bias study (`etendue measure g4-2`) no longer has a Förstner setup: chess-corners 2
  removed that refiner.

### Removed

- **The egui-era optics kernel in `etendue-core`** (P19f, about 4,800 lines): `CameraEntity`,
  `ThickLens`, the thick-lens CoC formulas (`optics::coc`, `psf`), the working volume, defocus map
  and voxel overlap (`analysis`), the `Scene` aggregate, the Scheimpflug solver and
  `laser::project`. Nothing outside the crate's own tests used them once the physical camera
  (ADR 0008) replaced them. Their product equivalents are `PhysicalCamera`'s blur, `Head::map`,
  `rig::coverage` and `Head::optimise`. `docs/kernel.md` records what they were.
- A physical camera whose sensor tilts about both axes behind a lens with its entrance pupil off
  the principal plane (pupil magnification ≠ 1) is refused. Its equivalent pinhole needs a skew,
  which calibration-rs no longer models. One-axis tilts, and any tilt with the pupil at the
  principal plane, are unchanged.

### Fixed

- **The studio no longer loses unsaved work** (P19b). Opening another cell, scene or project,
  closing the desktop app's window, or closing the browser tab asks first when the cell has unsaved
  changes. A Library item's draft survives a trip to another workspace, and choosing another item
  asks before discarding it.
- **Undo, Redo and Save act on the cell only where it is shown** (Setup, Motion, Images,
  Calibrate). In Library, Optics and Rigs the buttons are absent and the shortcuts do nothing,
  instead of changing or saving the cell out of sight.
- **An error while drawing a pane stays in that pane**: it says what went wrong and offers to try
  again, and the rest of the studio keeps working, instead of the whole window going blank.
- **A triangulation head's result now holds together.** `auto` on a head and the `laser_head`
  procedure estimated the laser plane with one camera solution and the hand-eye with another
  (`auto` with an untilted model), so a stripe point triangulated in the robot's frame landed
  0.1–13 mm off under 0.1 px of noise (`auto` on a Scheimpflug head 29 mm off even on exact
  data).
  Both now hold the device stage's camera for the hand-eye: about 0.013 mm
  (`docs/measurements/head_triangulation.md`).

## [0.2.0] - 2026-10-20

etendue is now a tool for designing robot–camera–laser calibration cells and generating synthetic
calibration datasets with exact ground truth. The 0.1.0 desktop app is replaced by etendue studio.

### Added

- **etendue studio**, the desktop app (macOS, Windows, Linux; unsigned builds in the GitHub
  release): open a scene and scenario, play the robot's motion in 3D, see each camera's view with
  the board projected through its camera model, and generate a dataset — ground truth, Blender
  render and board detection in one run, with progress and cancel. It carries the examples and
  the robot library. The same studio runs in a browser (without dataset generation) when built
  from source.
- **`cargo app` and `cargo app-release`**: build and run the desktop app (debug) from a source
  checkout, or build its release app and installers, in one command each (robot meshes, wasm
  kernel and web packages first).
- **Scene and scenario documents**: a versioned JSON scene (a frame tree of robots, rigs, cameras,
  line lasers, lights, calibration boards and parts) and scenario (`ptp_joints`, `ptp_pose`, `lin`,
  `wait` and `capture` steps), with JSON Schemas in `schemas/`. Cameras use calibration-rs camera
  models, including distortion and Scheimpflug tilt; boards are what calib-targets prints.
- **Robots**: URDF robots with forward kinematics, damped-least-squares and analytic (OPW) inverse
  kinematics, and synchronised, limit-respecting motion. The UR5e and the ABB IRB 1200 are
  included.
- **Command line** (`etendue`):
  - `validate`: check a scene and a scenario (limits, reachability);
  - `bake`: every frame's pose at every sample;
  - `gt`: the analytic ground truth as a calibration-rs dataset (planar or Scheimpflug intrinsics,
    rig extrinsics, single-camera or rig hand-eye, eye-in-hand or eye-to-hand, and laser-line
    rigs), with `gt.json` holding the exact answer;
  - `render`: Blender (Cycles) renders through an ideal pinhole, resampled exactly onto each
    camera's model, with optional supersampling and a sensor model (exposure, noise,
    quantisation, raw output);
  - `detect`: target detection (chess-corners' Radon corners, calib-targets' detectors for
    every target kind), checked against the ground truth;
  - `scenario from-poses`: a stop-and-shoot scenario from tool poses;
  - `scenario sphere`: calibration viewpoints on spheres around the target;
  - `calibrate`: calibrate a generated dataset with calibration-rs and compare the result with the
    ground truth, exactly, with seeded noise and trials (`--noise`, `--trials`), or from detected
    features (`--features`), keeping each run (`--run`);
  - `export`: capture poses, the timed joint trajectory, the motion report and the resolved
    scenario;
  - `project check`: validate a project folder, its cells and its component library.
- **Examples**: eye-in-hand and eye-to-hand UR5e cells, a hand-eye calibration cell, and
  laser-line cells with plain and Scheimpflug sensors.
- **`@etendue/wasm`**, the WebAssembly kernel the studio runs on (an npm package built from
  source): baking, projection, back-projection and remap tables in the browser.
- **Rust crates**: `etendue-scene`, `etendue-kinematics`, `etendue-synth`, and the `etendue_cli`
  pipeline library.
- **Robots**: the igus ReBeL 6DOF joins the library; the FAIRINO FR5 can be built locally (its
  description has no licence, so it is never committed or shipped). Every joint has a jerk limit
  (`max_jerk`, with its provenance). `tools/robot-assets/build.py` reads STL meshes, adds missing
  tool frames (`[[robot.frames]]`), and builds local-only robots with `--include-local`; the book
  has a recipe for adding a robot. The studio adds and removes library robots.
- **Feasible, jerk-limited motion**: every PTP and LIN move is time-optimal under the joints'
  velocity, acceleration and jerk limits (Ruckig, via `rsruckig`); PTP moves are straight in joint
  space. A `ptp_pose` can store its joint configuration (`q`) so a bake never switches IK branch;
  `resolve` stores them all. A motion report gives each step's limit use, joint-limit margin,
  singularity margin and warnings (`motion_report.schema.json`). `etendue export` writes the
  capture poses (CSV or JSON, `captures.schema.json`), the timed joint trajectory (CSV), the
  report and the resolved scenario; `etendue bake --derivatives` records joint velocities and
  accelerations. The studio's Motion workspace shows the report, charts velocity and acceleration
  against the limits, resolves IK, and exports all of it.
- **Rig layouts**: mono, stereo and ring rigs (`RigSpec.layout`): N cameras around the rig axis
  converging on a working point at a tunable tilt, optionally with one line laser per camera
  (`LaserSpec.camera`). Datasets then give every camera its own laser plane (rig hand-eye
  laserline with per-camera planes). The studio's rig builder lays a rig out live;
  `expandRig` in `@etendue/wasm`.
- **Every calib-targets target**: `printed` targets — chessboard, ChArUco, marker board,
  PuzzleBoard and the PuzzlePole cylinder — drawn from one triangle mesh in the studio and in
  Blender (render job version 3), with exact ground truth (3-D points and normals on the pole) and
  laser stripes on the cylinder. `dataset.json` is written for the targets calibration-rs takes.
  The studio's target editor sets any kind and its print parameters; `@etendue/wasm` has
  `targetMesh`, `targetPoints`, `projectTarget` and `poleCircumferences`.
- **Detection for every target**: `etendue detect` takes the target from `gt.json` (no
  `dataset.json` needed) and labels chessboards, ChArUco boards (by id), marker boards (by their
  circles), PuzzleBoards (by master id) and PuzzlePoles (by pole id), every label checked against
  the ground truth; `features.json` records the target `kind` and why a view failed. Its accuracy
  per kind is measured in `docs/measurements/g4_4_targets.md`.
- **Laser images**: `etendue render` writes `<capture>_laser.png` for every camera that images a
  laser. The stripe is composited in Rust from the render's depth, normal and albedo passes, with
  a Gaussian beam, Lambertian reflection and shadows from depth views at the laser. New
  `LaserSpec.power_w` and `--laser-ambient`. The render job is version 4. The studio's camera
  views draw each camera's laser stripes. `etendue detect` extracts the stripes into
  `laser_features.json`, with the stripe's width against the beam's, and `closed_loop.py
  --features` calibrates a laser rig from detected corners and stripes. `gt.json` (version 3)
  gives the beam's diameter at every stripe point (`width_m`).
- **Sphere pose generator**: eye-in-hand calibration poses on spheres around a target (radii,
  polar and azimuth steps, rolls), kept when the robot reaches them with joint and singularity
  margins and every camera sees the target, ordered into a short tour and pinned to their joint
  configurations (`etendue scenario sphere`, `generatePoses` in `@etendue/wasm`, the studio's
  Motion workspace with the candidates drawn in 3D). The scenario keeps its `generator` spec. New
  example `rig3_laser_ur5e`: a three-camera, three-laser ring made with the rig builder and the
  generator. `closed_loop_ur5e`, `laser_ur5e` and `laser_scheimpflug_ur5e` now use 24 generated
  viewpoints (were 20); `tools/closed-loop/make_scenario.py` is removed. G5.1 and G5.3 still
  pass.
- **Studio editing**: Setup, Motion, Images and Dataset workspaces; every entity's parent, pose
  and parameters are editable, entities can be added and removed, and edits bake at once with
  undo and redo. Save and Save As (robot manifest paths follow the scene), export of the scenario
  and the baked motion, and datasets generated from the scene as edited (written into the
  dataset as `scene.json`). `EtendueScene.updateScene` in `@etendue/wasm` replaces a session's
  scene without re-parsing its robots.
- **Live editing**: the inspector's numbers are sliders with typed fields, grouped in folds; a
  gizmo moves and turns the selected item in 3D (local or parent axes, snapping). A pose change is
  shown as it moves without baking (followers and robot links included); a release is one undo
  step.
- **Physical cameras** (ADR 0008): a camera's optional `optics` (sensor pitch, focal length,
  f-number, principal-plane gap, entrance pupil, focus distance, sensor tilt) is the source of
  truth for its pinhole, which is derived with focus breathing. The camera's pose is its
  mechanical frame (the image-plane datum), independent of the lens; projection, blur and the
  frame invariance are tested. `@etendue/wasm` has `deriveOptics` and `mechSe3Projection`;
  `gt.json` records each camera's `mech_se3_projection`.
- **Projects and the component library** (ADR 0009): a project folder (`etendue-project.json`)
  holds cells, robots, defaults and a library of sensors, lenses, lasers, targets, cameras, heads
  and rigs (`library.schema.json`, `project.schema.json`). `examples/` is the reference project,
  `etendue project check` validates one, and the studio opens, creates and saves projects (on the
  desktop, or through the browser's folder access).
- **The Optics workspace**: design a laser-triangulation head from the library's parts against
  the window it must measure in. A Scheimpflug section (sensor, principal planes, pupils, traced
  rays, the plane of best focus and its depth of field, draggable focus, aim, laser and window,
  or the head in 3-D), a
  map of the laser plane (blur, depth and lateral resolution, triangulation angle, stripe width),
  the laser line on the sensor at several ranges with its width in pixels, charts of blur, stripe
  width and resolution against range, one-click Scheimpflug, an optimiser over tilt, focus and
  f-number with a search over the library's lenses, saving to the library and placing in a cell.
- **Robot library**: compare the studio's robots (axes, joint ranges and speeds, how far the TCP
  gets from the base) and add one to the cell or replace the selected robot.
- **Rigs workspace slices**: to scale, with each camera's sharp range along its axis
  (`etendue-core::rig::sharpness`, `rigSharpness` in `@etendue/wasm`) and handles for the working
  distance, ρ, φ, the phase and the box.
- **Focused lasers**: a laser's `waist_distance_m` (scene, rig and library) says where it is
  focused; the beam is narrowest there (`GaussianBeamWidth::with_waist_distance`), for the stripe
  in ground truth, laser images and the Optics workspace. Absent, a scene laser's waist is at the
  laser, as before, and a library laser is focusable: the Optics workspace focuses it at the
  head's aim point. `@etendue/wasm` has `headMap`, `headSection`, `headScheimpflug`, `headOptimise` and
  `headApply` (`etendue-core::head`).
- **Native calibration** (`etendue calibrate`): a dataset is calibrated with calibration-rs's
  own workflows in Rust and compared with its ground truth, row for row as the closed-loop script
  does. The rows equal the script's to 2e-12.
  - **Workflows:** single-camera and rig hand-eye, rig hand-eye laserline, and the laserline
    device for a single triangulation head.
  - **Hand-eye:** eye-in-hand and eye-to-hand.
  - **Observations:** exact; or with seeded noise (pixel, outliers, dropouts, laser, robot pose),
    with `--trials` statistics; or detected (`--features`).
  - **Report:** JSON with the rows, residuals and the estimate.

  `etendue-synth::observe` synthesises the noisy observations. A single camera with its laser
  on a robot now emits a `laserline_device` dataset. In the studio (desktop), the Dataset
  workspace becomes **Calibrate**: generate a dataset, then calibrate it (exact, with noise and
  trials, or detected) and compare. It shows a table against the gate, the trial spread and a
  residual histogram.

  The workspace also draws the estimate over the truth in 3-D: cameras, laser planes and the
  target, exaggerated ×1 to ×1000. At each capture, a camera view shows what the calibration
  observes (noise, outliers and dropouts) over the true corners. The report's `estimate.offsets`
  carry the estimate in the truth's frames.

  Every run is kept as a folder: `config.json`, `report.json`, and calibration-rs's own export as
  `result.json`. It goes in the project's `runs/` (or the dataset's own `runs/`), and
  `etendue calibrate --run <folder>` keeps one the same way. The workspace lists a dataset's
  kept runs and shows any of them again. With a project open for writing, new datasets default
  to its `datasets/<cell>`.

  In a browser, the Calibrate workspace previews what a calibration observes, exactly or with
  noise, at each capture. Generating and calibrating need the desktop app.
- **Program editing in 3D** (Motion):
  - Re-teach a step in place from the Jog panel.
  - The TCP path is coloured by step, with warnings marked and the current move highlighted.
  - Clicking the path seeks the playhead to that sample.
- **Robot jogging** (Motion ▸ Jog): move a robot at the playhead by its joints or in Cartesian
  steps (tool or base axes), or drag its TCP with the gizmo (IK from the current joints). The TCP
  pose, its manipulability, joints near their limits and out-of-reach targets are shown. The pose
  can be taught as a PTP step, with its joints stored and optionally a capture. Steps can be
  moved and deleted, and the program's TCP path is drawn with its captures. `@etendue/wasm` has
  `robotLinks`, `robotLinkPoses`, `robotTcp` and `robotIk`, and robot FK and IK are bit-identical
  in wasm and natively.
- **The Rigs workspace**: repeat a camera or a head (its laser fixed on the camera's body,
  `LaserLayout.camera_se3_laser`) as a stereo pair (baseline, convergence) or a ring (k cameras,
  radius ρ, tilt φ, phase), and see what it covers.
  - The rig in 3D with its coverage voxels (seen by 1, 2 or all cameras, or measured by a
    laser–camera pair).
  - Side and top slices, and the volumes against φ.
  - Camera units can be refocused on the working distance.
  - Save to the library (`rigs/`), and place in a cell.

  Stereo is `image_x: "common"`: the image rows line up. `@etendue/wasm` has `rigCoverage`
  (`etendue-core::rig::coverage`).

- **The book** (https://vitalyvorobyev.github.io/etendue/): tutorials, a user guide, and the
  models and algorithms behind etendue (camera models, physical cameras, defocus, Scheimpflug,
  laser heads, rig coverage, kinematics, motion, pose generation, synthetic images and closed-loop
  calibration), with interactive widgets that run etendue's kernel in the page.
- **Installers**: the studio for macOS (Apple silicon, `.dmg`), Windows (`.msi` and a setup
  `.exe`) and Linux (`.AppImage`, `.deb`), and the `etendue` CLI for the same platforms, attached
  to the GitHub release with their SHA-256 checksums. The builds are not code-signed.

### Changed

- **Document versions**: scenes, scenarios, robot manifests, projects and library items are
  version 1; `gt.json` is version 3 (stripe widths, each camera's `mech_se3_projection`); the
  Blender render job is version 4.
- **Blender 5.2**: `etendue.toml` pins the 5.2 series. A two-part pin (`"5.2"`) accepts every
  5.2.x; a three-part pin stays exact. The render gates were re-run on 5.2.2.
- calibration-rs 0.9.0.
- calib-targets 0.15.5: ChArUco and marker boards turned past 45° in the image are labelled
  correctly (they were one square off).
- `etendue-core`'s Scheimpflug design solver runs on an in-tree, deterministic Nelder–Mead and
  restarts until a restart stops helping. It is always built (the `solver` feature and the
  `argmin` dependency are gone) and builds for WebAssembly.

### Fixed

- **The defocus model's sensor tilt about x had the wrong sign.** calibration-rs's `tilt_x` is the
  negative of `etendue-core`'s defocus `tau_x`. The bridge passed it through, so for a camera tilted
  about x, the plane of best focus, every blur value and the solver's proposal were mirrored.
- Camera intrinsics derived from a lens use the image distance at the focus setting, not the focal
  length (about 9 % for a 25 mm lens focused at 0.3 m).
- `etendue detect` printed the laser-stripe table twice.
- Regenerating a dataset in the studio left the previous `laser_features.json` behind.
- On Windows, the studio could not generate a dataset or save a scene on another drive than the
  robot library: the scene now names that robot by its absolute path.
- The CLI's help and verdicts, and the studio's labels, name the closed-loop check in words rather
  than by development ids (the report's `gate` field is unchanged).

### Removed

- The 0.1.0 egui desktop app (`etendue-ui`). Its optics — defocus, Scheimpflug plane of best
  focus, laser line, working volume and the Scheimpflug solver — remain in `etendue-core`; the
  studio's Optics workspace replaces its design panels.
- `etendue-core`'s `Scene::triangulation_ring`: rig layouts (`RigSpec.layout`) build rings.

## [0.1.0] - 2026-05-20

### Added

- **Workspace skeleton (M0)** — `etendue-core` + `etendue-ui` crates; resolver "3",
  edition 2024; nalgebra 0.34 (hard-pinned to match the calibration-rs path dependency);
  egui 0.34.2 / egui-wgpu 0.34 / egui-winit 0.34 / egui_plot 0.35.0 / wgpu 29.0.3 /
  winit 0.30.13; `debug = 1` dev profile; `opt-level = 2` for all dependencies.

- **3D viewport (M1)** — hand-written wgpu render loop inside egui; depth buffer;
  orbit / pan / zoom camera; grid + world axes; flat-shaded + wireframe meshes;
  line and point primitives; opaque + translucent two-pass render pipeline.

- **Scene and entities (M2)** — `CameraEntity` / `LaserEntity` / `TargetEntity` with
  `Isometry3<f64>` poses; camera frustum built from `Camera::backproject_pixel`; translucent
  laser fan; shaded target quad; `Scene::default_mvp` triangulation rig.

- **Parameter panel, reactivity, JSON I/O, and bank schema (M3)** — egui side panel with
  6-DOF pose editors; same-frame scene rebuild on slider edit; Scene ⇄ JSON via native
  `rfd` dialogs; `bank::schema::{SensorSpec, LensSpec, LaserSpec}` with tagged enums
  mirroring calibration-rs serde conventions
  (`#[serde(tag = "type", rename_all = "snake_case")]` + `flatten` + `alias`);
  9 seed component JSON files.

- **Defocus physics and heatmap (M4)** — `optics::thick_lens::ThickLens` (wraps a
  calibration-rs `CameraModel`; clean `coc_diameter` / `coc_diameter_px` interface
  designed for future promotion to a calibration-rs `ApertureModel<S>` trait);
  Scheimpflug plane-of-best-focus and off-axis circle-of-confusion derived from first
  principles (derivation in `docs/derivations/scheimpflug_pobf.md`);
  `analysis::defocus_map`; per-vertex-color 64×64 heatmap on the target quad with a
  green in-focus band (CoC ≤ 1 px) grading through yellow to red; physical optics
  sliders (focal length mm, f-number, focus distance m, principal-plane gap mm)
  replacing the M3 pixel-based focal slider — `fx` / `fy` are now derived via
  `CameraEntity::sync_intrinsics_from_physical`.

- **Laser line projection and simulated-image panel (M5)** —
  `laser::{LaserPlane, GaussianBeamWidth, stripe_on_target, project_stripe}`;
  plane∩plane intersection with fan-wedge + radial-disc + target-rectangle clipping;
  projection through `Camera::project_point_c` with per-point pixel width =
  √(geom² + defocus²) (geom_px from offset-point projection across the stripe,
  defocus_px from `ThickLens::coc_diameter_px`); `egui_plot` simulated-image bottom
  panel with width-encoded polygon band.

- **Working volume and MVP assembly (M6)** — `analysis::working_volume` (sampled
  128×128 grid on the laser plane; three predicates: illuminated, visible, in-focus at
  CoC ≤ 1 px); translucent cyan working-volume patch in the viewport; area (mm²) and
  depth-range (mm) readouts; show / hide toggles; default scene opens with both overlays
  on.

- **UI stability and viewport polish (M7)** — egui / wgpu / winit version lock at the
  current pinned set; camera-anatomy overlay in the 3D viewport (M8 camera body +
  sensor plane wireframe); render loop hardening for multi-monitor / high-DPI setups.

- **Camera anatomy renderer (M8)** — 3D visualization of the camera's physical body
  and sensor plane in the viewport; lens principal-plane markers; the anatomy overlay
  is toggled alongside the frustum wireframe.

- **Scheimpflug solver (M9)** — `solver::solve_scheimpflug` finds the optimal
  sensor-tilt `(τx, τy)` and focus distance that minimise worst-case circle of
  confusion across a user-defined `[d_min, d_max]` depth window; Nelder-Mead via
  `argmin 0.11` with `default-features = false` (no second nalgebra); convergence
  tests against analytic fronto-parallel optimum; solver section wired into the
  parameter panel with **Apply** button.

- **Symmetric rigs and N-view voxel overlap (M10)** — `Scene::triangulation_ring`
  builds N camera+laser pairs rotationally symmetric about a world axis; the M10
  parameter-panel section exposes N, axis, and **Generate**; `analysis::voxelized_overlap`
  evaluates per-voxel visible/illuminated/focused predicates across all N pairs and
  counts how many pairs agree; viewport renders agreeing voxels as a translucent cloud;
  N-fold symmetry and distance-invariance tests pass.

- **Gaussian PSF model** — `optics::psf::coc_to_gaussian_sigma` converts the
  geometric circle-of-confusion diameter to a FWHM-matched Gaussian sigma;
  `GAUSSIAN_FWHM_PER_SIGMA` constant; used by the simulated-image panel to render
  a physically-motivated Gaussian halo around the laser stripe.

- **Triangle-mesh kernel and mesh laser intersection** — `geom::TriMesh` with
  `unit_cube` / `quad` primitives and index/normal-count validation; `laser::intersect::
  stripe_segments_on_mesh` for fan-plane × triangle-mesh intersection (fan-wedge
  clipping, per-triangle stripe segments); `scene::MeshTarget` entity with serde
  support; viewport renders mesh targets and mesh laser stripes; parameter panel
  exposes an "Add cube mesh target" button.

### Reused from calibration-rs

- `vision-calibration-core` (path dep, no fork or vendor): the four model traits
  (`ProjectionModel` / `DistortionModel` / `SensorModel` / `IntrinsicsModel`), the
  `Camera<S, P, D, Sm, K>` composition, `Pinhole` / `BrownConrady5` /
  `HomographySensor` / `ScheimpflugParams` / `FxFyCxCySkew` / `CameraModel` /
  `CameraParams`, `Ray`, and math aliases. Serde conventions mirrored:
  `#[serde(tag = "type", rename_all = "snake_case")]` + `flatten` + `alias`.

### Verified

- **205** tests pass (**152** in `etendue-core`, **53** in `etendue-ui`, 0 doctests).
- Scheimpflug CoC and PoBF physics validated against first-principles hand
  calculations: on-PoBF cancellation exact to machine epsilon (~1e-18); off-axis
  regime (b) c = 51.6529 µm = 14.97185 px matches the textbook formula
  `c = D·f·|z − s_o| / (z·(s_o − f))` independently (M4 kill gate passed).
- M9 solver convergence test: Nelder-Mead reaches τ ≈ 0 and s_o ≈ focus distance for
  a fronto-parallel target (analytic optimum); worst-case-CoC-improvement test passes.
- M10 ring builder: N-fold symmetry and distance-invariance to target centre verified
  for N = 4, 6, 8.
- Mesh intersection contract: per-triangle stripe segments sum to analytic planar
  stripe length within tolerance.
- `cargo build --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --all --check`, and `cargo test --workspace` all clean.

[Unreleased]: https://github.com/VitalyVorobyev/etendue/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/VitalyVorobyev/etendue/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/VitalyVorobyev/etendue/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/VitalyVorobyev/etendue/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/VitalyVorobyev/etendue/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/VitalyVorobyev/etendue/releases/tag/v0.2.0
