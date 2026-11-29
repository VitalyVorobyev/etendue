# P23: studio gaps (G23.1–G23.7)

- **Gates** (`docs/pivot/PLAN.md` P23), thresholds set before measuring:
  - **G23.1 re-renders:** render counts (`web/apps/studio/src/state/renders.ts`) over 3 s of
    playback of `closed_loop_ur5e` in Setup, Images and Motion: the App, the header and the 3-D
    view's React component at most 3 (the play and pause toggles; 12 in Motion, which also follows
    the step at the playhead), the Navigator at most 3; over a 2 s drag of the Optics focus slider
    (`rig3_laser_ur5e`): the App, the header, the 3-D view, the Navigator and the Inspector 0, the
    Optics form more than 5.
  - **G23.2 drafts:** an edited Optics head (name, focus) and Rigs rig (name) come back after a
    reload; a stored head of another shape is dropped for the project's head.
  - **G23.3 kernel errors:** no hand-built display of a kernel error remains: no callout titled
    with a failure's title or "The kernel …"/"Cannot …", no raw first line of an error message,
    no toast built from `describeFailure` outside `KernelError`/`toastFailure`.
  - **G23.4 units:** no number formatted with a unit appended by hand outside `src/units.ts`, no
    local degree constant or unit helper.
  - **G23.5 export and project check:** the studio's export writes the four files of
    `etendue export --captures --trajectory --report --resolved` byte for byte, and nothing else
    in the folder; the project check lists the CLI's problems; the e2e wiring passes and a browser
    shows neither.
  - **G23.6 URDF `<mimic>`:** FK of a fixture arm with mimic joints (a chain of mimics, a
    prismatic mimic, off-path mimics) within 1e-12 of a closed form over 200 random joint vectors;
    the Jacobian equals its analytic derivative (1e-12) and central differences (1e-7); DLS IK
    round trips within 1e-9; G1.1 and G1.2 (`tests/gates.rs`) still pass.
  - **G23.7 byte-stable robot build:** `build.py` run from two different cache folders leaves
    `git status` clean, and the meshes are identical between the two builds.
  - **G0.1** stays at 0 bit mismatches and **G2.1** within its 1.5 MB gzipped budget (the
    kinematics changed); the studio e2e suite stays green.
- Measured 2026-11-29 on commit `161bf26` (branch `p23/studio-gaps`), Apple M-series, macOS;
  Playwright 1.63 Chromium on SwiftShader (the e2e configuration), `cargo test` (debug).

## Procedure

```bash
cd web/apps/studio
bun x playwright test renders.spec.ts drafts.spec.ts tauri_tools.spec.ts   # G23.1, G23.2, G23.5
bun x vitest run --project unit src/panels/KernelError.test.ts src/units.test.ts   # G23.3, G23.4
cargo test --manifest-path src-tauri/Cargo.toml tools                     # G23.5 (Rust side)
cd ../../..
cargo test -p etendue-kinematics --all-features -- --nocapture            # G23.6 (mimic.rs, gates.rs)
uv run --locked --project tools/robot-assets tools/robot-assets/build.py --cache-dir <cache A>
uv run --locked --project tools/robot-assets tools/robot-assets/build.py --cache-dir <cache B>
git status --short assets; shasum assets/robots/*/meshes/*.glb | shasum    # G23.7
```

## Results

### G23.1 re-renders — PASS

Renders counted in each case (`target/e2e/renders/<case>.json`). *Before*: the same spec on the
code before the fix (the counts depend on the frame rate SwiftShader reaches, so they vary from
run to run; the shape does not).

