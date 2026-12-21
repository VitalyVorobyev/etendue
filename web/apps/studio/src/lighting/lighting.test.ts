import type { BakedScenario, Iso3Schema, LightSpec, TargetSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { annulusArea, emittersOf, revolvedArea, surfaceRadiance, tint } from "./emitters";
import { WHITE_KEY, exposureFor, irradianceAt, meterWhite } from "./exposure";
import { CLEAR_ROUGHNESS, INK, PAPER, fresnelF0, roughnessFromLobe, targetOptics } from "./material";
import { LightingStore, exposureOf, stationScale } from "./store";
import { LASER_FRAME_STATION, STRIPE_KEY } from "./stripeMeter";

const IDENTITY: Iso3Schema = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };
/** Rotated by π about X: +Z faces down. */
const FLIPPED = (z: number): Iso3Schema => ({ rotation: [1, 0, 0, 0], translation: [0, 0, z] });

function light(shape: LightSpec["shape"], power = 10, id = "l"): LightSpec {
  return { id, parent: "world", parent_se3_self: IDENTITY, power_w: power, color: [1, 1, 1], shape };
}

const ANNULUS: LightSpec["shape"] = { type: "annulus", inner_radius_m: 0.125, outer_radius_m: 0.35 };

describe("emitters", () => {
  it("an annulus is a ring of rectangles of the annulus's area and radiance P/(πA)", () => {
    const ems = emittersOf(light(ANNULUS, 10));
    // 16 around, two rings across (225 mm wide at a 238 mm mean radius).
    expect(ems).toHaveLength(32);
    const area = ems.reduce((s, e) => s + (e.kind === "rect" ? e.width * e.height : 0), 0);
    expect(area).toBeCloseTo(annulusArea(0.125, 0.35), 12);
    const L = 10 / (Math.PI * annulusArea(0.125, 0.35));
    for (const e of ems) expect(e.kind === "rect" && e.radiance).toBeCloseTo(L, 12);
    expect(surfaceRadiance(light(ANNULUS, 10))).toBeCloseTo(L, 12);
  });

  it("radiance follows power and falls with a larger table", () => {
    const base = surfaceRadiance(light(ANNULUS, 10))!;
    expect(surfaceRadiance(light(ANNULUS, 20))).toBeCloseTo(2 * base, 12);
    const wider = surfaceRadiance(light({ type: "annulus", inner_radius_m: 0.125, outer_radius_m: 0.5 }, 10))!;
    expect(wider).toBeLessThan(base);
  });

  it("points, spots and rectangles carry their power", () => {
    const [p] = emittersOf(light({ type: "point", radius_m: 0 }, 4 * Math.PI));
    expect(p).toMatchObject({ kind: "point", intensity: 1 });
    const [s] = emittersOf(light({ type: "spot", cone_angle: Math.PI / 2, blend: 0.2 }, 1));
    expect(s?.kind === "spot" && s.intensity).toBeCloseTo(1 / (2 * Math.PI * (1 - Math.cos(Math.PI / 4))), 12);
    const [r] = emittersOf(light({ type: "area", size_m: [0.2, 0.1] }, 1));
    expect(r?.kind === "rect" && r.radiance).toBeCloseTo(1 / (Math.PI * 0.02), 12);
    expect(emittersOf(light(ANNULUS, 0))).toEqual([]);
  });

  it("an indirect station sends back its albedo over the bowl and wall, per sector weight", () => {
    const shape: LightSpec["shape"] = {
      type: "indirect_annular",
      inner_radius_m: 0.1,
      outer_radius_m: 0.3,
      bowl_rise_m: 0.05,
      side_wall_height_m: 0.04,
      baffle_height_m: 0.02,
      reflector_albedo: 0.9,
      sector_weights: [1, 0, 1, 0],
    };
    const ems = emittersOf(light(shape, 8));
    // Two lit sectors, each a bowl and a wall rectangle.
    expect(ems).toHaveLength(4);
    const flux = ems.reduce((s, e) => s + (e.kind === "rect" ? Math.PI * e.radiance * e.width * e.height : 0), 0);
    // Each lit sector's rectangles have its share of the bowl and wall area: together they
    // send back the albedo of the whole power.
    expect(flux).toBeCloseTo(0.9 * 8, 9);
    for (const e of ems) {
      if (e.kind !== "rect") continue;
      expect(Math.hypot(...e.normal)).toBeCloseTo(1, 12);
      expect(e.normal[0] * e.u[0] + e.normal[1] * e.u[1] + e.normal[2] * e.u[2]).toBeCloseTo(0, 12);
    }
  });

  it("a revolved profile's area is the cone's", () => {
    // A flat ring r 1..2: π(4 − 1).
    expect(
      revolvedArea([
        [1, 0],
        [2, 0],
      ]),
    ).toBeCloseTo(3 * Math.PI, 12);
  });

  it("a colour becomes a tint with its largest channel at 1", () => {
    expect(tint([0.2, 0, 0.4])).toEqual([0.5, 0, 1]);
    expect(tint([0, 0, 0])).toEqual([1, 1, 1]);
  });
});

