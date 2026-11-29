# P20d2: the twin's laser (gate T1-laser)

The twin of a laser calibration: the real result's laser planes (one per camera, in its frame) as
the truth beside its cameras, rig and hand-eye, and in each view the stripe where the real
extractor found it. Each real stripe pixel is back-projected onto the target and moved to the
nearest point of the true stripe (the camera's plane met with the target), so the twin's stripe
has the real one's pixels, extent and gaps, exactly on its plane. It is the laser-stripe ground
truth (`GtLaser`, `GtStripe`, `GtStripeView`), observed with the laser noise the real residuals
imply, and calibrated by the real run's laser workflow.

- **Gate T1-laser**, thresholds set before measuring:
  - **(a) exact:** the twin's exact observations recover its planes within 1e-6° (normal) and
    5e-6 mm (distance), four orders of magnitude inside G5.3, and the rest of its truth within
    G5.1;
  - **(b) noisy:** over 200 trials at the noise the twin infers, each plane's std is within 15 % of
    calibration-rs's predicted σ (T1's band): its distance `d`, and the two components of its
    normal across it (the two of the true normal's smallest magnitude; the third moves only to
    second order).
- **Data.** The private laser rigs' paths are lost, so the gate is reproducible without them:
  synthetic laser calibrations stand in for the real run. No public calibration-rs dataset has a
  laser: `vcal sample list` (1.0.0-rc.1) lists `opencv_left`, `opencv_stereo`,
  `opencv_fisheye_stereo`, `kuka_1` and `ds8`.

**Verdict.**
- `rig_laserline_device` (the private rigs' laser stage): **(a) PASS** (planes within 6e-13° and
  6e-13 mm), **(b) PASS** (0.97–1.09).
- `rig_handeye_laserline` (the joint solve): **(a) FAIL** on the normal, 1.0–1.9e-5° against
  1e-6° (distance 1.0–2.0e-6 mm, within its 5e-6); within G5.3 by 500×. **(b) FAIL** on the
  normal, 1.17–3.73 (`d` passes, 0.99–1.06). Both are calibration-rs's joint solve, not the twin:
  see the findings. The bar is not re-set; the joint's (a) and (b) bars are the user's decision.

## When and where

- Measured 2026-11-29, Apple M4 Pro, rustc 1.95.0, release builds.
- etendue commit `3d0c2d2`, branch `p20d2/twin-laser`.
- calibration-rs `1.0.0-rc.1` from crates.io.

## Method

