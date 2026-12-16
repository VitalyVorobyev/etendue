/**
 * A scene light (`LightSpec`, etendue-scene's `light.rs`) as real-time emitters: the pieces a
 * three.js scene can draw, with radiometric strengths derived from the light's power and size.
 *
 * Units are radiometric throughout and three.js takes them as its photometric ones (it only
 * ever multiplies them): a rectangle's radiance `L` in W/(sr·m²) is a `RectAreaLight`'s
 * intensity, a point's or a spot's radiant intensity `I` in W/sr a `PointLight`'s or
 * `SpotLight`'s. One exposure (`exposure.ts`) maps the result to the display, so only ratios
 * matter: doubling a light's power doubles what it lights, and spreading the same power over a
 * larger table lowers its radiance.
 *
 * This is a real-time approximation for the studio, not the photometric reference (that is
 * the Blender render, P24): rectangles stand in for rings, the bowl of an indirect station is
 * one ring of tilted rectangles, and nothing casts a shadow.
 */

import type { LightSpec } from "@etendue/wasm";

export type Vec3 = readonly [number, number, number];

/** A Lambertian rectangle of uniform radiance, in the light's frame. */
export interface RectEmitter {
  kind: "rect";
  /** Centre. */
  center: Vec3;
  /** Unit emission direction (the rectangle's normal). */
  normal: Vec3;
  /** Unit in-plane axis along `width`, orthogonal to `normal`. */
  u: Vec3;
  /** Extent along `u`, m. */
  width: number;
  /** Extent along `normal × u`, m. */
  height: number;
  /** Radiance, W/(sr·m²). */
  radiance: number;
}

/** An isotropic point. */
export interface PointEmitter {
  kind: "point";
  center: Vec3;
  /** Radiant intensity, W/sr. */
  intensity: number;
}

/** A cone along the light's +Z. */
export interface SpotEmitter {
  kind: "spot";
  center: Vec3;
  /** Unit axis. */
  axis: Vec3;
  /** Half the cone's full angle, rad. */
  halfAngle: number;
  /** Soft-edge fraction, `[0, 1]`. */
  penumbra: number;
  /** Radiant intensity inside the cone, W/sr. */
  intensity: number;
}

export type Emitter = RectEmitter | PointEmitter | SpotEmitter;

/** Segments a ring is cut into when none are asked for. */
export const RING_SEGMENTS = 16;

/** The light's colour as a tint: its linear RGB scaled so the largest channel is 1. */
export function tint(color: readonly [number, number, number]): [number, number, number] {
  const m = Math.max(color[0], color[1], color[2]);
  if (!(m > 0)) return [1, 1, 1];
  return [color[0] / m, color[1] / m, color[2] / m];
}

/** The area of an annulus. */
export function annulusArea(inner: number, outer: number): number {
  return Math.PI * (outer * outer - inner * inner);
}

/**
 * Rings of rectangles in the `z = 0` plane between radii `inner` and `outer`, emitting along +Z
 * with `radiance`: `n` around, and enough rings across that each is at most about half its mean
 * radius wide (a rectangle puts its area at the wrong radii the wider it is). Each rectangle is
 * its ring's width radially by the arc length at the ring's mean radius, so together they have
 * the annulus's area.
 */
function flatRing(inner: number, outer: number, radiance: number, n: number): RectEmitter[] {
  const rings = Math.min(4, Math.max(1, Math.ceil((4 * (outer - inner)) / (outer + inner))));
  const out: RectEmitter[] = [];
  for (let k = 0; k < rings; k++) {
    const r0 = inner + ((outer - inner) * k) / rings;
    const r1 = inner + ((outer - inner) * (k + 1)) / rings;
    const mid = 0.5 * (r0 + r1);
    const arc = (2 * Math.PI * mid) / n;
    for (let i = 0; i < n; i++) {
      const phi = (2 * Math.PI * (i + 0.5 * ((k % 2) + 0.5))) / n;
      const [c, s] = [Math.cos(phi), Math.sin(phi)];
      out.push({
        kind: "rect",
        center: [mid * c, mid * s, 0],
        normal: [0, 0, 1],
        u: [c, s, 0],
        width: r1 - r0,
        height: arc,
        radiance,
      });
    }
  }
  return out;
}

/** The profile of an indirect station's bowl: `z = rise · u²` from `r_in` to `r_out`. */
function bowlProfile(inner: number, outer: number, rise: number, steps = 32): [number, number][] {
  const pts: [number, number][] = [];
  for (let k = 0; k <= steps; k++) {
    const u = k / steps;
    pts.push([inner + (outer - inner) * u, rise * u * u]);
  }
  return pts;
}

/** The area of the surface of revolution of a profile `(r, z)` about the z axis. */
export function revolvedArea(profile: readonly (readonly [number, number])[]): number {
  let area = 0;
  for (let k = 1; k < profile.length; k++) {
    const [r0, z0] = profile[k - 1]!;
    const [r1, z1] = profile[k]!;
    area += Math.PI * (r0 + r1) * Math.hypot(r1 - r0, z1 - z0);
  }
  return area;
}

type IndirectShape = Extract<LightSpec["shape"], { type: "indirect_annular" }>;

/**
 * An indirect station: the LEDs' power lands on the bowl and the side wall, which send back
 * `albedo` of it as Lambertian reflectors. Each sector is one rectangle on the bowl (at its
 * mid-slope, tilted like the bowl there) and one on the wall, of that sector's radiance:
 * `L = albedo · P_sector / (π · A_sector)`.
 */
