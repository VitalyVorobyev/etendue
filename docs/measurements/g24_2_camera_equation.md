# G24.2 — the camera equation: radiance to electrons

- Ticket: **P24c-2** (P24, renders as an absolute photometric simulation). Criterion, fixed
  before measuring: on a scene of known radiance, the electrons the render path produces are
  within **3 %** of the camera equation's closed form, at the principal point and at the corners
  (with the falloff), for an untilted and a Scheimpflug-tilted camera; with noise on, P4-6's
  photon-transfer check still passes (gain within 2 %).
- Result: **PASS.** Worst deviation 0.023 % on Blender renders, 0.081 % in the pure-Rust run;
  photon transfer −0.12 % on the part's model, P4-6 itself unchanged (K̂ = 0.25107).
- Measured: 2026-12-11, on etendue commit `c8b78dd` (branch `p24c/photometric-sensor`), Blender
  5.2.2, macOS.

## Model (`etendue-core::photometry`, `etendue-synth::photometry`)

A pixel imaging radiance `L` (W/(m²·sr)) collects `e = L · RI · r · t + i_dark · t` electrons:

- `r = QE(λ) · T · (E₀/L) · pitch² / (h·c/λ)`, the rate at the principal point, with
  `E₀/L = π (D′/2)² cos θ_p / ρ² · cos θ_s` evaluated there (`π / (4 N_w²)` untilted,
  `N_w = N (1 + m/m_p)`; times `cos τ` tilted);
- `RI(p) = E(p)/E₀`, the same expression at the pixel's point on the physical sensor: the exit
  pupil's solid angle with the obliquity at the pupil and at the sensor;
- `t` the exposure: here automatic, the 99.9th percentile of `L · RI` filling 70 % of the well.

The sensor model is then `SensorModel { electrons_per_unit: r t, dark_electrons: i_dark t, … }`
and the image is multiplied by the falloff before it is exposed.

## Procedure

Cameras: the examples' IMX174 + Kowa LM25HC (`examples/library/cameras/imx174_lm25hc.json`:
25 mm, f/4, focused at 0.5 m, 5.86 µm pixels, 1936 × 1216), untilted, and with the sensor tilt
of `examples/laser_scheimpflug_ur5e` (`[0.05, −0.01]` rad). Sensor: `library/sensors/imx174.json`
(32 000 e⁻, QE 0.757 at 550 nm, read noise 6 e⁻, dark 5 e⁻/s), lens transmission 0.9, 12 bits,
black level 64 DN, gain to full scale (0.125969 DN/e⁻), PRNU 0. Scene radiance `A = 0.35`.

1. **Blender** (`crates/etendue-cli/tests/g24_2_render.rs`): the two cameras 1 m up, looking
   straight up, see only the world background; `etendue render --photometric` with
   `--ambient 0.35`, 4 samples, supersampling 2, CPU. The EXR's radiance is checked against `A`;
   electrons are `(DN − 64)/K` over 64 × 64 patches of the PNG, at the principal point and the
   four corners; the closed form is `A · r · t` (from `photometric_report.json`), times the patch's
   mean falloff at the corners: `cos⁴ θ` from calibration-rs's back-projection untilted,
   `photometry::relative_illumination` tilted.
2. **Pure Rust** (`crates/etendue-synth/tests/g24_2.rs`, runs in CI): the same chain on a constant
   canonical image (what Blender gives for the background) through `remap_lut`,
   `remap_image_box`, the falloff map, the automatic exposure and `SensorModel::expose`, binned
   4 × 4 (same field angles and f-number) so it runs in CI; plus a thick lens (`e = 8 mm`,
   `g = 4 mm`, `m_p = 1.47`) tilted `[0.06, 0]`. 16 × 16 patches, read noise and dark current 0.
3. **Photon transfer**: P4-6's two-frame procedure on the model the IMX174 part builds
   (PRNU 1 %, read noise 6 e⁻, dark 5 e⁻/s, 2 ms), and P4-6 itself re-run.

```bash
cargo test --release -p etendue-cli --test g24_2_render -- --ignored --nocapture        # (1), Blender
cargo test -p etendue-synth --features images --release --test g24_2 -- --nocapture       # (2), (3)
cargo test -p etendue-synth --release --test ptc -- --nocapture                           # P4-6
cargo test -p etendue-core --test photometry -- --nocapture                               # closed forms
```

## Result

### (1) Blender

The EXR's radiance is 0.35 at every pixel of both cameras (min = max = A).