`crates/etendue-cli/tests/twin_laser.rs`: (a) in CI, (b) with
`cargo test --release -p etendue-cli --test twin_laser -- --ignored --nocapture`
(`ETENDUE_T1_TRIALS`, default 200, seeds 100–299). For each stand-in it:
1. calibrates an in-tree scene's observations with white noise (0.2 px on the target points,
   0.5 px per axis on the stripe pixels, seed 7) by its workflow: the stand-in's export
   (calibration-rs's own, as `result.json` keeps it) and the views it took;
2. twins it with `etendue_cli::real::twin_of`, the code `etendue real twin` runs on a kept run
   after rebuilding its views from the detection cache: truth from the export, the views' points
   and stripe pixels, the noise from the residuals;
3. calibrates the twin's exact observations once (a), then 200 noisy trials (b), with the real
   run's workflow at its defaults (as `real twin` does), and sets the stand-in against the twin
   (`real::versus`).

The stand-ins:

| Stand-in | Scene | Workflow | Cameras, lasers | Views | Points | Stripe pixels |
|---|---|---|---|---|---|---|
| `laser_ur5e` | `examples/laser_ur5e` | `rig_handeye_laserline` | 2, one laser both image | 24 | 2592 | 7228 |
| `rig3_laser` | `examples/rig3_laser_ur5e` | `rig_handeye_laserline` | 3, a laser each | 70 | 11340 | 42494 |
| `rig3_frozen` | `examples/rig3_laser_ur5e` | `rig_laserline_device` | 3, a laser each, on its truth as the frozen rig calibration | 70 | 11340 | 42494 |

**The noise the twin infers.** Target points: calibration-rs's reprojection σ (a
`rig_laserline_device` states none, since nothing it solves depends on them: the real target
residuals' RMS per axis). Stripe pixels: calibration-rs's laser line σ when the solve minimised the
line distance in pixels (the `rig_laserline_device` default); the joint solve's default is the
point-to-plane distance, whose σ is in metres and matches no one pixel σ, so there the same
estimator (`1.4826 · median |r|`) is taken on the stripe pixels' line distances, every camera
pooled. Inferred: 0.197–0.201 px and 0.497–0.501 px, against the stand-ins' 0.2 and 0.5.

## (a) exact

The twin's stripe points are on their planes within 1e-12 m in every view (CI checks it). The
twin's exact observations, calibrated:

| Stand-in | normal (deg), worst | distance (mm), worst | mean reprojection (px) | G5.1 / G5.3 | (a) |
|---|---|---|---|---|---|
| `rig3_frozen` | 6.3e-13 | 5.8e-13 | 2.4e-12 | PASS | **PASS** |
| `laser_ur5e` | 1.7e-5 | 2.0e-6 | 1.2e-6 | PASS | **FAIL** |
| `rig3_laser` | 1.9e-5 | 1.0e-6 | 1.7e-6 | PASS | **FAIL** |

**Finding: the joint solve stops at its convergence tolerance, not at machine precision.** Its
mean reprojection at the end is 1.2–1.7e-6 px, as T1's real twins (`kuka_1` 1.7e-6 px,
`p20_twin.md`), and its cameras are as far off (cy to 7.8e-4 px, `cam_se3_rig` to 3.9e-5°); the
planes inherit that. More iterations change nothing (50, 200 and 1000 give the same values to the
last digit): it is the solver's termination tolerance, which etendue's procedures do not expose.
With the cameras frozen (`rig3_frozen`) the same stripes give the planes to 1e-13. So the twin is
exact; the joint solve cannot show it below ~1e-5°. CI holds the joint's planes to G5.3 and checks
the twin's stripes on their planes.

## (b) noisy

**`rig3_frozen` (`rig_laserline_device`): PASS** (gated 0.97–1.09).

| Parameter | std | predicted σ | std / σ | gated |
|---|---|---|---|---|
| rig_cam0 laser nx | 2.722e-5 | 2.774e-5 | 0.98 | yes |
| rig_cam0 laser ny | 2.723e-6 | 2.507e-6 | 1.09 |  |
| rig_cam0 laser nz | 2.877e-5 | 2.649e-5 | 1.09 | yes |
| rig_cam0 laser d (mm) | 1.437e-2 | 1.317e-2 | 1.09 | yes |
| rig_cam1 laser nx | 1.317e-5 | 1.312e-5 | 1.00 | yes |
| rig_cam1 laser ny | 1.847e-6 | 1.859e-6 | 0.99 |  |
| rig_cam1 laser nz | 1.949e-5 | 1.962e-5 | 0.99 | yes |
| rig_cam1 laser d (mm) | 9.652e-3 | 9.745e-3 | 0.99 | yes |
| rig_cam2 laser nx | 1.265e-5 | 1.310e-5 | 0.97 | yes |
| rig_cam2 laser ny | 1.994e-6 | 1.856e-6 | 1.07 |  |
| rig_cam2 laser nz | 2.105e-5 | 1.960e-5 | 1.07 | yes |
| rig_cam2 laser d (mm) | 1.046e-2 | 9.731e-3 | 1.08 | yes |

**`laser_ur5e` and `rig3_laser` (`rig_handeye_laserline`): FAIL** on the normal.

