# ADR 0014: One Studio for the Cell and Its Light

- Status: Superseded by [ADR 0015](0015-light-design-in-etendue.md) (2026-12-22); accepted 2026-12-21
- Date: 2026-12-21

## Context

Two applications grew toward the same task. etendue's studio shows the cell (robot, rigs,
target, lights), renders it and calibrates it. calib-light's studio designs the light and
predicts what it does. On 2026-12-21 the same things were built in both in one day (the reader,
the light table, the camera housings, shadows and exposure), and calib-light's yield model could
not score a design in its own studio, because it needs the scene, scenario and photometric
documents that only etendue's studio has open. A user comparing illumination concepts had to
work in two windows with two pictures of one station.

ADR 0013 split the *libraries* by role (calib-light designs light, etendue judges, two shared
leaf crates) and forbade etendue from taking calib-light as a crate. That split stands. It never
required two front ends.

## Decision

### 1. One application: etendue's studio is the host

The user works in one window. etendue's studio gains a **Light** workspace that holds what
calib-light's studio does: station design, light-field maps and levels, the cell score, the
search. calib-light's own web application is retired when its views have moved (step 3 below);
until then it keeps working unchanged.

### 2. calib-light is a service, not a crate

The studio talks to **`calib-light-server` over its HTTP API**. No etendue crate and no part of
the Tauri shell depends on a calib-light crate. Reasons, all measured on the two workspaces today:

- calib-light depends on `etendue-optics` and `etendue-radiometry` at a git revision; a crate
  dependency back would put two copies of the leaves in one build;
- calib-light takes `ringgrid` 0.20.0, etendue pins calibration-rs's 0.19.3, and
  `check-layering` refuses a second version of a detector-stack crate;
- ADR 0013's rule stays literally true: etendue consumes calib-light through versioned
  documents and, now, a versioned API.

The desktop shell starts the server as a child process on a loopback port it chooses, and stops
the process it started when the window closes. The binary is found as Blender is: a path in the
studio's settings, else `calib-light-server` on `PATH`; its version is checked against a range
stated in `etendue.toml`. Without it the Light workspace says what is missing and the rest of
the studio is unaffected. In a browser (`isTauri()` false) the workspace is absent unless a
server URL is given, as the other native features are.

### 3. Steps

1. **One window** (this ADR's change). The shell manages the server; the Light workspace embeds
   calib-light's own pages from that server in a frame, and two hand-offs cross the boundary as
   documents: *score this cell* (the open cell's scene, scenario and photometric documents to
   `POST /api/cell/score`, the result in the Simulate panel beside the rendered figures) and
   *use this design* (a station document from the Light workspace through
   `etendue station import` into the open project). The frame is a stopgap, stated as one.
2. **One 3-D view.** The Light workspace draws the station in etendue's viewport (`Viewport`),
   and calib-light's panels move in natively, as a view library published from calib-light's
   repository (it stays next to the API it calls) and consumed here as `@vitavision/*` is.
   calib-light's second 3-D view is deleted.
3. **Retire calib-light's web application** and its duplicated station hardware. calib-light
   keeps the server and its CLI for headless searches.

### 4. What does not change

- The single homes for math (ADR 0012, ADR 0013). The frame conversion between the two target
  frames stays in the two places ADR 0013 names.
- The wasm kernel does no I/O and gains no dependency.
- etendue's releases do not bundle calib-light; the server is an optional tool, as Blender is.

## Consequences

- A cell can be scored by calib-light's model without leaving the studio, and a light design can
  be judged by etendue's render without exporting by hand.
- The studio's content security policy must allow a frame and requests to the loopback server
  only. Step 1 sets `"csp": "frame-src 'self' http://127.0.0.1:*"` with
  `dangerousDisableAssetCspModification: true` (the policy was `null`, no policy at all): frames
  are limited to the app and the loopback, and nothing else is restricted, so Tauri adds no
  `script-src` of its own that the wasm kernel and the asset protocol would then need opening
  for. The webview makes no request to the server: the shell does (`calib_light_score`, with
  reqwest, already in the shell's lock through Tauri), so no `connect-src` is needed. A framed
  page from the loopback gets no Tauri IPC (the capabilities name no `remote.urls`).
- Both hand-offs of step 1 go through files. *Score this cell*: the shell writes the open cell as
  calib-light's station files (the scene with absolute paths, its scenario baked to captures with
  `base_se3_tool`, the photometric document with the readout made explicit) in a scratch folder
  and posts their paths; the server reads them. calib-light scores only a ring grid carried by a
  robot, cameras with physical optics, and a fixed exposure, and the studio says which is missing.
  *Use this design*: calib-light's pages cannot hand a document to the studio, so the user exports
  it with `calib-light station-design --export` and picks the file; the UI says so.
- Step 1 leaves two looks side by side (the framed pages keep calib-light's styling) until
  step 2.
- The API becomes a contract between two repositories: the studio states the server versions it
  accepts, and a breaking API change is a breaking calib-light release.