function indirectRing(shape: IndirectShape, power: number): RectEmitter[] {
  const { inner_radius_m: rIn, outer_radius_m: rOut, bowl_rise_m: rise, side_wall_height_m: wall } = shape;
  const weights =
    shape.sector_weights && shape.sector_weights.length > 0
      ? shape.sector_weights.map((w) => Math.max(0, w))
      : Array.from({ length: RING_SEGMENTS }, () => 1);
  const n = weights.length;
  const sum = weights.reduce((a, b) => a + b, 0);
  if (!(sum > 0) || !(power > 0)) return [];
  const profile = bowlProfile(rIn, rOut, rise);
  const bowlArea = revolvedArea(profile);
  const wallArea = 2 * Math.PI * rOut * Math.max(0, wall);
  const total = bowlArea + wallArea;
  // The bowl at its mid-slope: where a rectangle of the bowl's slant length stands in for it.
  const rMid = 0.5 * (rIn + rOut);
  const zMid = rise * 0.25;
  const slope = rOut > rIn ? (2 * rise * 0.5) / (rOut - rIn) : 0; // dz/dr at u = 1/2
  const slant = bowlArea / (2 * Math.PI * rMid);
  const out: RectEmitter[] = [];
  for (let i = 0; i < n; i++) {
    const w = weights[i]!;
    if (w <= 0) continue;
    const phi = (2 * Math.PI * (i + 0.5)) / n;
    const [c, s] = [Math.cos(phi), Math.sin(phi)];
    const radiance = (shape.reflector_albedo * power * (w / sum)) / (Math.PI * (total / n));
    // The bowl's inward-up normal, and its radial direction up the slope.
    const nlen = Math.hypot(slope, 1);
    out.push({
      kind: "rect",
      center: [rMid * c, rMid * s, zMid],
      normal: [(-slope * c) / nlen, (-slope * s) / nlen, 1 / nlen],
      u: [c / nlen, s / nlen, slope / nlen],
      width: slant,
      height: (2 * Math.PI * rMid) / n,
      radiance,
    });
    if (wall > 0) {
      out.push({
        kind: "rect",
        center: [rOut * c, rOut * s, rise + wall / 2],
        normal: [-c, -s, 0],
        u: [0, 0, 1],
        width: wall,
        height: (2 * Math.PI * rOut) / n,
        radiance,
      });
    }
  }
  return out;
}

/** The emitters of `light`, in its own frame; none when it is off. */
export function emittersOf(light: LightSpec, segments = RING_SEGMENTS): Emitter[] {
  const power = light.power_w;
  if (!(power > 0)) return [];
  const shape = light.shape;
  switch (shape.type) {
    case "point":
      return [{ kind: "point", center: [0, 0, 0], intensity: power / (4 * Math.PI) }];
    case "spot": {
      const half = 0.5 * shape.cone_angle;
      const solid = 2 * Math.PI * (1 - Math.cos(half));
      return [
        {
          kind: "spot",
          center: [0, 0, 0],
          axis: [0, 0, 1],
          halfAngle: half,
          penumbra: Math.min(1, Math.max(0, shape.blend)),
          intensity: power / solid,
        },
      ];
    }
    case "area": {
      const [w, h] = shape.size_m;
      return [
        {
          kind: "rect",
          center: [0, 0, 0],
          normal: [0, 0, 1],
          u: [1, 0, 0],
          width: w,
          height: h,
          radiance: power / (Math.PI * w * h),
        },
      ];
    }
    case "annulus": {
      const { inner_radius_m: rIn, outer_radius_m: rOut } = shape;
      return flatRing(rIn, rOut, power / (Math.PI * annulusArea(rIn, rOut)), segments);
    }
    case "indirect_annular":
      return indirectRing(shape, power);
  }
}

/**
 * The radiance of each sector of a station's emitting surface: one value for a flat ring or a
 * rectangle, one per sector (unlit ones 0) for an indirect station's bowl; none for a point or
 * a spot. What an emissive drawing of the station shows, so it brightens with the light.
 */
export function stationRadiance(light: LightSpec): number[] {
  const shape = light.shape;
  const power = Math.max(0, light.power_w);
  switch (shape.type) {
    case "annulus":
      return [power / (Math.PI * annulusArea(shape.inner_radius_m, shape.outer_radius_m))];
    case "area":
      return [power / (Math.PI * shape.size_m[0] * shape.size_m[1])];
    case "indirect_annular": {
      const weights =
        shape.sector_weights && shape.sector_weights.length > 0
          ? shape.sector_weights.map((w) => Math.max(0, w))
          : Array.from({ length: RING_SEGMENTS }, () => 1);
      const sum = weights.reduce((a, b) => a + b, 0);
      const area =
        revolvedArea(bowlProfile(shape.inner_radius_m, shape.outer_radius_m, shape.bowl_rise_m)) +
        2 * Math.PI * shape.outer_radius_m * Math.max(0, shape.side_wall_height_m);
      if (!(sum > 0) || !(area > 0)) return weights.map(() => 0);
      const perSector = area / weights.length;
      return weights.map((w) => (shape.reflector_albedo * power * (w / sum)) / (Math.PI * perSector));
    }
    default:
      return [];
  }
}

/** The radiance of a light's emitting surface (its brightest piece), or `null` for a point or a spot. */
export function surfaceRadiance(light: LightSpec): number | null {
  let max: number | null = null;
  for (const e of emittersOf(light)) {
    if (e.kind === "rect") max = Math.max(max ?? 0, e.radiance);
  }
  return max;
}
