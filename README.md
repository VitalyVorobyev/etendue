# etendue

[![CI](https://github.com/VitalyVorobyev/etendue/actions/workflows/ci.yml/badge.svg)](https://github.com/VitalyVorobyev/etendue/actions/workflows/ci.yml)
[![Docs](https://github.com/VitalyVorobyev/etendue/actions/workflows/publish-docs.yml/badge.svg)](https://vitalyvorobyev.github.io/etendue)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

etendue designs camera and laser sensors, lays them out on robots, and generates synthetic
calibration datasets with exact ground truth — then calibrates them and tells you how close the
calibration came to the truth.

![etendue studio: the closed-loop calibration example in the Scene workspace, with textured UR5e arm, worktable, calibration rig, and target](docs/media/workcell-hero.webp)

<table>
<tr>
<td width="50%"><img src="docs/media/workcell-orbit.webp" alt="Animated orbit around the textured 3D calibration workcell" width="100%"/></td>
<td width="50%"><img src="docs/media/rig3-laser-cell.webp" alt="Three-camera triangulation rig and robot trajectory around an ABB IRB 1200 cell" width="100%"/></td>
</tr>
<tr>
<td align="center"><em>Textured UR5e workcell orbit (<code>closed_loop_ur5e</code>)</em></td>
<td align="center"><em>3-camera laser rig trajectory on an IRB 1200 cell (<code>rig3_laser_ur5e</code>)</em></td>
</tr>
</table>

## What it does

- **Library & Visual Designers**: manage sensors, lenses, lasers, cameras, heads, rigs, mounts,
  targets, robots, illumination stations, and calibration procedures across built-ins, your shared
  bank, and the active project — with visual editors, the **Head Designer** (Scheimpflug,
  optimiser, lens search), and the **Rig Designer** (stereo/ring volumetric coverage).
- **Scene & Motion**: assemble a textured 3-D workcell around a Universal Robots UR5e, ABB IRB 1200
  or igus ReBeL with soft-shadow overhead soft-box lighting, machined rig mounts/housings, and
  per-sector 405 nm PTFE illumination bowls; inspect dynamic scene controls (interactive 16-sector
  LED ring, cover-glass state, poses) separately from collapsed **Hardware specs**; program
  jerk-limited point-to-point and linear moves, jog in joints/Cartesian, preview non-overlapping
  side-by-side **Camera Views**, or generate and rank calibration viewpoints on spheres around the
  target.
- **Ground truth & Synthetic images**: every camera's true model and pose, the hand-eye transform,
  and the pixel of every target corner and laser-stripe point in every view as
  [calibration-rs](https://github.com/VitalyVorobyev/calibration-rs) datasets. Blender renders
  photometric captures — including covers, defocus/diffraction blur, laser stripes, and
  [calib-light](https://github.com/VitalyVorobyev/calib-light) 405 nm `indirect_annular`
  multi-sector bowl stations — mapped onto physical sensor noise.
- **Targets**: chessboards, ChArUco boards, marker boards, PuzzleBoards and coded RingGrids
  (`PuzzlePole`), drawn, ground-truthed and detected, every label checked against the truth.
- **Simulate (Synthetic & Real Replay)**: generate synthetic datasets, calibrate from exact, noisy
  or detected observations with staged procedures, compare estimates in 3-D beside the truth, or
  import real `calibration-rs` datasets, exports (`calibration.json`), and standalone scenes directly
  in the desktop app to twin, blur-fit, and photometrically replay your cell.
- **Pose planning**: suggest the robot poses that calibrate the cell best for a pose budget,
  ranked by the predicted error of a measured point in the robot's base, in mm.

## Install

Download the desktop app and the command line from the
[latest release](https://github.com/VitalyVorobyev/etendue/releases/latest):

| Platform | Desktop app | Command line |
|---|---|---|
| macOS (Apple silicon) | `etendue-studio-<version>-aarch64-apple-darwin.dmg` | `etendue-cli-<version>-aarch64-apple-darwin.tar.gz` |
| Windows (x64) | `…-x86_64-pc-windows-msvc.msi` or `…-setup.exe` | `etendue-cli-<version>-x86_64-pc-windows-msvc.zip` |
| Linux (x64) | `…-x86_64-unknown-linux-gnu.AppImage` or `.deb` | `etendue-cli-<version>-x86_64-unknown-linux-gnu.tar.gz` |

`SHA256SUMS.txt` in the release lists every file's checksum. The builds are not signed yet: on
macOS open the app the first time with right-click → **Open**; on Windows choose **More info →
Run anyway**. Rendering needs [Blender 5.2](https://www.blender.org/download/); everything else
works without it. The [installation chapter](https://vitalyvorobyev.github.io/etendue/installation.html)
has the details and how to build from source.

## Quick start: the studio

1. Open **etendue studio**. The first time it opens the built-in examples; pick another cell from
   the **File** menu, open your own project with **File › Open project…**, or import a scene or
   dataset with **Import…** (**File › Import…**, also pinned directly next to **File** in the desktop app).
2. **Library** manages your project, bank, and built-in items across four tabs: **Components**
   (visual editors for optics, targets, mounts, and procedures with collapsible secondary folds and
   a sticky action bar), **Head Designer**, **Rig Designer**, and **Stations & Robots** — add any
   component or rig directly into the active cell.
3. **Scene** shows the textured 3-D workcell. Edit dynamic controls (joint angles, capture poses,
   target cover state, and the interactive 16-sector 405 nm illumination LED ring) separately from
   collapsed **Hardware specs**, or open the bottom **Camera Views** (side-by-side live sensor
   split) and **Motion** docks (`Program`, `Jog`, `Generate poses`).
4. **Simulate** places the 2-step **Simulation Workflow** in the left dock beside a vertical
   **3-D Viewport / Observations** stack, unifying synthetic dataset generation & calibration
   (**Active 3D Scene**) with **Real Dataset & Replay** (importing real datasets,
   `calibration.json` exports, or replays with live 3-D rig preview).

## Quick start: the command line

```bash
etendue validate  scene.json scenario.json          # check the cell; every move reachable and within limits
etendue gt        scene.json scenario.json -o out   # ground truth: gt.json, dataset.json, robot_poses.json
etendue calibrate out                               # calibrate the exact observations, compare with the truth
etendue render    scene.json scenario.json -o out --supersample 4 --samples 16 --sensor sensor.json
etendue detect    out                               # features.json, checked against the truth
etendue calibrate out --features out/features.json  # calibrate from the rendered images
```

`etendue <command> --help` describes every option. The examples are in [`examples/`](examples/).

## Documentation

- **The book**: https://vitalyvorobyev.github.io/etendue — installation, concepts, the user guide,
  and the models behind the tools.
- **Tutorials**: [your first synthetic dataset](https://vitalyvorobyev.github.io/etendue/tutorials/first_dataset.html),
  designing a head, laying out a rig, programming a robot, and the command-line pipeline.
- **File formats**: JSON Schemas in [`schemas/`](schemas/), described in the
  [book](https://vitalyvorobyev.github.io/etendue/formats.html).
- **API**: the Rust crates and the `@etendue/wasm` package, at
  https://vitalyvorobyev.github.io/etendue/api/.
- **Contributing**: [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
