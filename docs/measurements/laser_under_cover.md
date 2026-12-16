# Lasers over a covered target: the closed loop on exact observations

> **Note of 2026-12-16 (later the same day).** This is the record of the top-face model, which
> etendue now calls `laser_scatter = cover_top` and applies by default to an anti-glare cover:
> the cells below have one, so the record stands for them. A study of real laser frames then
> showed that a **clear** cover does not scatter the line on its top face: the line scatters on
> the ink layer under it. etendue models that since
> [laser_ink_layer_scatter.md](laser_ink_layer_scatter.md), which replaces the first item of
> "What is assumed" below. The tests moved: the ground truth's are in
> `cargo test -p etendue-synth --test laser_cover`.

A laser line on a covered target is modelled as scattering on the cover's top face
(calibration-rs's `laser_scatter = "cover_top"`): `etendue gt` cuts the stripe on the plane the
cover's thickness above the pattern and projects its points directly, and `etendue calibrate`
states the dataset's cover to every workflow that models one (`--cover-model`, automatic by
default). This record is the closed loop of that model on exact observations: no gate of its
own, G5.1's and G5.3's limits.

It measures the ground truth and the calibration against each other. It does not measure the
render (Blender was not run), and it says nothing about where a real cover scatters a real line.

## When and where

- Measured 2026-12-16 on an Apple M4 Pro, rustc 1.95.0, calibration-rs 1.4.0.
- etendue branch `laser/under-a-cover`, commit `403c00b`.
- `cargo test -p etendue-cli --test calibrate_cover -- --nocapture` and
  `cargo test -p etendue-synth --test dataset`; CI runs both.

## The cells

`examples/laser_ur5e` and `examples/closed_loop_ur5e` with a 2 mm cover of index 1.5 over the
target (an anti-glare top), their own scenarios.

## Ground truth (`etendue-synth`, `tests/dataset.rs`)

| Check | Result |
|---|---|
| every stripe point's height in the target frame | exactly the cover's thickness |
| a visible stripe point against the laser's true plane in the camera frame | within 1e-12 m |
| its pixel against the direct projection of that point | within 1e-9 px |
| the pattern's points, by contrast | seen through the glass (off their direct projection) |
| the stripe against the bare target's, same captures | displaced across its line in more than half the captures |

## Calibration (`etendue calibrate`, exact observations)

| Cell | Workflow | Cover model | Mean reprojection px | Laser normal deg / distance mm | Hand-eye deg / mm | Closed loop |
|---|---|---|---|---|---|---|
| rig of two cameras and a laser | `rig_handeye_laserline` | auto (stated) | 2.0e-8 | 1.3e-7 / 1.0e-8 (worst camera) | 1.3e-7 / 7.8e-8 | PASS |
| the same | the same | `none` | — | — | — | FAIL, as it must |
| rig of two cameras | `rig_handeye` | auto (stated), and `estimate` | 2.0e-8 | — | 1.3e-7 / 7.8e-8 | PASS |
| the same, told half the thickness | the same | `stated` | 7.7e-3 | — | — | — |
| the same, told half the thickness | the same | `estimate` | 1.8e-7 | — | — | — |
| triangulation head (one camera, its laser) | `laserline_device` | auto (stated) | 1.4e-7 | 1.4e-6 / 1.9e-7 | **1.2e-2 / 0.71** | **FAIL** (hand-eye) |

## The head's hand-eye

The head's plane and camera close. Its hand-eye does not, by 0.71 mm and 0.012°:
calibration-rs's single-camera hand-eye workflow models no cover, so that stage sees the pattern
where the glass displaces it. The automatic model gives the workflow no cover, and `stated` or
`estimate` asked of it is an error. The test pins the failure
(`a_head_recovers_its_plane_over_a_cover_but_not_its_hand_eye`); it is an upstream gap, open.

## What is assumed, not measured

- **Where the line scatters.** `cover_top` is the model of a matte or anti-glare top. A polished
  (`clear`) cover is treated the same way, though it would show the line mostly on the pattern
  beneath, refracted; neither etendue nor calibration-rs models that.
- **How bright the stripe is on the cover.** The render's compositor gives the top face the
  cover's Fresnel reflectance at normal incidence as a Lambertian albedo (0.04 at index 1.5;
  the uncommitted code this replaces had a constant 0.08). It sets the stripe's level against the
  dimmed scene, not its position or width. No render was compared with it.
