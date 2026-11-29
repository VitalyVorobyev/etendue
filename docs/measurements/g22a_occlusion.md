# G22a: robot self-occlusion in the ground truth and the planner

Gate of P22a (`docs/pivot/PLAN.md`, "Next", gap 3).

- Measured 2026-11-29, Apple M4 Pro, Blender 5.2 (the `etendue.toml` pin), GPU.
- etendue commits: G22a(1) and G22a(2) on `45ed6d1`; G22a(3) on `eaad906`; G0.1 and G2.1 on
  `5a73a1d` (branch `p22a/self-occlusion`). Later commits on the branch change no measured path
  (a calibration input guard, `bf691e2`, which none of these views reach).
- calibration-rs `1.0.0-rc.1` (crates.io).

## What was built

`etendue_synth::occlusion`: the meshes `etendue render` draws (every robot link's visual GLB from
`tools/robot-assets`, every scene part's GLB) as occluders, each with a bounding-volume hierarchy
in its own frame. A target point that passes the geometric tests (in front, in the image, facing)
is **blocked** when the open segment from the camera's projection centre (the resolved scene's
camera pose: its entrance pupil) to the point crosses a triangle more than 1 µm from either end;
a laser-stripe point also when the segment from the laser does. The ground truth marks it
(`gt.json` v4), the sphere generator counts only unblocked points, and the planner and
`system_error` leave blocked sightings out. All arithmetic is `+ − × ÷` and comparisons.

**Why these meshes.** They are the triangles Blender renders, so the analytic tier and the render
can disagree only where a pixel samples an edge. URDF collision meshes are not in the repository
(the URDF names upstream STLs), and hulls or capsules are padded by centimetres on a UR5e. Cost:
the UR5e's seven visual meshes are 121 789 triangles; `etendue gt` on `eye_to_hand_ur5e` takes
0.04 s with occlusion against 0.01 s without (reading the GLBs and building the hierarchies
dominates; each test is microseconds).

## G22a(1), analytic shadows: PASS

Thresholds (set before measuring): every point is classified as the closed form says.

`crates/etendue-synth/src/occlusion/tests.rs`, in CI. Boxes (twelve triangles) between an eye
and a 41 × 41 grid of board points at 1 m: a cube on the axis; a bar across the view and a second
block, off-axis; the bar in a turned and shifted frame seen from off the axis. The closed form is
the segment against the box's three slabs (an interval intersection), evaluated with the box
grown and shrunk by 1 nm; a point the two disagree on would lie on the shadow's edge.

| Points | Blocked | Clear | On an edge | Misclassified |
|---|---|---|---|---|
| 5 043 | 708 | 4 335 | 0 | 0 |

Also tested: a point on the face of a mesh behind it (a board on a flange) is not blocked; an
earlier reason (`outside_image`) is kept; a second eye (a laser) blocks; a box read from a GLB
blocks as its triangles do; the BVH against a plain mesh with up to 400 far triangles.

## G22a(2), ground truth against Blender: PASS