describe("irradiance and exposure", () => {
  it("matches the closed form of a Lambertian annulus on its axis", () => {
    const L = 3;
    const h = 0.3;
    const ems = emittersOf(light(ANNULUS, L * Math.PI * annulusArea(0.125, 0.35)), 64);
    const e = irradianceAt(ems, IDENTITY, [0, 0, h], [0, 0, -1]);
    const s2 = (r: number) => (r * r) / (r * r + h * h);
    const exact = Math.PI * L * (s2(0.35) - s2(0.125));
    // Rectangles put a ring's area at constant width, not in proportion to the radius: a few
    // per cent, the price of drawing a ring with three.js's rectangular area lights.
    expect(Math.abs(e - exact) / exact).toBeLessThan(0.04);
  });

  it("a point light falls off with the square of the distance and the cosine", () => {
    const ems = emittersOf(light({ type: "point", radius_m: 0 }, 4 * Math.PI));
    expect(irradianceAt(ems, IDENTITY, [0, 0, 2], [0, 0, -1])).toBeCloseTo(0.25, 12);
    // Facing away: nothing.
    expect(irradianceAt(ems, IDENTITY, [0, 0, 2], [0, 0, 1])).toBe(0);
  });

  it("meters the median white over the captures, and exposes it at the key", () => {
    const lights = [light(ANNULUS, 10, "table")];
    const targets: TargetSpec[] = [
      {
        id: "board",
        parent: "world",
        parent_se3_self: IDENTITY,
        geometry: { type: "rectangle", width: 0.1, height: 0.1 },
        surface: { white_reflectance: 0.5, black_reflectance: 0.05 },
      },
    ];
    const sample = (z: number, capture: string | null) => ({
      t: 0,
      joint_positions: [],
      world_se3_frame: [IDENTITY, FLIPPED(z)],
      ...(capture ? { capture: { id: capture } } : {}),
    });
    const baked: BakedScenario = {
      version: 1,
      dt: 0.01,
      frames: ["table", "board"],
      robots: [],
      samples: [sample(0.2, "a"), sample(0.3, null), sample(0.3, "b"), sample(0.4, "c")],
    };
    const white = meterWhite(lights, targets, baked)!;
    const ems = emittersOf(lights[0]!);
    const at = (z: number) => (0.5 * irradianceAt(ems, IDENTITY, [0, 0, z], [0, 0, -1])) / Math.PI;
    expect(white).toBeCloseTo(at(0.3), 9);
    expect(exposureFor(white) * white).toBeCloseTo(WHITE_KEY, 12);
    expect(meterWhite([], targets, baked)).toBeNull();
  });
});

