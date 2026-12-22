# Architecture Decision Records

Format follows calibration-rs: `# ADR NNNN: Title`, then `- Status:` and `- Date:`, then
Context / Decision / Consequences / Alternatives considered / References.

Status legend:
- **Proposed**: written, awaiting user review.
- **Accepted**: approved.
- **Superseded**: replaced by a later ADR, which is named in the record.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-pivot.md) | Pivot to a family of independently published packages | Accepted |
| [0002](0002-frame-tree.md) | Frame tree | Accepted |
| [0003](0003-baking.md) | Kinematics runs once, in Rust — baked scenarios | Accepted |
| [0004](0004-canonical-render-camera.md) | Canonical render camera and remap LUT | Accepted |
| [0005](0005-blender-renderer.md) | Blender is a thin renderer | Accepted |
| [0006](0006-ground-truth.md) | Analytic ground truth and calibration-rs dataset emission | Accepted |
| [0007](0007-tauri-studio-shell.md) | A Tauri shell for the studio, with the kernel kept in wasm | Accepted |
| [0008](0008-physical-optics.md) | Physical optics in the scene, and the component library | Accepted |
| [0009](0009-project-folder.md) | The project folder | Accepted |
| [0010](0010-component-bank.md) | A layered component bank | Accepted |
| [0011](0011-calibration-procedures.md) | Calibration procedures | Accepted |
| [0012](0012-optics-crate.md) | One lens and blur model, in its own crate (`etendue-optics`) | Proposed |
| [0013](0013-ecosystem-layering.md) | The ecosystem's dependency rules and the radiometry crate (`etendue-radiometry`) | Accepted |
| [0014](0014-one-studio.md) | One studio for the cell and its light | Superseded by 0015 |
| [0015](0015-light-design-in-etendue.md) | Light design is a crate of etendue (`etendue-light`) | Accepted |
| [0016](0016-polarisation-in-the-render.md) | Polarising films are applied to the render, not traced | Accepted |

Gate results referenced by these ADRs are in [`docs/measurements/`](../measurements/).
