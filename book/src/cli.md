# Command line

The `etendue` command runs each step of the pipeline on its own, for scripts and batch runs.
`etendue <command> --help` lists every option, and `etendue --version` prints the version. A
command that fails prints `error: …` and exits with status 1.

```text
etendue validate  <scene> [scenario]
etendue bake      <scene> <scenario> -o <baked.json> [--pretty] [--derivatives]
etendue export    <scene> <scenario> [--robot <id>] [--captures <file>] [--trajectory <file>]
                  [--report <file>] [--resolved <file>]
etendue gt        <scene> <scenario> -o <dir> [--no-occlusion]
etendue render    <scene> <scenario> -o <dir> [options]
etendue detect    <dir>
etendue calibrate <dir> [--noise <noise.json>] [--trials N] [--camera <id>] [--procedure <id | file>]
                  [--features <features.json>] [--laser-features <file>] [-o <report.json>] [--run <dir>]
etendue real calibrate <id | dataset.toml> [--export <calibration.json> | --config <changes.toml> --device-spec <spec.json>] -o <dir>
etendue real twin <run> [--trials N] [--seed S] [--exact] -o <dir>
etendue real split-half <run> [--random K] [--seed S] [--procedure <id | file>] -o <report.json>
etendue real replay <run> --cell <cell.json> -o <dir> [--samples N] [--cpu] [--cover-model none|stated|estimate]
etendue real station <run> -o <dir> [--id <id>] [--lasers <planes.json>] [--pixel-pitch-um P --f-number N --focus-distance-m D]
etendue station import <station.json> -o <dir> [--sensor <rig>=<file>]…
etendue glare     <scene> <scenario> [-o <report.json>] [--polygons] [--height MIN MAX]
                  [--max-gradient G] [--min-contrast C] [--grid-cols N]
                  [--robot-poses recorded|corrected]
etendue real blur <run> --cell <cell.json> -o <dir> [--f-number N] [--render-ratio K] [--fixed-tilt] [--replay <replay>]
etendue real noise <id | dataset> -o <report.json> [--sensor <photometric.json>] [--black-level B] [--max-gradient G]
etendue scenario from-poses <poses> --robot <id> -o <scenario.json> [--speed-scale S] [--dt T] [--scene <scene>]
etendue scenario sphere <scene> --spec <spec.json> -o <scenario.json> [--candidates <file>] [--dt T] [--no-occlusion]
etendue scenario plan <scene> --spec <spec.json> --budget N -o <scenario.json> [--report plan.json] [--noise-px 0.5] [--no-occlusion]
etendue project check <dir> [--bank <dir>]
etendue library list [--project <dir>] [--bank <dir>] [--builtin <dir>]
etendue library check <dir>
etendue library import <item.json | robot folder> --into <dir> [--force]
etendue library init <dir> [--name <name>]
```

A typical run, from scene to calibration:

```bash
etendue validate  scene.json scenario.json
etendue gt        scene.json scenario.json -o out
etendue render    scene.json scenario.json -o out --supersample 4 --samples 16 --sensor sensor.json
etendue detect    out
etendue calibrate out --features out/features.json
```

The [command-line tutorial](tutorials/cli_pipeline.md) walks through it.

## `validate`

```text
etendue validate <scene> [scenario]
```

Checks a scene — its robot models, the frame tree, every item — and, if given, compiles the
scenario in full: joint limits, the reachability of every pose, and the timing. It prints a
summary or the problems:

```text
$ etendue validate examples/closed_loop_ur5e/scene.json examples/closed_loop_ur5e/scenario.json
scene ok: 1 robot(s), 1 rig(s), 2 camera(s), 0 laser(s), 0 light(s), 1 target(s), 0 part(s)
scenario ok: 48 step(s), 22.440 s, 2245 sample(s) at dt = 0.01 s, 24 capture(s)
```

## `bake`

```text
etendue bake <scene> <scenario> -o <baked.json> [--pretty] [--derivatives]
```

Compiles the scenario and writes the baked scenario: the pose `world_se3_frame` of every frame
at every sample, with the captures marked.

| Option | Meaning |
|---|---|
| `-o`, `--output` | The output file. |
| `--pretty` | Indent the JSON. |
| `--derivatives` | Also record the joint velocities and accelerations at every sample. |

## `export`

```text
etendue export <scene> <scenario> [--robot <id>] [--captures poses.csv|poses.json]
               [--trajectory trajectory.csv] [--report report.json] [--resolved scenario.json]
```

Exports a scenario's motion, for a robot controller or a spreadsheet, in SI units:

| Option | Writes |
|---|---|
| `--captures` | The tool pose in the robot's base frame and the joint positions at every capture. CSV columns: `capture, t, x, y, z`, the rotation as a quaternion `qx, qy, qz, qw` and as a rotation vector `rx, ry, rz` (axis × angle, as Universal Robots controllers take it), then one column per joint. A `.json` file is a [captures document](formats.md). |
| `--trajectory` | The timed joint trajectory (CSV): `t`, the capture id on capture samples, then every joint's position, velocity and acceleration. |
| `--report` | The motion report (JSON): per step, its duration, each joint's peak velocity, acceleration and jerk as fractions of its limits, the limit that sets the speed, the smallest distance from a joint limit, the smallest singular value of the tool Jacobian, how a `ptp_pose` found its joint configuration, and warnings: the pose was found only from a restart, a joint comes within 2° of a limit, the move passes near a singularity (singular value below 0.02), the joints jump more than 0.05 rad between straight-line waypoints. |
| `--resolved` | The scenario with every `ptp_pose`'s joint configuration stored, so it can never be compiled onto another configuration. |
| `--robot` | The robot to export, when the scene has several. |

```text
$ etendue export examples/eye_in_hand_ur5e/scene.json examples/eye_in_hand_ur5e/scenario.json \
      --captures out/captures.csv --report out/report.json
10 capture(s) of `ur5e` → out/captures.csv
motion report (18.61 s, 3 warning(s)) → out/report.json
```

## `gt`

```text
etendue gt <scene> <scenario> -o <dir> [--no-occlusion]
```

Writes the analytic ground truth into `<dir>`: `gt.json`, `dataset.json` (the calibration-rs
dataset manifest) and, for a robot cell, `robot_poses.json`. The kind of calibration problem
follows from the scene; the image paths `dataset.json` names are where `render` writes. Points
the robot's links or a part hide from a camera are marked `blocked` (`--no-occlusion` skips the
test; a robot whose meshes are not built is not tested, with a warning). See
[Datasets](datasets.md).

```text
$ etendue gt examples/closed_loop_ur5e/scene.json examples/closed_loop_ur5e/scenario.json -o out
ground truth: 24 capture(s), 48 view(s), 2592 visible point(s) of 54; 0 hidden by the scene's 7 mesh(es) → out
```

## `render`

```text
etendue render <scene> <scenario> -o <dir> [options]
```

Renders every capture with Blender and writes `images/<camera>/<capture>.png` into `<dir>`, plus
`<capture>_laser.png` for a camera that images a laser. Blender's own renders go to `exr/`, and
the render job to `job.json`. See [Rendering](rendering.md).