| Camera | `r` (e⁻/s per W/(m²·sr)) | `π/(4N_w²)` by hand | `t` (s) | `A·r·t` (e⁻) |
|---|---|---|---|---|
| untilted | 2.853430e6 | 2.853430e6 | 2.243068e-2 | 22 401.5 |
| tilted `[0.05, −0.01]` | 2.849722e6 | (untilted value; × cos τ = 0.99870) | 2.239425e-2 | 22 336.1 |

| Camera | Patch | RI | Measured (e⁻) | Closed form (e⁻) | Deviation |
|---|---|---|---|---|---|
| untilted | centre | 1 | 22 396.4 | 22 401.5 | −0.023 % |
| | top-left | 0.89059 | 19 948.8 | 19 950.6 | −0.009 % |
| | top-right | 0.89075 | 19 955.3 | 19 954.1 | +0.006 % |
| | bottom-left | 0.89069 | 19 953.4 | 19 952.8 | +0.003 % |
| | bottom-right | 0.89084 | 19 958.0 | 19 956.2 | +0.009 % |
| tilted | centre | 1 | 22 334.5 | 22 336.1 | −0.007 % |
| | top-left | 0.91198 | 20 371.4 | 20 370.1 | +0.006 % |
| | top-right | 0.90155 | 20 134.2 | 20 137.1 | −0.014 % |
| | bottom-left | 0.88015 | 19 659.9 | 19 659.1 | +0.004 % |
| | bottom-right | 0.87036 | 19 444.0 | 19 440.4 | +0.018 % |

Falloff over the image: 0.88263 … 1 untilted; 0.86173 … 1.00293 tilted (the tilted sensor's side
nearer the lens, close to the axis, is slightly brighter than the principal point). No pixel
saturates.

### (2) Pure Rust, binned 4 × 4

| Camera | `t` (s) | Worst deviation over the five patches |
|---|---|---|
| untilted thin lens | 1.401930e-3 | 0.081 % (centre; shot noise of 256 px ≈ 0.04 %) |
| tilted `[0.05, −0.01]` | 1.399647e-3 | 0.072 % |
| thick lens, `m_p = 1.47`, tilted `[0.06, 0]` | 1.352756e-3 | 0.041 % |

### (3) Photon transfer

- On the IMX174 part's model: K̂ = 0.125818 DN/e⁻ for 0.125969 configured (−0.120 %).
- P4-6 re-run: K̂ = 0.25107 DN/e⁻ (configured 0.25), the same as its record: the sensor model's
  noise chain is unchanged.

### The closed forms (`etendue-core/tests/photometry.rs`)

- On the axis, untilted, `E/L = π/(4N_w²)` to 1e-12 (thin lens `N_w = 4.3357`, thick
  `4.2314`, at 0.35 m).
- The P22b chain (footprint `(R/f_x)²` under the entrance pupil, `radiometry::signal`) counts
  the same electrons for a patch on the axis at 0.2, 0.35, 1 and 3 m, to 1e-12.
- Untilted, `RI = cos⁴ θ′` (`tan θ′ = tan θ / m_p`) to 8e-16 for `m_p = 1` and 1.47.
- Tilted with `m_p = 1`, `RI` equals each pixel's object-space étendue from the back-projection's
  Jacobian to 5e-13; on the axis, at any tilt and `m_p`, image and object space agree to 1e-11.

## Notes

- Measured with today's EXR radiance (the world background, `--ambient`), before P24c-1 makes
  the scene's emitters absolute; the camera equation does not depend on where the radiance comes
  from.
- Read noise and dark current were on in (1); a 64 × 64 patch averages them away.

## Re-run: every photometric render takes every sample (P24d)

P24d (`5852388`) makes every `etendue render --photometric` a photometric job
(`render.photometric` in the job), so the script renders it with its photometric settings
(adaptive sampling off, caustics, no clamping, deeper bounces) even without version-5 content;
before, procedure (1)'s plain scene was rendered with the version-4 settings. (1) re-run on
etendue commit `df6d99b` (branch `p24d/real-replay`), Blender 5.2.2, 2026-12-12, same command:
**PASS, unchanged.** The EXR's radiance is 0.35 at every pixel of both cameras, and every patch
of both tables above is the same to the digits shown (worst −0.023 %, untilted centre): a
uniform background gives the same radiance with any sampling.

A job without `render.photometric` is byte-identical to before
(`job::tests::only_a_photometric_render_says_so_in_its_job`) and nothing else in `render.py`
changed for it, so G4.1 and P4-5 are not re-run.