Thresholds (set before measuring): every disagreement lies within 2 canonical pixels of a
silhouette in the object-index pass (a pixel is sampled at its centre, ±0.5 px from the point,
and Cycles' 1.5 px pixel filter spreads its samples), and at least 99 % of the sightings agree.

`crates/etendue-cli/tests/g22a_render.rs` (local: Blender). `etendue gt` with occlusion on,
`etendue render` (4 samples, supersampling 1), then every point that passes the geometric tests
is looked up in the EXR's `Object Index` pass at its canonical pixel: the target's index means the
render sees it.

| Example | Sightings | Blocked (ground truth) | Hidden (render) | Disagree |
|---|---|---|---|---|
| `eye_in_hand_ur5e` | 917 | 171 | 171 | 0 |
| `eye_to_hand_ur5e` | 972 | 73 | 73 | 0 |
| total | 1 889 | 244 | 244 | 0 |

Agreement 1.000. **Finding:** two of the examples were already partly blocked, and their ground
truth disagreed with their renders before P22a. In `eye_in_hand_ur5e` the arm hides much of
the board in captures 0, 2 and 4 (at `cap_004` `cam_left` sees 3 corners of 43); in
`eye_to_hand_ur5e` the arm hides 6 and about 30 corners of both cameras at captures 7 and 8. In
`rig3_laser_ur5e` (its generator ran without occlusion) one or two cameras of three lose 8 to 54
corners in three captures. All three still calibrate exactly with occlusion on (G5.1 limits). One view
of `rig3_laser_ur5e` was left with four corners, three on a column: no homography, and Zhang's
initialisation failed for that camera; such a view is now left out (`bf691e2`).

## G22a(3), the planner: PASS

Thresholds (set before measuring): on the planner's examples, measured / predicted system σ
within G18's band (0.85–1.15); no planned view with more than 10 % of its in-image points blocked.

**G18.1 and G18.2 with occlusion on** (`tests/g18_plan.rs`, 100 trials, unchanged as numbers):
their generator specs require every camera to see the whole board, and no feasible candidate is
blocked, so the plans are as before.

| Example | Planned σ predicted | Measured | Ratio | Grid measured |
|---|---|---|---|---|
| `closed_loop_ur5e` | 0.0362 mm | 0.0377 mm | 1.04 | 0.0461 mm |
| `eye_to_hand_ur5e` | 0.0407 mm | 0.0428 mm | 1.05 | 0.0485 mm |

**Blocked candidates** (`tests/g22a_plan.rs`). A first attempt relaxed the eye-to-hand spec
(`min_visible_fraction` 0.6, θ to 0.8 rad): 71 feasible candidates, none blocked, so it did not
test the planner; the same held on `closed_loop_ur5e` and on wider cones up to 1.2 rad. The sphere
generator places the sensor looking at the board from the front, and the arm comes between them
only in a few poses of a three-camera ring. So the gate plans `rig3_laser_ur5e` from its
generator run **without** occlusion: 70 feasible candidates, three of which the arm blocks for one
camera (with occlusion the generator keeps 67). Budget 16: the smallest of 8, 12 and 16 at which
the planner without occlusion picks a blocked pose. 100 trials, 0.5 px, the G18 model
(`rig_handeye`, rig refined).

| Planner | Views with blocked points | Worst view | Predicted | Measured | Ratio |
|---|---|---|---|---|---|
| with occlusion | 0 | 0 % | 0.0279 mm | 0.0275 mm | 0.983 |
| without (before P22a) | 2 (`s1_t2_p2_r0`) | 63 % | 0.0277 mm | 0.0280 mm | 1.011 |

- The planner with occlusion swaps the blocked pose for an unblocked one; without it, it picks a
  pose where one camera of three sees 20 of 54 corners.
- At budgets of 24 and 32 the planner with occlusion also picks blocked poses (worst view 63 %):
  the other two cameras of the ring see the whole board there, and the pose still lowers the
  system σ. The 10 % bound holds at the budgets that matter here; it is a property of this ring,
  not a rule the planner enforces.
- The sightings are what the cell really sees in both cases (the system error is measured with
  occlusion on), so the old planner's ratio is close to 1 too: one blocked camera view among 48
  costs little. Its prediction is the optimistic one (0.0277 against 0.0279 mm).

## G0.1 and G2.1

`node crates/etendue-wasm/tests/node/g01_parity.mjs`, `g01_verify`: 219 176 values, **0 bit
mismatches**, now including observations of `eye_in_hand_ur5e` with a slab occluder (a GLB built
in the probe; the robot meshes are not in CI). G2.1: 903 994 bytes gzipped (≤ 1 572 864; 856 KB
before).

## Procedure

```bash
uv run --locked --project tools/robot-assets tools/robot-assets/build.py      # the meshes
cargo test -p etendue-synth --lib occlusion -- --nocapture                    # G22a(1)
cargo test --release -p etendue-cli --test g22a_render -- --ignored --nocapture   # G22a(2), Blender
cargo test --release -p etendue-cli --test g18_plan -- --include-ignored --nocapture
cargo test --release -p etendue-cli --test g22a_plan -- --ignored --nocapture     # G22a(3)
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json             # G0.1
```