| Stand-in | camera | `d` | normal, gated | cx, cy | hand-eye rx, ry |
|---|---|---|---|---|---|
| `laser_ur5e` | cam_left | 0.99 | 1.06 (ny), 1.53 (nz) | 1.57, 1.82 | 1.86, 1.56 |
| `laser_ur5e` | cam_right | 1.00 | 1.17 (ny), 1.56 (nz) | 1.59, 1.82 | |
| `rig3_laser` | rig_cam0 | 1.06 | 1.31 (nx), 3.73 (nz) | 1.74, 3.76 | 3.76, 1.73 |
| `rig3_laser` | rig_cam1 | 1.04 | 2.49 (nx), 1.97 (nz) | 3.01, 1.98 | |
| `rig3_laser` | rig_cam2 | 1.04 | 2.37 (nx), 2.02 (nz) | 2.96, 2.04 | |

fx, fy, k1, k2 and the hand-eye's rz and translation are within 0.92–1.10 in both.

**Finding: the joint solve's σ is conditional on distortion terms it holds at noisy values.** Its
covariance lists `k3`, `p1` and `p2` of every camera as fixed (and the reference camera's
`cam_se3_rig`): the joint stage holds the higher-order terms at their warm-start values (its
`JointOptimizeConfig::fix` default), and the warm start is the rig hand-eye stage on the same noisy
views, so they scatter from trial to trial while the covariance counts them exact. The decentering
terms trade off against the principal point and the camera's rotation, and the plane normal
follows the camera's rotation: exactly the parameters understated (cx, cy, hand-eye rx and ry, the
normal), while `d`, the focal lengths and the translations hold. It is P20b's finding of the
default rig hand-eye (σ conditional on a held rig, `p20_twin.md`) in the joint laser solve. Not
verified by freeing `p1` and `p2` in the joint stage: etendue's procedures have no option for it,
and the configuration is calibration-rs's. The fix is upstream: the joint stage refining `p1` and
`p2` (or carrying the warm start's covariance of what it holds), a calibration-rs PR for the user
to review.

## The stand-in against its twin (T2's reading for the laser)

The stand-in's noise is white, so these are the readings a real laser run is set against: the
twin reproduces its stripe residual level, and its σ.

| Stand-in | laser RMS, real / twin (px) per camera | real σ / twin std: `d` | normal components |
|---|---|---|---|
| `rig3_frozen` | 1.005–1.007 | 0.92–1.00 | 0.92–1.03 |
| `laser_ur5e` | 1.015, 1.035 | 1.01, 1.01 | 0.65–0.95 |
| `rig3_laser` | 1.005–1.007 | 0.95–0.96 | 0.27–0.76 |

Every real estimate is within 0.17 twin σ of the twin's mean. The joint's real σ / twin std below 1
on the normal is its understated σ (above), on the real side as on the twin's.

The real-run path (`real twin` rebuilding a kept run's views from its detection cache, then
`twin_of`) was checked on `kuka_1` and `DS8` after the change: their twins' exact observations
pass G5.1 as in `p20_twin.md` (a 5-trial smoke of `tests/t1.rs`, not T1's 200-trial scatter).

## Re-running the private rigs

`etendue real twin` reads a `rig_laserline_device` or `rig_handeye_laserline` run that `etendue
real calibrate` kept with calibration-rs 1.0 (a run of an older calibration-rs reads as an error
that says to calibrate it again). With the rig's manifest named in `local/datasets.toml`:

```bash
etendue real calibrate rtv3d -o local/runs/rtv3d
etendue real twin local/runs/rtv3d --exact -o local/runs/rtv3d_twin_exact
etendue real twin local/runs/rtv3d --trials 200 --seed 100 -o local/runs/rtv3d_twin
```

The `rig_laserline_device` twin freezes its truth, the upstream rig hand-eye calibration the run
froze, and the target poses it took from it; its σ is conditional on that calibration, as the
real run's is when the upstream export carries no covariance. A real run's per-camera laser σ are
pooled into one (the observation noise has one laser σ): a camera whose real stripe noise differs
from the pool shows it as a laser RMS ratio off 1.