describe("target material", () => {
  it("without surface optics, paper and ink", () => {
    expect(targetOptics(undefined)).toMatchObject({ white: PAPER, black: INK, specular: false });
    expect(PAPER).toBeCloseTo(0.8879, 3);
  });

  it("a cover's finish sets the interface's roughness and index", () => {
    const clear = targetOptics({
      white_reflectance: 0.7,
      black_reflectance: 0.05,
      cover: { thickness_m: 0.0016, refractive_index: 1.6, finish: { type: "clear" } },
    });
    expect(clear).toMatchObject({ specular: true, covered: true, ior: 1.6, roughness: CLEAR_ROUGHNESS, white: 0.7 });
    const matte = targetOptics({
      white_reflectance: 0.2,
      black_reflectance: 0.025,
      cover: { thickness_m: 0.002, finish: { type: "anti_glare", lobe_fwhm_rad: 0.2 } },
    });
    expect(matte.ior).toBe(1.5);
    expect(matte.roughness).toBeGreaterThan(clear.roughness);
    expect(targetOptics({ white_reflectance: 0.5, black_reflectance: 0.1 }).specular).toBe(false);
  });

  it("a lobe's width maps to GGX roughness, wider lobes rougher", () => {
    expect(roughnessFromLobe(0.2)).toBeCloseTo(Math.sqrt(0.2 / 2.574), 12);
    expect(roughnessFromLobe(0.5)).toBeGreaterThan(roughnessFromLobe(0.2));
    expect(roughnessFromLobe(1e-6)).toBe(CLEAR_ROUGHNESS);
    expect(fresnelF0(1.5)).toBeCloseTo(0.04, 12);
  });
});

describe("lighting store", () => {
  it("the exposure is metered, or locked where it was", () => {
    const store = new LightingStore({
      auto: true,
      ev: 0,
      metered: 0.35,
      walls: null,
      brightest: null,
      stripe: null,
      frame: "laser",
      others: false,
    });
    expect(exposureOf(store.get())).toBeCloseTo(2, 12);
    store.set({ auto: false });
    expect(store.get().ev).toBeCloseTo(1, 12);
    expect(exposureOf(store.get())).toBeCloseTo(2, 12);
    // Locked: a brighter light no longer changes the exposure.
    store.set({ metered: 0.7 });
    expect(exposureOf(store.get())).toBeCloseTo(2, 12);
    store.set({ ev: 99 });
    expect(store.get().ev).toBe(8);
  });

  it("a laser frame is exposed for its stripes, the station dimmed; a target frame for the white", () => {
    const store = new LightingStore({
      auto: true,
      ev: 0,
      metered: 0.35,
      walls: null,
      brightest: null,
      stripe: 10,
      frame: "laser",
      others: false,
    });
    expect(exposureOf(store.get())).toBeCloseTo(STRIPE_KEY / 10, 12);
    // The white drawn at 90 µs / 20 ms of its target-frame level: scale × laser exposure = that × target exposure.
    expect(stationScale(store.get()) * exposureOf(store.get())).toBeCloseTo(LASER_FRAME_STATION * 2, 12);
    store.set({ frame: "target" });
    expect(exposureOf(store.get())).toBeCloseTo(2, 12);
    expect(stationScale(store.get())).toBe(1);
    // Locked one EV over the metered white: the laser frame keeps the metered ratio.
    store.set({ auto: false });
    store.set({ ev: 2, frame: "laser" });
    expect(exposureOf(store.get())).toBeCloseTo((4 * (STRIPE_KEY / 10)) / 2, 12);
    // No stripe lands: the laser frame takes the target frame's exposure, the station at full.
    store.set({ stripe: null });
    expect(exposureOf(store.get())).toBeCloseTo(4, 12);
    expect(stationScale(store.get())).toBe(1);
  });

  it("forgets a view style kept from before the one view", () => {
    localStorage.setItem("etendue-studio:lighting", JSON.stringify({ mode: "schematic", auto: false, ev: 1.5 }));
    const store = new LightingStore();
    expect(store.get()).not.toHaveProperty("mode");
    expect(store.get()).toMatchObject({ auto: false, ev: 1.5, frame: "laser" });
    store.set({ frame: "target" });
    expect(JSON.parse(localStorage.getItem("etendue-studio:lighting")!)).toEqual({
      auto: false,
      ev: 1.5,
      frame: "target",
    });
    localStorage.removeItem("etendue-studio:lighting");
  });

  it("notifies only on a change", () => {
    const store = new LightingStore({
      auto: true,
      ev: 0,
      metered: null,
      walls: null,
      brightest: null,
      stripe: null,
      frame: "laser",
      others: false,
    });
    let calls = 0;
    const stop = store.subscribe(() => calls++);
    store.set({ frame: "laser" });
    store.set({ frame: "target" });
    stop();
    store.set({ frame: "laser" });
    expect(calls).toBe(1);
  });
});