| Option | Default | Meaning |
|---|---|---|
| `-o`, `--output` | — | The output directory: use the one `gt` wrote. |
| `--samples` | 64 | Render samples per pixel of Blender's render. |
| `--supersample` | 2 | Blender's render pixels per camera pixel, along each axis, at the image centre. 4 gives converged corner positions. At 1 the remap blends neighbouring render pixels into neighbouring camera pixels, so the render's noise is correlated across pixels (whiteness 0.4–0.6); at 2 it is close to white (0.74–1.03) and its σ falls to about 0.6×, for 2.5–3.6× the time. |
| `--sensor <file>` | — | A [sensor model](rendering.md#sensor-model): raw mono PNGs with exposure, noise and quantisation. Without it, sRGB PNGs. |
| `--exposure` | 1 | Linear scale before sRGB encoding (without `--sensor`). |
| `--ambient` | the scene's | Radiance of a uniform white environment; 0 lights the scene with its own lights only. Without it a photometric render (`--photometric`) takes the scene's `ambient` (none: 0), and a picture render 1. |
| `--laser-ambient` | 0.1 | In laser images, the fraction of the scene's light left on with the laser. Not applied when the photometric document has a `laser_frame`. |
| `--enclosure-light` | `final-gather` | How a scene's enclosure is lit. `final-gather`: each pose bakes the radiance its walls send back, then renders the walls as emitters of it (low noise). `path-traced`: every diffuse bounce traced, the reference (about 20 times the noise at the same samples). See [Rendering](rendering.md#light-tables-surfaces-and-covers). |
| `--camera <id>` | all | Render only this camera (repeatable). |
| `--cpu` | GPU | Render on the CPU: bit-identical images between runs. |
| `--seed` | 0 | Blender's render seed. |
| `--blender <path>` | see [Installation](installation.md#blender) | The Blender executable. |
| `--allow-blender-version` | off | Render with a Blender other than the pinned version, with a warning. |
| `--backend` | `blender` | The render backend; Blender is the only one. |

For corner-accurate linear images:

```bash
etendue gt     scene.json scenario.json -o out
etendue render scene.json scenario.json -o out --supersample 4 --samples 16 --sensor sensor.json
```

## `detect`

```text
etendue detect <dir> [--corners saddle_point|radon_locator|radon|chess] [--ringgrid-centers ellipse|photometric]
```

Detects the target in every image of a rendered dataset (`gt` and `render` into the same
directory) and writes `features.json`: per view, the detected pixel of each target point, checked
against the ground truth. The target's kind comes from `gt.json`. The detector is calibration-rs's,
the one `etendue real calibrate` detects real images with, at the same version:

| Kind | Detected by | Labels |
|---|---|---|
| chessboard | calibration-rs's chessboard detector | grid position; the whole board must be found, and the square colours decide its half-turn |
| ChArUco | calibration-rs's ChArUco detector; a board printed with a marker border other than 1 bit, calib-targets' | ChArUco corner id |
| PuzzleBoard | calibration-rs's PuzzleBoard detector | corner id |
| ring grid (a `board` target) | calibration-rs's ring-grid detector | marker id; a marker without one (a plain grid's) by its lattice cell |
| marker board | calib-targets' marker-board detector (the three circles fix the grid) | grid position |
| PuzzlePole | calib-targets' PuzzlePole detector | corner id on the cylinder |

calibration-rs has no detector for a marker board or a PuzzlePole, so those two use calib-targets',
at the version calibration-rs's detectors are. Its ChArUco target reads 1-bit marker borders only,
so a ChArUco board printed with `border_bits` above 1 goes to calib-targets' ChArUco detector, set
up as calibration-rs sets it up.

`--corners` sets how corners are found and placed, for every kind (calibration-rs's
`[detector.chess_corners]` for its three):

| `--corners` | Found by | Placed by | Default for |
|---|---|---|---|
| `saddle_point` | ChESS | chess-corners' saddle-point refiner (a corner the fit rejects keeps its ChESS position) | chessboard, PuzzleBoard |
| `radon_locator` | ChESS | the nearest Radon corner within 1 px; a corner without one is dropped | ChArUco, marker board, PuzzlePole |
| `radon` | chess-corners' Radon detector | the same | |
| `chess` | ChESS | ChESS's centre of mass (calibration-rs's own default for a ChArUco board; for a chessboard and a PuzzleBoard its default is the saddle point since 1.4.0) | |

On etendue's closed-loop renders the saddle point is about five times nearer the truth than the
Radon locator on every planar kind (0.011–0.013 against 0.058 px RMS). On a PuzzlePole it leaves
grazing corners more than 1.5 px off.

ChArUco and marker boards still default to the Radon locator, because renders are not evidence for
real data. On a real six-camera ChArUco rig the ranking reverses: reprojection RMS is 0.52 px with
the Radon locator, which keeps 39 % of the features, against 0.82 px with the saddle point. The
default is under study in calibration-rs.

`--ringgrid-centers` sets how a ring grid's marker centres are estimated (calibration-rs's
`[detector.ringgrid] center_method`): `ellipse`, the centre of the fitted ellipses (the default),
or `photometric`, calibration-rs's fit of each marker's image. It changes nothing for another
kind. To set a render beside a real run, detect it with the real run's method (its manifest's
`[detector.ringgrid] center_method`): on blurred rings seen by tilted sensors the two differ by a
bias of a tenth of a pixel or more.

Every label
is then checked against the ground truth — reported, never corrected — and a table per camera is
printed: views kept, views with no board, a partial board, an ambiguous or undecoded board,
points, mislabelled and unmatched points, and the RMS and largest distance from the true pixels.
A plain rectangle has nothing to detect.

**Laser stripes.** With laser images, `detect` also extracts each stripe's centre line into
`laser_features.json`:
1. The board image is subtracted at its estimated dimming and divided out, so ink and paper do
   not bias the stripe.
2. A Gaussian is fitted across the stripe in every column (or row), giving its centre and its
   width.
3. Each pixel's distance from the true stripe is reported (farther than 3 px is an outlier), and
   its width against the laser beam's width carried into the image. The table's `width/beam`
   column is the median ratio, then the extremes in brackets. A ratio a little above 1 is the
   pixel's own blur.

The [Datasets](datasets.md) page shows an example.

## `calibrate`

```text
etendue calibrate <dir> [--noise noise.json] [--trials N] [--camera <id>] [--procedure <id | file>]
                  [--features features.json] [--laser-features laser_features.json]
                  [--cover-model auto|stated|estimate|none] [--distortion-aware]
                  [-o report.json] [--run <folder>]
```

Calibrates a dataset (the directory `gt` wrote) with calibration-rs, natively, and compares
every estimated quantity with the ground truth. Without `--procedure`, the dataset's shape picks
the workflow, and the dataset needs a robot (a hand-eye cell).

