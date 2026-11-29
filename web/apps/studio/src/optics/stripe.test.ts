import { describe, expect, it, vi } from "vitest";

vi.mock("@etendue/wasm", () => ({ deriveOptics: (_: unknown, params: unknown) => ({ params }) }));

const { initialHead } = await import("./design");
const { noiseOf, stripeExposure } = await import("./stripe");

describe("stripe exposures", () => {
  it("carry the sensor's noise data and the head's exposure to the kernel", () => {
    const head = { ...initialHead(null), exposure_s: 2e-4, reflectance: 0.3 };
    expect(stripeExposure(head)).toEqual({
      exposure_s: 2e-4,
      reflectance: 0.3,
      sensor: { peak_qe: 0.78, well_depth_e: 32000, read_noise_e: 6 },
    });
  });

  it("say which part's data is missing", () => {
    const head = initialHead(null);
    expect(stripeExposure({ ...head, laser: { ...head.laser, power_mw: null } })).toMatch(/power/);
    expect(stripeExposure({ ...head, laser: { ...head.laser, beam_waist_m: null } })).toMatch(/waist/);
    expect(stripeExposure({ ...head, sensor: { ...head.sensor, noise: { peak_qe: 0.5 } } })).toMatch(/full well/);
  });

  it("take a library sensor's fields that are set", () => {
    expect(
      noiseOf({
        pixel_pitch_m: 5e-6,
        resolution: [10, 10],
        qe_curve: [[500, 0.6]],
        well_depth_e: 1000,
        read_noise_e: null,
      }),
    ).toEqual({ qe_curve: [[500, 0.6]], well_depth_e: 1000 });
  });
});