| Case | Component | Before | After | Limit |
|---|---|---:|---:|---:|
| Playback, Setup (3 s) | App, Header, Viewport, Navigator | 19 each | 2 each | ≤ 3 |
| | Inspector (shows the playhead's pose, 10 Hz) | 20 | 16 | — |
| Playback, Motion (3 s) | App / Header / Viewport | 14 / 14 / 14 | 3 / 2 / 2 | ≤ 12 |
| | JointChart, StepList (show the playhead, 10 Hz) | 15 | 13 | — |
| Playback, Images (3 s) | App, Header, CameraGrid, Viewport | 12 each | 2 each | ≤ 3 |
| | CameraView (two cameras, every frame) | 44 | 24 | — |
| Optics focus drag (2 s) | App, Header | 28 each | 0 | 0 |
| | OpticsForm, HeadView, PlaneMap, RangeViews, OpticsReadouts | 28 each | 28 each | > 5 |

Three runs after the fix gave the App 2, 3–4 and 2 renders (Setup, Motion, Images) and 0 in the
drag; the panes that show the playhead vary with the frame rate (Inspector 15–21, CameraView
20–30).

The cause: the Motion workspace's hook, which runs in the App, followed the playhead at 20 Hz in
every workspace. It now follows it only while jogging, and only the step at the playhead in Motion
(`usePlayheadSelect`). The Optics head and the Rigs rig moved from App state to drafts
(`state/draft.ts`) that each pane subscribes to, their analyses computed once per design.

### G23.2 drafts — PASS

`e2e/drafts.spec.ts`: the edited head (name, focus distance) and rig (name) are restored after a
reload; a stored head of another shape (`{"name": "old"}`) is dropped and the project's head
shows. `src/state/draft.test.ts` covers the shape check, the per-project keys and the delayed write.

### G23.3 kernel errors — PASS

`src/panels/KernelError.test.ts`: 0 offenders. Before (on `origin/main`): 17 matches of its
patterns, plus a red text line (the optimiser) and a muted status line (the observations), 19
displays in five styles (warning callouts, error callouts with and without issues, red text,
toasts). After: `KernelError` (an error callout with the message and the document paths) and
`toastFailure`.

### G23.4 units — PASS

`src/units.test.ts`: 0 hand-rolled unit formats (84 before, in 16 files), 0 local `DEG` constants
(13 before) and 0 local unit helpers (8 before). Two inconsistencies fixed on the way: the stripe
figures showed exposures in ms above 1 ms while the exposure slider is in µs (now µs
throughout), and the Library's laser form gave the waist distance in m while Optics gives it in mm
(now mm).

### G23.5 export and project check — PASS

`tools::tests::an_export_writes_what_the_cli_writes` (closed_loop_ur5e): the four files equal
`etendue_cli::export::run`'s byte for byte, and the folder holds those four only. The examples
project checks with no problems; a project naming a missing cell lists that one problem.
`e2e/tauri_tools.spec.ts`: 3 of 3 (the request the studio sends, the dialog with and without
problems, neither item in a browser).

### G23.6 URDF `<mimic>` — PASS

`crates/etendue-kinematics/tests/mimic.rs`: worst FK error against the closed form **1.1e-15**
(position m and rotation rad, over `tcp_pose` and `link_poses`); the Jacobian within 1e-12 of its
analytic derivative and 1e-7 of central differences; 100 of 100 IK round trips within 1e-9;
refused: a mimic of a missing joint, of a fixed joint, a cycle, a manifest that lists a mimic
joint, and a planar joint (by name). `tests/gates.rs` (G1.1 against Pinocchio, G1.2 round trips)
passes unchanged.

### G23.7 byte-stable robot build — PASS

Two builds of the three committed robots, from the main checkout's cache and from a copy of it
elsewhere: `git status --short assets` empty after each, the 21 GLBs identical (aggregate SHA-1
`bf615e21…` both times), G1.3 2.98e-8 m (gate 1e-6). Before the fix every build rewrote 14 mesh
URIs of `assets/robots/igus_rebel_6dof/robot.urdf` to the building machine's absolute cache path;
the committed file held one such path.

### G0.1, G2.1, e2e — PASS

G0.1: 0 bit mismatches (`g01_verify`, bit for bit). G2.1: 865,567 B gzipped (budget
1,572,864 B). Studio e2e: 45 of 45 (the new `renders`, `drafts` and `tauri_tools` specs
included); studio unit tests 112 passed; book demos e2e 11 of 11.