| Option | Meaning |
|---|---|
| `--noise <file>` | Observation noise, a JSON object (below). Without it, the observations are the ground truth's exact pixels. |
| `--trials N` | Repeat with seeds `seed, seed + 1, …` and print each row's mean, spread and maximum (default 1). |
| `--camera <id>` | Calibrate one camera of a rig alone, as a single-camera hand-eye problem. Not for laser datasets. |
| `--procedure <id \| file>` | Calibrate in stages: a built-in (`intrinsics`, `stereo`, `handeye`, `rig_handeye`, `laser_head`, `laser_rig`) or a procedure file. See [Procedures](calibration.md#procedures). The `intrinsics` and `stereo` built-ins need no robot. |
| `--features <file>` | Calibrate from `etendue detect`'s detections instead of the ground truth. Cannot be combined with `--noise` or `--trials`. |
| `--laser-features <file>` | The detected laser stripes (default: `laser_features.json` next to `--features`). |
| `--cover-model <m>` | The cover the calibration models over a covered target (its surface's `cover`). `auto` (default): the dataset's cover, its thickness stated, in every workflow. `stated`: the same, and an error on a dataset without a cover. `estimate`: its thickness estimated from the stated one (the single-camera hand-eye workflow and the laserline device hold the stated one: one camera does not determine it). `none`: calibrate as a bare target. A laser workflow reads the line where the dataset's cover scatters it (`laser_scatter`): on the cover's top face (`cover_top`), or on the pattern under a clear cover (`pattern`), seen through the glass, with each laser's apex in its camera's frame from the ground truth (calibration-rs 1.5.0). Calibrated with `none`, a line on the pattern puts the laser planes beyond the light, and the command says so. A triangulation head's hand-eye stage takes the cover too. |
| `--distortion-aware` | A ring grid's distortion-aware second pass (calibration-rs 1.5.0's `detector.ringgrid.distortion_aware`, around the procedure): calibrate from `--features`, detect each calibrated camera's images again through the lens it gave, with calibration-rs's own detection and the detector settings `detect` recorded in `features.json`, and calibrate again from those detections. The second calibration is the result; the report's `first_pass` records the first, and the command prints it as `real calibrate` does. A camera whose first calibration fails one of calibration-rs's quality checks, or from which calibration-rs builds no lens model, keeps its plain detections; a second calibration that fails leaves the first as the result. Needs `--features` and a ring grid (a `features.json` from before etendue recorded its detector settings must be detected again). A procedure's `"distortion_aware": true` asks for it too ([Procedures](calibration.md#procedures)). It costs a second detection of every image (one plain and four lens-mapped) and a second calibration. |
| `-o`, `--output` | Write the report (JSON). |
| `--run <folder>` | Keep the run in this folder: `config.json`, `report.json` and `result.json` (calibration-rs's own export), as the studio does. |

The noise file (every field optional, default 0):

```json
{"pixel_sigma_px": 0.5, "outlier_fraction": 0.02, "outlier_sigma_px": 5,
 "dropout_fraction": 0.05, "laser_sigma_px": 0.3,
 "robot_rot_sigma_rad": 0.0001, "robot_trans_sigma_m": 0.0001, "seed": 1}
```

On exact observations the command fails (exit status 1) when any checked quantity is outside its
tolerance. With noise or detections the tolerances are printed for reference only.
[Calibration](calibration.md) explains the problems, the noise, the rows and the tolerances, with
a full example.

## `real calibrate`

```text
etendue real calibrate <id | dataset.toml | folder> [--export <calibration.json> | --config <changes.toml> --device-spec <spec.json>] -o <folder>
```

Calibrates a **real** dataset: images and robot poses described by a calibration-rs
`dataset.toml` manifest (its topology, cameras, image globs, target, robot poses and how they
pair). It runs calibration-rs's dataset runner, the same code as calibration-rs's own `vcal run`:
the target is detected in every image, the views are screened and paired with the robot poses, and
the manifest's workflow (`single_cam_handeye`, `rig_handeye`, `planar_intrinsics`,
`rig_extrinsics`, and the laser topologies `laserline_device`, `rig_laserline_device` and
`rig_handeye_laserline`) runs with its default configuration.

A laser topology's laser images are read by etendue's stripe detector, the one `detect` runs on
rendered laser images, in place of calibration-rs's own extractor (which is not on crates.io). A
real laser image has no board image beside it, so the stripe is taken as it is, one centre per
column (`scan_axis = "cols"`, the default) or per row (`"rows"`), and only the centres on long
continuous chains as thin as the stripe are kept: beyond the stripe's ends a column's brightest
pixel is the board's dim light. The manifest's `[laser]` `min_points` applies; its `sigma` and
thresholds belong to calibration-rs's extractor and are not read. A `rig_laserline_device`
manifest names its rig hand-eye calibration in `upstream_calibration`: a calibration-rs export of
the same version.

The dataset is named by:
- a manifest path, or a folder holding `dataset.toml`;
- an id listed in `local/datasets.toml` (in the folder `etendue` runs from; one line per dataset,
  `my_cell = "/path/to/dataset.toml"`, a relative path read from `local/`). Keep this file out of
  version control: it is how a private dataset is named without its path.

calibration-rs's public datasets `kuka_1` and `DS8` are named the same way. Its command line
downloads and verifies them and prints each manifest's path, which goes in `local/datasets.toml`:

```bash
cargo install vision-calibration-cli --version =1.5.0 --locked   # `vcal`
vcal sample fetch kuka_1      # prints …/kuka_1/dataset.toml
vcal sample fetch ds8         # prints …/ds8/dataset.toml
```

The output folder is kept as a run, like `calibrate --run`: `config.json` (the manifest and id),
`report.json` and `result.json` (calibration-rs's export, identical to `vcal run`'s
`calibration.json`), with the detection cache in `.detections/`, so a second run into the same
folder detects nothing again. Nothing is written to the dataset's folder.

**A calibration calibration-rs ran.** With `--export`, the calibration is not run again: it is
read from calibration-rs's export of it, such as `vcal run`'s `calibration.json` (calibration-rs
1.0). The dataset is still detected (into `.detections/`), since the report's views left out and
the twin's views come from the detections, but nothing is solved. The export must be of the
manifest's topology and of the views the runner keeps; its residuals name them, and an export of
another dataset or another topology is refused. `config.json` records the export's path. An export
of the same manifest with calibration-rs's defaults reads back as the calibration etendue would
have run, byte for byte.

```bash
vcal run /path/to/kuka_1/dataset.toml -o runs/vcal
etendue real calibrate kuka_1 --export runs/vcal/calibration.json -o runs/real
```

**calibration-rs's configuration.** The workflow runs with calibration-rs's default
configuration unless `--config` names a file of changes to it: a TOML (or JSON) table with the
keys `vcal run --config` reads, such as

```toml
[handeye_init]
handeye_mode = "eye_to_hand"

[camera.model]
projection = "pinhole"
distortion = "brown_conrady5"
sensor = "scheimpflug"

[target.cover.thickness]
kind = "stated"
thickness_m = 0.0015
```

Give only what differs from the default. A key calibration-rs does not read is refused, and so
is a key set to its default value where calibration-rs does not write that key back (a key it
cannot tell from absent). The changes are kept in the run's `config.json`; `real replay`
calibrates its images with them. `real twin` refuses a run calibrated with changes for now.

**Detector settings.** A `[detector]` table in the same file changes the manifest's detector
settings (calibration-rs's `[detector]`, which `vcal run` reads from the manifest only): etendue
lays it over the manifest's, with the same check. Its use is calibration-rs's distortion-aware
ring-grid detection:

```toml
[detector.ringgrid.distortion_aware]
```

The run calibrates once, detects every camera's rings again through the lens it calibrated, and
calibrates again; the second calibration is the result. Without it, a ring's centre is pulled
towards the principal point on a strongly distorting lens, the more the larger the ring is in the
image, and the calibration absorbs the pull into its focal lengths, distortion and hand-eye at a
small reprojection error. The option takes most of that pull out of the ring centres: on
etendue's rendered replays of real rigs their error falls about threefold, and the focal lengths,
distortion and translations follow. It costs 3.7 to 5.4 times calibration-rs's run time (one plain
and four lens-mapped detections per image, and a second calibration). It does not by itself
correct a hand-eye rotation: on those replays the gated rotation got worse on two of three
datasets, carried by the reference camera's principal point, which eight views pin poorly
([Replaying a real calibration](replay.md#ring-grids-on-a-distorting-lens)). Real captures have no
truth to show the gain on; on etendue's real rigs the ring centres move as the pull predicts, and
the three-camera rig's two targets (two ring sizes) come to agree in focal length (0.60 against
0.04 px), so its runs use it; the six-camera rig's two targets disagree for another reason, which
hides the gain
([record](https://github.com/VitalyVorobyev/etendue/blob/main/docs/measurements/p29_distortion_aware.md)).
It applies to a ring-grid target only; on another target it is refused. `etendue calibrate
--distortion-aware` runs the same pass around etendue's procedures on a synthetic dataset.

The report then holds the first pass (`real.first_pass`), and the command prints it: per camera,
its features and RMS error in the first calibration, and whether the result detected it through its
lens or why it kept its plain detections (its first calibration failed a quality check, or its lens
model cannot map or folds inside the image); and, when the second calibration failed, why: the
result is then the first calibration. `real twin` refuses a distortion-aware run for now, and
`real replay` one whose second detection kept other views than its plain detections (it rebuilds
the views from those). `real import` refuses a manifest that sets the option: the pass needs a
calibration made in the same run.

**Runs of another calibration-rs.** A run records the calibration-rs release that made it
(`real.calibration_rs` in its report), and its detection cache is keyed by that release. `real
replay` and `real twin` of a run another release made (or one kept before etendue recorded the
release) stop and say so: calibrate the dataset again with `real calibrate`. They never detect
again on their own, since the views and detections would no longer be the run's.

**A device spec.** `--device-spec spec.json` starts the calibration from a device's nominal values
instead of calibration-rs's own initialisation: calibration-rs's device spec, as `vcal run
--device-spec` reads it (each camera's lens focal length, pixel pitch and tilt, the rig's layout,
the hand-eye mount). It changes where the solve starts, not what it solves. It is copied into the
run's folder (`device_spec.json`, named in `config.json`), so the run reads from anywhere, and
`real replay` starts from it too. `real twin` refuses such a run for now.

There is no truth, so there are no compared rows and no closed-loop check. The report has the
residuals of every feature and every view, calibration-rs's σ of each parameter and the noise the
residuals imply, the quality verdict with its checks, and the views the runner left out with the
reason. With lasers it also has each camera's laser plane (in the camera's frame) and its stripe
residuals: the views and stripe pixels, the pixels' RMS distance from the calibrated laser line in
the image, and their RMS distance from the plane in space. The command prints the views used, each
camera's intrinsics with σ, the reprojection error, the worst views, each laser's residuals and the
verdict.

## `real twin`

```text
etendue real twin <run> [--trials N] [--seed S] [--exact] -o <folder>
```

Builds the **twin** of a real calibration and calibrates it: the same cell, the same robot poses
and the same seen points, simulated. `<run>` is the folder `real calibrate` kept; the dataset's
images must still be where it found them, since its detection cache is keyed by them.

- **The truth** is the real calibration's result: the cameras, their poses on the rig and the
  hand-eye, and a laser workflow's planes, one per camera in its frame. No scene and no robot
  model are needed.
- **The views** are the real calibration's: each view's robot pose as the calibration took it, and
  in each view exactly the points the detector found, in its order, projected through the truth.
- **The stripes**, with a laser: each stripe pixel the extractor found is back-projected onto the
  target and moved to the nearest point of the true stripe, where the camera's plane meets the
  target. The twin's stripe has the real one's pixels, extent and gaps, exactly on its plane.
- **The noise** is what the real run implies: calibration-rs's reprojection noise σ on every point,
  on the stripe pixels its laser line noise σ (cameras pooled; a joint solve on the point-to-plane
  distance states its σ in metres, so there the same median-based estimator is taken on the stripe
  pixels' line distances), and on the robot poses the pose error the real calibration weighed its
  pose corrections with.
- **The calibration** is the real run's: the workflow the manifest's topology picks, with its
  default configuration. Hand-eye datasets (`single_cam_handeye`, `rig_handeye`) and a rig's laser
  stage (`rig_handeye_laserline`, `rig_laserline_device`) have a twin. A `rig_laserline_device`
  run fitted its planes on a frozen rig hand-eye calibration: the twin freezes its truth, which is
  that calibration, and the target poses the run took from it. Its σ is conditional on that
  calibration, as the real run's is.

With `--trials N` the twin is observed and calibrated `N` times, with seeds `S, S + 1, …`; with
`--exact` it is calibrated once on noise-free observations, and the closed-loop check (with
lasers, their planes too) says whether it recovers its truth. The output folder is kept as a run: `config.json` names the dataset
and the real run (`twin`), `report.json` holds every trial, `result.json` the first trial's
calibration-rs export, and `gt.json` the twin's ground truth.

It then sets the real run against its twin, per camera:
- the residuals' RMS, real over twin: about 1 when the noise model holds;
- their whiteness across the image (binned on an 8 × 6 grid) and within each view (a 4 × 3 grid
  per view): `Σ n |mean|² / σ²` per degree of freedom, about 1 for white residuals and several
  times 1 where the residuals have a shape a model does not explain;

- with a laser, the stripe residuals' RMS (the line distance in pixels, the residual the laser
  solve minimises, and the distance from the plane in µm), real over twin;

and, with several trials, per parameter: the real σ, the twin's predicted σ and its scatter over
the trials, and how far the real estimate is from the twin's mean, in the twin's σ.

All of it is written as `twin_report.json` in the output folder (without `--exact`): the real
estimate with its σ, both runs' residuals and calibration-rs's verdicts, the noise the twin was
observed with, the comparison above, each camera's mean residual on the 8 × 6 grid (real and
twin), and each view's residuals. It is the document the studio's **Evaluate** workspace
([**Real data**](studio.md#real-data)) shows; its schema is
`schemas/real_twin.schema.json`. A laser plane's
parameters are its normal's components `nx ny nz` and its distance `d` (mm), in its camera's
frame, the sign taken to the truth's. Of the normal, the two components across it carry its
scatter; the third, the one along it, moves only to second order.

A laser rig, re-run from its manifest:

```bash
etendue real calibrate my_laser_rig -o runs/real       # a rig_laserline_device manifest, id in local/datasets.toml
etendue real twin runs/real --exact -o runs/twin_exact  # the twin recovers its planes
etendue real twin runs/real --trials 200 --seed 100 -o runs/twin
```

## `real split-half`

```text
etendue real split-half <run> [--random K] [--seed S] [--procedure <id | file>] -o <report.json>
```

Checks the pose planner's σ (`scenario plan`) on a real calibration's own poses. `<run>` is the
folder `real calibrate` kept, as for `real twin`. Three σ are set side by side:

- **The planner's**, predicted on the twin: the twin's views (the real robot poses and the points
  the detector found) and the noise learnt from the real run. That is its pixel noise σ; its
  view scatter as a per-view term (each view counts for `1 / k` of what white noise would give
  it, so every σ grows by `√k`, as calibration-rs scales its own covariance); and its robot pose
  error, as the prior the calibration weighs its pose corrections with, without the part of the
  corrections that is view-correlated pixel error (calibration-rs's estimate counts that part at
  its white size, so with view-correlated residuals it overstates the robot's error). The
  planner's σ with white views and calibration-rs's robot error, and with exact robot poses, are
  given beside it.
- **The real calibration's**: calibration-rs's covariance of a calibration of every real view,
  which it scales by its view scatter (how much more the views disagree than the residual noise
  predicts).
- **The split-half σ**: the real views are split into two halves, and each half is calibrated on
  its own. The difference of the two halves' estimates is compared with what the planner predicts
  for it, `√(σ_A² + σ_B²)` (about `√2 σ_half`, or twice the whole set's σ). Several splits are
  pooled: the even views against the odd, the first half against the second (in capture order),
  and `K` random halves (seeds `S, S + 1, …`; 8 by default). The pooled ratio of the measured to
  the predicted difference, times the planner's σ, is the split-half σ of the whole set.

Each is given for the **system σ** (how far, in millimetres across the line of sight, the
calibrated cell would place a point it knows in the robot's base frame, over every sighting of the
real views) and for each parameter, grouped. Every calibration runs the planner's model by
default: a rig's hand-eye with the rig refined (calibration-rs's default holds the rig, and its σ
is then conditional on it); a single camera's own workflow. `--procedure` runs another, a built-in
id or a procedure file, as `calibrate --procedure` takes it. The report (`-o`) holds every split,
the three system σ and every parameter's.

**Reading it.** With white views (the planner's model for a synthetic cell, and `scenario
plan`'s), the planner's σ is a lower bound wherever the residuals vary from view to view more than
white noise would (a real board, a real detector): the halves disagree by more than it predicts.
Where the robot pose error dominates the system σ, the planner is only as good as its prior. The
learnt noise model addresses both. On `kuka_1` the planner then agrees with the split-half σ
(0.81 of it). On `DS8` it reads 0.90 or 0.63, depending on which calibration's view scatter it
takes. With 30–40 views, one split-half estimate moves by 0.2–0.3 from one draw of the halves to
the next, so read the ratio as agreement within that spread, not as a precise number.

## `real replay`

```text
etendue real replay <run> --cell <cell.json> -o <folder> [--samples N] [--cpu] [--cover-model none|stated|estimate]
                    [--robot-poses recorded|corrected]
```

Rebuilds the cell of a real calibration, lights it, renders it at every robot pose and
calibrates the images the way the real ones were. The question it answers: if the cell were
exactly what its calibration says, and lit and printed as `cell.json` says, what would its
calibration give? `<run>` is the folder `real calibrate` kept; the dataset's images must still be
where it found them (the views are read from its detection cache). [Replaying a real
calibration](replay.md) is the guide: the cell, the report, closure and covers.

- **The truth** is the real calibration: each camera's calibrated model (`params` as calibrated,
  aspect and Scheimpflug tilt included), its pose on the rig, the hand-eye, the target's pose and
  the robot poses of the views the calibration took. A calibrated pinhole's centre of projection
  *is* the camera's entrance pupil, so each replay camera sits at its calibrated pose with no
  optics of its own: its projection is the calibration's, exactly.
- **The target** is the manifest's board where calibration-rs's target frame puts it: its points
  in etendue's target frame are calibration-rs's turned half a turn about X (etendue's target
  faces +Z towards the cameras, calibration-rs's +Z points into the print). Chessboards,
  ChArUco boards and ring grids (plain and coded) are drawn; a PuzzleBoard is refused. A cell may
  draw another board (`"target": {"type": "board", …}`) at the same pose.
- **The robot** is no robot model: `base` and `tcp` frames in the scene, the tcp posed by the
  recorded `base_se3_tcp` of each view (`baked.json`). calibration-rs refines each view's robot
  pose along with the hand-eye; `--robot-poses corrected` poses the views as it corrected them
  (the poses its hand-eye and target pose were found with), and writes them into the replay's
  dataset. On a rig whose corrections are a few millimetres this is what puts the board where the
  real images have it (see [Replaying a calibration](replay.md#robot-poses)).
- **The light** is the cell's light table, an annulus emitting up (`table`), and a uniform
  `ambient_radiance`. With `"placement": "auto"` the table lies at the rig's station: the rig's
  entrance pupils' centroid at its centre, their mean optical axis along its normal, so the
  cameras look up through its hole at the target. Under an eye-to-hand rig the station is the
  world; an eye-in-hand rig carries the table there, fixed to the rig. `{"frame": "base" | "rig",
  "pose": …}` places it explicitly. With `auto` the report gives the target's height above the
  table (min / median / max), the views whose target reaches below it, and each camera's tilt
  from the table's normal and distance from its axis; a cell that does not fit is reported, not
  forced.
- **The images** are absolute photometric renders (`render --photometric`) at the cameras'
  resolution, 8-bit PNG: the cell's sensor and wavelength, each camera's optics the thin lens with
  its calibrated focal length (`√(fx·fy)`) and tilt at the cell's f-number, focused at
  `optics.focus_distance_m` or at the median target distance, automatic exposure per camera,
  noise on or off (`render.noise`), every sample taken.
- **The calibration** is the real run's: calibration-rs's detectors on the images, the
  manifest's workflow, the run's `--config` changes. The cover follows `--cover-model`: `none`
  (no cover; the default without one in the cell), `stated` (the cell's cover, its thickness
  given; the default with one) or `estimate` (its thickness estimated). The run's own cover
  setting is replaced, and the report states both. A run whose calibration models a cover,
  replayed with a cell that draws none, is warned about on the terminal and in the report's
  `notes`: its images lack the cover's refraction and its shift of the focus. calibration-rs's
  single-camera hand-eye workflow takes a stated cover only (`estimate` is refused for it). A laser workflow's run is replayed by its target images (rig
  hand-eye) with the `handeye` part of its `--config` changes (the rig hand-eye's configuration:
  hand-eye mode, camera model, reference camera), and the report says so. A run's detector
  settings (its `[detector]` table, such as the distortion-aware ring-grid detection) apply to
  the replay too, a laser run's included: the report then gives each camera's detections as the
  result used them (through its lens) and the first pass (`first_pass`). The views come from the
  real run's plain detections, checked against the images its result used (the export's
  `diagnostics.image_manifest`); a run whose second detection kept other views is refused.

The cell, `cell.json` (schema `schemas/photometric_cell.schema.json`):

```json
{
  "version": 1,
  "table": { "inner_radius_m": 0.125, "outer_radius_m": 0.35, "power_w": 2.0, "placement": "auto" },
  "ambient_radiance": 0,
  "wavelength_nm": 405,
  "lens_transmission": 0.9,
  "sensor": { "pixel_pitch_m": 5e-6, "resolution": [640, 480], "well_depth_e": 20000, "read_noise_e": 7, "peak_qe": 0.5 },
  "optics": { "f_number": 4 },
  "exposure": { "type": "auto", "fill": 0.7, "min_s": 1e-5, "max_s": 0.1 },
  "target": "as_captured",
  "surface": "library/targets/eink_ed103tc2_antiglare.json",
  "render": { "samples": 256, "bits": 8, "noise": "on" }
}
```

`sensor` is a sensor part inline or a library file; `surface` a surface (white and black
reflectance, a specular interface, a cover) inline or a library target part's. `optics` may also
give `focus_distance_m` and `pixel_pitch_m` (by default the sensor's). A cell of version 2 may add
`blur` ([Replaying a calibration](replay.md#blur)): each camera's defocus and diffraction in its
images, `examples/cell_table_blur.json`. `examples/cell_table.json`
is this cell, `examples/cell_table_cover.json` the same under a 1.6 mm clear cover of n = 1.5
rendered at 1 024 samples per pixel, and `examples/cell_closure.json` the noise-free, ambient-lit
cell of the closure check. A cell with a cover rendered at fewer than 1 024 samples per output pixel
(its own or `--samples`; a blurred cell renders `samples · supersample²` per output pixel, its
supersampled pixels averaged) is noted in the report's `notes`: under a cover the render's noise
is several times a sensor's below that (about 10 % per pixel at 256), so the cell's contrast,
detection rate and detection error are the render's. (A misassigned image does not depend on the samples.)

The output folder:

| File | What |
|---|---|
| `scene.json`, `baked.json`, `photometric.json` | the cell: `etendue render scene.json baked.json --photometric photometric.json --ambient <the cell's> -o …` renders it again |
| `gt.json` | the ground truth of every view |
| `job.json`, `photometric_report.json` | the render's job and each camera's exposure |
| `dataset/` | the images, `robot_poses.txt` and `dataset.toml`: a calibration-rs dataset (`vcal run` reads it too) |
| `run/` | the replay's calibration, kept like a real run |
| `replay_report.json` | schema `schemas/replay_report.schema.json` |

`replay_report.json` holds the cell; per camera the optics, the exposure and saturated fraction,
the paper and ink levels about the features and their Michelson contrast, the features detected
of those expected and the detected features' RMS distance from their true pixels; the replay's
calibration against its truth (reprojection RMS; per camera `fx, fy, cx, cy`, distortion, tilt and
the pose on the rig; the hand-eye and the target pose in degrees and mm; an estimated cover's
thickness); the real run's residuals beside it; with a blur, per camera its optics, Gaussian σ,
floor and detector ratio (`cameras[].blur`); when the real run measured its blur, the replay's
blur and detections against it (`blur`: see `real blur --replay`; written whether or
not the replay's calibration succeeded); and, with no cover and no noise, the closure check
(reprojection RMS ≤ 0.1 px, hand-eye ≤ 0.1 mm and ≤ 0.01°, both without the turn the
reference camera's principal-point error implies: [Closure](replay.md#closure)). `robot_poses`
says which poses the views took.

```bash
etendue real calibrate my_rig --config my_rig_config.toml -o runs/real
etendue real replay runs/real --cell examples/cell_table.json -o runs/replay
etendue real replay runs/real --cell examples/cell_table_cover.json --cover-model none -o runs/replay_cover_ignored
```

## `real blur`

```text
etendue real blur <run> --cell <cell.json> -o <folder> [--f-number N] [--render-ratio K] [--fixed-tilt]
                  [--replay <replay>]
```

Fits a real camera's blur from its calibration run, for a replay to render. calibration-rs's
detectors measure the blur at every feature they find (`PointBlur`: the covariance of a Gaussian
fitted to the point's image, the pixel included): a ring grid always, a chessboard when the
manifest's `detector.measure_blur` is true. With the run's calibration each feature's point is
known in its camera's frame, so the blur a replay would render there can be predicted and fitted.
Per camera, by a deterministic Nelder–Mead on a soft-L1 loss in σ (0.2 px):

- the pupil magnification and the focus distance from the image plane, which place the plane of
  best focus;
- the azimuth of the physical sensor tilt: how far it is turned about the axis from where the
  calibrated tilt puts it (one parameter; `--fixed-tilt` keeps the calibrated direction);
- the detector ratio $k_d$ at the cell's f-number (`--f-number` states another): only
  $k_d \cdot A$ enters the defocus, so the f-number is stated and the ratio fitted;
- the floor σ beyond defocus, diffraction and the pixel.

`<run>` is the folder `real calibrate` kept, with its images where it found them; the views are
posed by the calibration's corrected robot poses, and the board is seen as the calibration says:
through the cover it states (each point where its refracted ray leaves the cover, its defocus that
of the pattern's image through the slab) and, where a detection meets its projection, with the
blur shifts it estimated. A camera whose fit explains less than 30 % of the variance, or leaves
its pupil magnification, focus or ratio undetermined (a standard error, the larger of the two
below, over half the value), is in focus over the run: its blur is the floor alone. A camera with
fewer than 30 features, or whose features no optics fit, is reported as not fitted
(`undetermined`) and the others are fitted; a fit that stops at an iteration cap is flagged
(`converged`) and warned about.

The output folder holds `blur_report.json` (schema `schemas/blur_report.schema.json`) and
`cell.json`. The report gives, per camera: the fitted values with two standard errors each
(`sigma`, Gauss–Newton on the inliers, which takes the features as independent; `cluster_sigma`,
a jackknife over the views, which allows for what a view's features share and is the one to
quote), the parameters' correlation matrix, the RMS and explained variance (and those of the fit
at the calibrated tilt), a floor-only fit, the fit of the even and of the odd views, the residuals
and the ratio a band alone needs over bands of the fitted σ (one ratio holds across the camera's
σ range if those agree), the lens's plane of best focus and the plane the blur puts free of any
lens model, and what the cell renders. Per camera too, how far a detection lies from its point's
projection with the corrected robot poses and with the recorded ones (`geometry`), and the size
of the corrections. `cell.json` is the given cell with this blur (`blur.cameras`) and its sensor
and surface inline; when the calibration states a cover and the cell's surface has none, the
surface carries the calibration's (polished: calibration-rs states no finish), so the replay
renders it. What the fit can and cannot tell is on the replay page:
[Limits of the fit](replay.md#limits-of-the-fit). The replay's own detector reads a rendered disc with ratio `--render-ratio`
(by default the board's, as measured), so each camera renders at the f-number that gives the
fitted $k_d \cdot A$ under it, with the floor that keeps its Gaussian part.

With `--replay <replay>` (a `real replay` output folder of this run) the replay is also compared
with the run, per camera (`blur_comparison.json`). The replay's side is read against its own
truth (`gt.json`, its detection cache), so a replay whose calibration failed compares too: the
median σ, the σ of features matched by view and board point (RMS and mean of the difference), the
detections, the correlation of the detection maps over the points the real calibration projects
inside each image (per view, its least and its median; and pooled over the views), the
correlation of the two runs' per-view counts, the views the replay loses, the angle between the
two runs' free planes, the ratio each fit needs, the ratio of the replay's detector on its renders
(its fitted ratio at its rendering f-number), each side's RMS residual (the real calibration's
reprojection residual; the replay's detection error against its true pixels) and each side's
noise law `var = a + b·σ²` from those residuals. `--f-number`, `--render-ratio` and
`--fixed-tilt` apply to both fits. A replay none of whose views is a view of the run is refused. A
replay writes the same comparison into its report.

```bash
etendue real calibrate my_rig --config my_rig_config.toml -o runs/real
etendue real blur runs/real --cell examples/cell_table.json -o runs/blur
etendue real replay runs/real --cell runs/blur/cell.json --robot-poses corrected -o runs/replay_blur
etendue real blur runs/real --cell examples/cell_table.json -o runs/blur --replay runs/replay_blur
```

## `real noise`

```text
etendue real noise <id | dataset> -o <report.json> [--sensor <photometric.json>] [--black-level B]
                   [--max-gradient 0.5]
```

Measures a dataset's pixel noise against level from single 8-bit frames, so a sensor model can be
set to the cameras' noise. The dataset is a real one (an id of `local/datasets.toml`, a manifest)
or a rendered one (a folder with its `dataset.json`). Per camera, in its region of the frames
(`roi_xywh`), for the target frames and for the laser frames (the manifest's `laser_images`, or a
capture's `laser_<k>.png` beside each `target_<k>.png`):

- **the codes**: the floor (the lowest code holding 0.1 % of the pixels, where a clipped black
  piles up) and the share at it, percentiles, the ceiling (the code saturated pixels pile up at: a
  camera may clip below 255) and the share saturated;
- **the noise per level**: at every flat pixel, Immerkær's high-pass residual
  `[1 −2 1; −2 4 −2; 1 −2 1]/6`, which removes planes and quadrics and whose output has the noise's
  variance; binned by the pixel's level, each bin's variance clipped at 4 σ. A pixel is flat when
  the gradient of the smoothed image (σ = √2 px) stays under `--max-gradient` DN per pixel (or 1 %
  of the level, if larger) over its 5×5 neighbourhood, and its 3×3 neighbourhood holds no clipped
  code; a bin within 3 σ of the floor or the ceiling is dropped. Each bin also gives its
  *whiteness*, the residual's variance over that of a second difference two pixels wide: 1 for
  noise independent from pixel to pixel, well under 1 for noise smoothed across pixels, which the
  residual reads low;
- **the law** `var = a + b·(level − black)` fitted to the bins, the noise it gives at 30, 80 and
  150 DN (marked when extrapolated), and the sensor it implies: conversion gain `b` DN/e⁻, read
  noise `√(a − 1/12)` DN and in electrons, the electrons at the ceiling. The black level is
  `--black-level`, else the laser frames' floor, else the target frames'.

A single frame holds temporal and fixed-pattern noise alike, and PRNU (`∝ level²`) is not fitted:
it would raise `b`. On etendue's own sensor model the estimator recovers the noise within its
statistics on flat frames and within a few per cent on a blurred ring grid, the gain within 3 %;
where the noise is under about 0.5 DN, rounding is partly cancelled and it reads low (the
measurements are in `docs/measurements/p29_real_noise.md` in the repository).

With `--sensor`, the photometric document's sensor (a `render --photometric` document: its gain,
read noise, dark current, black level, bits, PRNU; its laser frames' exposure and gain) is applied
to noise-free frames at every bin's level and measured by the same estimator, and each bin of the
dataset is set against it (`versus_model`, the ratio of the σs).

```bash
etendue real noise my_rig -o noise.json --sensor photometric.json
etendue real noise datasets/station_render -o noise_render.json --sensor photometric.json --black-level 2
```

## `real station`

```text
etendue real station <run> -o <folder> [--id <id>] [--name <name>] [--lasers <planes.json>]
                     [--pixel-pitch-um P --f-number N --focus-distance-m D] [--range-m NEAR FAR]
                     [--wavelength-nm 405] [--beam-waist-um 100] [--laser-power-mw P]
                     [--emitter-height-mm 0]
```

Writes the rig a real run calibrated as a [library rig](library.md) whose units are the ones
**as built**: every camera with its own calibrated model and pose, not one camera repeated on a
ring. A station scene is assembled from it instead of from invented poses.

- **The frame** is the rig's symmetric one: the origin at the centroid of the cameras' entrance
  pupils, +Z along their mean viewing direction, +X towards camera 0. (calibration-rs's rig
  frame is its reference camera's.)
- **The cameras** keep their calibrated pinholes by default, their frames at the entrance
  pupils. With `--pixel-pitch-um`, `--f-number` and `--focus-distance-m` each becomes a
  [physical camera](physical_cameras.md): the thin lens that has its calibrated focal length, its frame
  moved back to the image plane, and its `params` what those optics derive. The principal point,
  the distortion and the sensor's tilt are the calibration's; its two focal lengths become their
  geometric mean (the command prints by how much they move).
- **The lasers** come from the run's own laser planes, or from `--lasers`: planes from another
  calibration of the same device, one per camera, each in its own camera's frame
  (`n̂·p + d = 0`, metres):

  ```json
  { "version": 1, "planes": [
      { "frame": "cam0", "convention": "unit_normal_offset_m", "normal": [0.0, -0.97, 0.25], "distance": -0.033 }
  ] }
  ```

  A calibration gives a laser's plane and nothing else, so the rest is chosen: the emitter sits in
  the plane at `--emitter-height-mm` along the rig's axis (the pupils' plane by default), beside
  its camera; the fan's central ray runs across the line the plane draws on a surface square to
  the axis; and the fan's angle and reach cover what the camera images of the plane over
  `--range-m` (by default the heights the run's views put the target at), with a 15 % margin.
- **The layout** of the library rig is the symmetric design nearest the units (their mean
  radius and tilt, camera 0's model), for the rig editors. The rig expands to its units.

The folder gets `<id>.json` (the library rig), `target_poses.json` (where each view of the run
put the target, in the rig's frame and etendue's target frame) and `station.json`: the rig in
numbers, and what its lasers draw over the range, as [`project check`](#project-check) notes it.

```text
$ etendue real station runs/rig -o stations/rig --id my_rig --lasers planes.json --range-m 0.08 0.19
6 camera(s), 6 laser(s): pupils 66.00 (from 65.90 to 66.10) mm from the axis, tilted 22.50 (from 22.30 to 22.80)° to it
lasers over 80 to 190 mm along the axis:
  stripes within 0.400° of the image rows, triangulation 9.5° to 21.0°
  polygon: inradius 21.00 mm (sides within 3.00 %) to 5.00 mm (30.00 %), centre within 0.600 mm of the axis
  every camera sees its stripe from 60 to 230 mm
```

## `station import`

```text
etendue station import <station.json> -o <folder> [--sensor <rig>=<file>]…
```

Turns a light station designed in calib-light (`calib-light station-design --export`, a station
document of version 1) into what etendue renders with:

| File | What it holds |
|---|---|
| `lights.json` | The scene lights, in the station frame (the centroid of the rig's entrance pupils, +Z along the mean viewing direction, camera 0 on +X). A flat diffuser table is an `annulus`; its raised-cosine edges are the annulus's `edge_taper`; its `power_w` is everything it emits. Place them in a scene by the rig's pose. |
| `photometric_<rig>.json` | One [photometric document](rendering.md) per rig of the design: its sensor (pitch, resolution, full well, read noise, QE curve, dark current), the wavelength, the lens's transmission at it, the conversion gain and black level, the `target` frame's exposure as the fixed exposure and the `laser` frame's as `laser_frame`. Add `blur` and, for cameras without optics in the scene, `optics`. |
| `levels.json` | The design's predicted electrons at its named poses, per camera and probed point, with the target's pose and the points in etendue's target frame (the design's target frame has +Y print-down and faces −Z). |
| `import_report.json` | The power against the document's own total, the f-number the levels are for, and where each sensor and lens number comes from in the document's words (`datasheet`, `assumed`, …), with its assumptions verbatim. |

A station that is more than flat tables emitting upwards (a wall, a cone, a ring of LEDs, crossed
polarisers) is refused whole: no scene light describes those. The sensor numbers are the
design's, not measurements of a camera: the report says which the design assumed.

`--sensor <rig>=<file>` (repeatable) gives a rig its measured readout instead, the values
[`real noise`](#real-noise) matches on the real camera's frames:

```json
{ "bits": 8, "gain_dn_per_electron": 0.028, "read_noise_e": 7.5, "black_level_dn": 0.0,
  "note": "etendue real noise on the rig's target frames" }
```

The rig's document then takes that bit depth, conversion gain, read noise and black level, and
every frame's exposure (the target frame's and the laser frame's) is scaled by the design's gain
over the measured one, so the design's levels stay where they were; a laser frame keeps its gain
relative to the target frame's. The report records the file and the factor, and gives `measured`
as the provenance of the gain and the read noise. A rig the document does not have is refused.

## `light score`

```text
etendue light score <scene> <scenario> --photometric <document> [-o <score.json>] [--markers <views.json>]
```

Predicts, without a render, what share of a coded ring grid's markers the detector finds in the
cell's light, at every capture: the light on the target from the lights and the enclosure's walls,
what the target's front mirrors, the lens blur, the sensor's levels and the viewing angle. The
studio's [Predicted](studio.md#predicted-what-the-light-lets-the-detector-find) section shows the
same numbers and says where the prediction holds. `-o` writes the score, `--markers` every marker of
every view (levels, blur, the bound on its centre's precision, its chance of being found).

## `light suggest`

```text
etendue light suggest <scene> <scenario> --photometric <document> [-o <suggestions.json>]
                      [--max-lights 4] [--max-power <W>] [--clear-radius 0.15] [--samples 512] [--seed 29]
```

Searches for lights that let the detector find more in the same cell, judged by `light score`. Only
the lights change. They keep out of the cameras' views and each other's way, away from the robot at every capture, and
`--clear-radius` metres from the rig's axis. `--max-power` is the lights' radiant power together
(default: what the cell has, at least 21 W). The same seed gives the same suggestions. `-o` writes
them; each one's `lights` can replace a scene's.

## `glare`

```text
etendue glare <scene> <scenario> [-o <report.json>] [--polygons] [--height MIN MAX]
              [--max-gradient 0.05] [--min-contrast 2] [--grid-cols 64]
```

Where each camera sees the light mirrored in the target's cover, at every capture: the
[mirror footprint](models/photometry.md#checking-a-cell-the-mirror-footprint) and its three
tiers (dark field, edge-free veil, contrast). It takes the scene's first annulus or area light and
its first planar target; the cover, the print's reflectances and the light's taper come from the
scene. It prints, per camera, the share of views passing each tier, the lowest contrast and the
inner radius a ring light would need for a dark field at the camera's worst view, then the shares
over the program and the worst view. `-o` writes the summary and one row per camera and capture
(the footprint's share on the light, the radii and azimuths it covers, the hard-edge flag, the
largest gradient, the lowest and median contrast against the unveiled one); `--polygons` adds the
footprints and their overlap with the light (world points). `--height` keeps the captures whose
target is that far above the light's plane, in metres: a sensor's working range.

The criterion is geometric, on a clear cover: it ignores the light bouncing inside the cover and
the lens's flare. A view is counted only if the camera sees the pattern.

## `scenario from-poses`

```text
etendue scenario from-poses <poses> --robot <id> -o <scenario.json> [--speed-scale S] [--dt T] [--scene <scene>]
```

Builds a stop-and-shoot scenario from tool poses: for each pose a point-to-point move, then a
capture. The poses file is a JSON array of `base_se3_tool` poses, either in the pose format
(`{"rotation": [qx, qy, qz, qw], "translation": [x, y, z]}`) or as `robot_poses.json` rows
(`tx, ty, tz, qx, qy, qz, qw`, with an optional `capture` id that names the capture).

| Option | Default | Meaning |
|---|---|---|
| `--robot <id>` | — | The robot in the scene that moves. |
| `-o`, `--output` | — | The scenario file to write. |
| `--speed-scale` | 0.5 | Fraction of the joint limits the moves use, in (0, 1]. |
| `--dt` | 0.01 | Baking sample period, seconds. |
| `--scene <file>` | — | Check the scenario against this scene: every pose reachable, every move within the limits. |

Feeding a dataset's `robot_poses.json` back in reproduces its viewpoints. The studio's **File ›
Import tool poses…** does the same.

## `scenario sphere`

```text
etendue scenario sphere <scene> --spec <spec.json> -o <scenario.json> [--candidates candidates.json] [--dt 0.01] [--no-occlusion]
```

Calibration viewpoints on spheres around a target, for a sensor the robot carries
(eye-in-hand) or a fixed sensor that sees a target the robot carries (eye-to-hand). The spec is
the JSON a scenario keeps in its `generator`, so `--spec` also takes a generated scenario, to
generate it again:

```json
{"type": "sphere", "robot": "ur5e", "look": "rig", "target": "board",
 "radii_m": [0.45, 0.55],
 "theta": {"min_rad": 0.17, "max_rad": 0.6, "steps": 3},
 "phi": {"min_rad": 0, "max_rad": 6.283185307179586, "steps": 8},
 "roll_rad": [0, 0.3]}
```

| Field | Default | Meaning |
|---|---|---|
| `robot` | — | The robot that carries the sensor, or the target. |
| `look` | — | The sensor: a rig, camera or frame, on the robot's tool or fixed. |
| `look_se3_sensor` | identity | The sensor's axis relative to `look`. |
| `target` | — | The target looked at. |
| `centre_m` | the target's centre | The spheres' centre, in the target's frame. |
| `pole` | +Z (a PuzzlePole: +X) | The direction θ = 0, in the target's frame. |
| `radii_m` | — | The sphere radii. |
| `theta`, `phi` | — | The polar angle from the pole and the azimuth: `steps` angles from `min_rad` to `max_rad`, both included (a full turn counts its start once). |
| `roll_rad` | `[0]` | Rolls of the sensor about its axis. |
| `joint_margin_rad` | 0.05 | Smallest distance of any joint from its limits. |
| `min_sigma` | 0.02 | Smallest singular value of the tool Jacobian (distance from a singularity). |
| `require` | all cameras, 100 %, 2 px | `cameras` that must see the target, the share `min_visible_fraction` of its points each must see, at least `margin_px` inside the image. |
| `speed_scale` | 0.5 | Fraction of the joint limits the moves use. |
| `return_home` | false | Go back to the start configuration at the end. |

The sensor is placed at every radius, polar angle and azimuth, its +Z at the centre and its image
upright, then rolled by each roll angle. Eye-to-hand, the placements are relative to the target:
the robot puts the target where the fixed sensor sees it from there
(`examples/eye_to_hand_ur5e/sphere.json` is such a spec). A placement is kept when the robot reaches it within the
joint margin and away from singularities, and every required camera sees enough of the target,
counting only the points the robot's own links and the scene's parts do not hide
([self-occlusion](models/closed_loop.md#self-occlusion); `--no-occlusion` skips that test).
The kept poses are ordered into a short tour and written as `ptp_pose` moves, each with its joint
configuration stored, and captures. `--candidates` writes every placement and why it was kept or
not.

```text
$ etendue scenario sphere examples/closed_loop_ur5e/scene.json \
      --spec examples/closed_loop_ur5e/scenario.json -o out/scenario.json
24 of 48 candidate poses kept, 22.44 s of motion → out/scenario.json
```

The studio's **Generate poses** panel (Motion workspace) runs the same generator. How it works is
in [Pose generation](models/poses.md).

## `scenario plan`

```text
etendue scenario plan <scene> --spec <spec.json> --budget N -o <scenario.json> [--report plan.json] [--noise-px 0.5] [--dt 0.01] [--no-occlusion]
```

Chooses, from the sphere generator's feasible poses, the `N` that calibrate the cell best. It
predicts, from the calibration's information, the **system σ**: how far across the line of sight
(mm, per image axis) the calibrated cell would place a point it knows in the robot's base frame,
averaged over the target's points as every feasible pose sees them. It adds one pose at a time,
the one that lowers the system σ most, and writes the chosen poses in the generator's tour order.

```text
$ etendue scenario plan examples/closed_loop_ur5e/scene.json \
      --spec examples/closed_loop_ur5e/scenario.json --budget 8 -o out/plan.json
8 of 24 feasible poses: system σ 0.0362 mm (the grid thinned to 8: 0.0462 mm; every feasible pose: 0.0243 mm) → out/plan.json
```

- **What it assumes.** The prediction is of a rig hand-eye calibration that refines the rig
  (`"free": {"refine_rig": true}`) and takes the robot's poses as exact, at `--noise-px` of pixel
  noise per axis. The per-parameter σ it predicts match calibration-rs's own covariance to about
  5 %, and calibrating noisy observations from the chosen poses gives the predicted system
  error (measured on the examples' cells: within 5 %).
- **`--report`** writes the picks in order, the system σ after each (the curve to choose a budget
  from), the evenly thinned grid's σ for comparison (`grid_sigma_mm`, and `grid_sigma_curve_mm`
  for every smaller number), and every parameter's predicted σ. The picks for a budget are the
  first picks of any larger one.
- **Self-occlusion.** A point the robot's links or a part hide from a camera is not a sighting:
  it adds nothing to the information or to the average, so a pose whose view the arm blocks is
  worth only what it still sees (`--no-occlusion` counts every point).
- **The studio's Suggest poses** (Motion → Generate poses) runs the same planner.
- **Eye-to-hand** cells are planned too: the hand-eye is then `rig_se3_base` and the target's
  pose `gripper_se3_target`, and the same check holds (planned 8 poses: 0.0407 mm predicted,
  0.0428 mm measured, against the grid's 0.0485 mm).

## `project check`

```text
etendue project check <dir>
```

Checks a project folder: its manifest, every cell (the scene, the scenario compiled in full, and
the cell's own `photometric.json` against its cameras), every library item, the defaults and the
project's robots. See
[Projects and the library](library.md#checking-a-project).

```text
$ etendue project check examples
project ok: etendue examples: 7 cell(s), library 3 cameras, 3 lasers, 3 lenses, 2 mounts, 6 procedures, 5 rigs, 3 sensors, 4 targets, 0 robot(s)
```

It also notes, for each library rig with lasers, what the lasers draw on a surface square to the
rig's axis, from half the layout's working distance to a fifth beyond it: how far the stripes are
from their cameras' image rows (at the point of the stripe nearest the principal point), and the
polygon the lines close around the axis (its inradius and how unequal its sides are). An
inspection ring is built for stripes along the rows and a regular polygon; a rig as built shows
its tolerances here.

```text
note: library/rigs/ring6_laser.json: lasers from 84 to 200 mm: stripes within 0.00° of the image rows; polygon of inradius 21.7 mm (sides within 0.0 %) to 4.1 mm (0.0 %)
```

With `--bank <dir>` it also notes each copy whose source in that bank has changed since it was
copied.

## `library`

```text
etendue library list [--project <dir>] [--bank <dir>] [--builtin <dir>]
etendue library check <dir>
etendue library import <item.json | robot folder> --into <dir> [--force]
etendue library init <dir> [--name <name>]
```

Works with a user bank (or any folder with `library/` and `robots/`). See
[The bank](library.md#the-bank).

```text
$ etendue library list --builtin examples
builtin  cameras/imx174_lm25hc                    IMX174 + Kowa LM25HC, f/4, focused at 0.5 m
…
29 item(s) and robot(s), 0 problem(s)
```
