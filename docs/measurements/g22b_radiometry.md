# G22b: stripe radiometry and SNR

- **Gate G22b** (`docs/pivot/PLAN.md` P22b), thresholds set before measuring:
  - **hand calculations:** a head's stripe (peak irradiance, the peak pixel's power, signal
    electrons, noise, SNR) matches a hand calculation from closed forms on three documented cases,
    relative error ≤ 1e-9; the saturation flag agrees with signal + dark ≥ full well;
  - **scaling:** the signal is proportional to the laser power, the exposure, the reflectance and
    the QE, and the light through the pupil to `1/N²`, each within a relative 1e-12; the SNR rises
    with power;
  - **recommendations:** at the summary's exposure and power for a target SNR the dimmest point
    reaches it, and at its saturating exposure and power the brightest point fills its well,
    within a relative 1e-9;
  - **G0.1** stays at 0 bit mismatches with the stripe map and summary in the probe;
  - **G2.1** stays within its 1.5 MB (1,572,864 B) gzipped budget;
  - **studio:** e2e green, with a new test of the SNR view (`e2e/optics_snr.spec.ts`).
- Measured 2026-11-29 on commit `70a85cf` (branch `p22b/radiometry`), Apple M-series, macOS,
  Node 24.20.0 (wasm, release), `cargo test` (debug).

## Procedure

```bash
cargo test -p etendue-core --test radiometry -- --nocapture
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c
(cd web/apps/studio && bun run test:e2e)
```

**The cases** (`crates/etendue-core/tests/radiometry.rs`): a 25 mm lens focused at 0.35 m on an
IMX174-like sensor (5.86 µm, 32,000 e⁻ well, 6 e⁻ read noise), the laser's fan half-angle 0.26 rad.

| Case | Optics | Laser | Point | Exposure |
|---|---|---|---|---|
| 1 | thin lens, f/4 | 660 nm, 30 mW, waist 50 µm at 0.35 m, parallel to the axis 30 mm off it | 10 mm along the line, 0.35 m out | 20 µs, ρ 0.5, QE 0.6 |
| 2 | thick lens (gap 4 mm, pupil 3 mm off H), f/5.6 | 660 nm, 1 mW, waist 50 µm at 0.3 m, 100 mm off axis aimed at it 0.35 m out | on the axis | 1 ms, ρ 0.3, QE 0.55, dark current 120 e⁻/s |
| 3 | gap 2 mm, pupil −4 mm, f/4 | 532 nm, 200 mW, waist 30 µm at 0.3 m, as case 1 | −20 mm along the line, 0.32 m out | 5 ms, ρ 0.9, QE 0.7, 10,000 e⁻ well |

The hand calculation uses the derived pinhole's `fx`, `fy` and the entrance pupil's position for
the geometry (`u = fx·X/Z + cx`), the camera model's CoC and Airy disc for the blur, and the
closed forms of `book/src/models/radiometry.md` for the rest.

## Results: PASS

**Hand calculations** (gate ≤ 1e-9):

| Case | E₀ (W/m²) | Φ (W) | S (e⁻) | σ (e⁻) | SNR | Saturated | Worst rel. err |
|---|---|---|---|---|---|---|---|
| 1 | 2.5707e3 | 3.7057e-10 | 14,774.8 | 121.70 | 121.40 | no | 9.6e-14 |
| 2 | 5.6088e1 | 3.0034e-12 | 5,488.3 | 74.33 | 73.84 | no | 5.6e-11 |
| 3 | 7.7963e3 | 1.1526e-9 | 10,803,516.7 | 3,286.88 | 3,286.86 | yes | 1.2e-13 |

Case 2's 5.6e-11 is the central difference of the projection along the tilted laser plane's
normal (the beam's imaged width), which the hand calculation takes analytically.

**Scaling** (gate ≤ 1e-12): ×3 power → ×3.000000000000000 signal (1.5e-16); ×3 exposure → ×3
(1.5e-16); ×½ reflectance → ×½ (0); ×½ QE → ×½ (0); f/4 → f/8 → ¼ of the light through the
pupil (0). The SNR rises monotonically over 5–200 mW.

**Recommendations** (gate ≤ 1e-9), case 2's head over a 280–400 mm × 40 mm window on 17 × 13,
target SNR 25: min SNR 25.08 at 1 ms; 0.994 ms or 1.0 mW for SNR 25 (rel. err 1.4e-16 and 0);
the brightest point saturates at 5.46 ms or 5 mW (rel. err 2.3e-16 both).

**G0.1:** 218,358 values, the stripe map's 1,728 values (16 × 12 × 9 fields) and the summary
among them, **0 bit mismatches**.

**G2.1:** 855,927 B gzipped (54 % of the budget), up from 843,915 B in `calibration_rs_1_0`
(+12 KB: the radiometry and the `erf`).

**Studio:** the e2e suite passes, `optics_snr.spec.ts` included: the SNR and Signal maps, the
exposure for SNR 20 reaching it, the power for SNR 40 reaching it, and saturation at 20 W shown
in the readouts and the map.

## The examples' head in the studio

Not a gate: the default head of `book/src/models/heads.md` with the examples' parts (IMX174 QE
curve → 0.58 at 660 nm, StingRay 30 mW), 100 µs on ρ 0.5: dimmest point 8,190 e⁻ (SNR 90.3),
brightest 76.9 k e⁻ (27.1 % of the window saturates); SNR 20 needs 5.3 µs or 1.59 mW, saturation
begins at 41.6 µs or 12 mW.
