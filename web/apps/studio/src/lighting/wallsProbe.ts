/**
 * An enclosure's walls as a light probe: the radiance the kernel's radiosity gives each patch
 * (`cellLight.ts`), seen from one point in the cell and projected on the order-2 spherical
 * harmonics three.js lights with (`LightProbe`). Every lit material then takes the walls' light
 * by its normal's direction — the floor's glow from below, a strip-lit ceiling from above — with
 * three.js's irradiance from the nine coefficients (Ramamoorthi and Hanrahan's).
 *
 * What it approximates: the walls' light is that at the probe's point for the whole cell (a
 * surface near a wall gets the probe's light, not its own); order 2 smooths it (at the probe's
 * point within about 1 % of the kernel's irradiance on the white cell, `wallsProbe.test.ts`);
 * nothing shades it (the solve's own assumption, `WALLS_NOTE`).
 */

import type { CellPatches, EnclosureSpec, Iso3Schema } from "@etendue/wasm";
import { Quaternion, SphericalHarmonics3, Vector3 } from "three";

import { FACE_NAMES } from "../scene/enclosure";

/** Directions the probe samples the walls along: a Fibonacci sphere. */
export const PROBE_DIRECTIONS = 4096;

type Vec3 = readonly [number, number, number];

/**
 * The radiance (W/(m²·sr)) of the wall seen from `p` along unit `d`, both in the enclosure's
 * frame (origin at the floor's centre, +Z up): its patch's in `patches`; 0 through an open face.
 */
export function wallRadianceAlong(e: EnclosureSpec, patches: CellPatches, p: Vec3, d: Vec3): number {
  const lo = [-e.size_m[0] / 2, -e.size_m[1] / 2, 0];
  const hi = [e.size_m[0] / 2, e.size_m[1] / 2, e.size_m[2]];
  let t = Infinity;
  let axis = -1;
  for (let a = 0; a < 3; a++) {
    if (d[a] === 0) continue;
    const ta = ((d[a]! > 0 ? hi[a]! : lo[a]!) - p[a]!) / d[a]!;
    if (ta < t) {
      t = ta;
      axis = a;
    }
  }
  if (axis < 0 || !Number.isFinite(t)) return 0;
  const name = FACE_NAMES[2 * axis + (d[axis]! > 0 ? 1 : 0)]!;
  const face = patches.faces.find((f) => f.face === name);
  if (!face) return 0;
  const [u, v] = axis === 0 ? [1, 2] : axis === 1 ? [0, 2] : [0, 1];
  const [nu, nv] = face.divisions;
  const cell = (k: number, n: number) => {
    const s = (p[k]! + t * d[k]! - lo[k]!) / (hi[k]! - lo[k]!);
    return Math.min(n - 1, Math.max(0, Math.floor(s * n)));
  };
  return face.radiance[cell(v, nv) * nu + cell(u, nu)] ?? 0;
}

/** A point of the enclosure's interior (its frame) nearest `p`, a millimetre inside. */
function inside(e: EnclosureSpec, p: Vector3): Vec3 {
  const m = 1e-3;
  const [sx, sy, sz] = e.size_m;
  const clamp = (x: number, a: number, b: number) => Math.min(b - m, Math.max(a + m, x));
  return [clamp(p.x, -sx / 2, sx / 2), clamp(p.y, -sy / 2, sy / 2), clamp(p.z, 0, sz)];
}

/**
 * The walls of `e` (solved: `patches`, placed at `pose`, enclosure → world) as order-2 spherical
 * harmonics of the radiance arriving at world point `at`, in world directions: three.js's
 * `LightProbe` coefficients (grey).
 */
export function wallsProbe(
  e: EnclosureSpec,
  patches: CellPatches,
  pose: Iso3Schema,
  at: Vec3,
  n = PROBE_DIRECTIONS,
): SphericalHarmonics3 {
  const toEnclosure = new Quaternion(...pose.rotation).invert();
  const p = inside(e, new Vector3(...at).sub(new Vector3(...pose.translation)).applyQuaternion(toEnclosure));
  const sh = new SphericalHarmonics3();
  const basis = Array.from({ length: 9 }, () => 0);
  const sum = Array.from({ length: 9 }, () => 0);
  const world = new Vector3();
  const local = new Vector3();
  const golden = Math.PI * (3 - Math.sqrt(5));
  for (let i = 0; i < n; i++) {
    const z = 1 - (2 * i + 1) / n;
    const r = Math.sqrt(Math.max(0, 1 - z * z));
    world.set(r * Math.cos(golden * i), r * Math.sin(golden * i), z);
    local.copy(world).applyQuaternion(toEnclosure);
    const l = wallRadianceAlong(e, patches, p, [local.x, local.y, local.z]);
    if (l === 0) continue;
    SphericalHarmonics3.getBasisAt(world, basis);
    for (let k = 0; k < 9; k++) sum[k]! += l * basis[k]!;
  }
  const w = (4 * Math.PI) / n;
  sh.coefficients.forEach((c, k) => c.setScalar(sum[k]! * w));
  return sh;
}

/** The irradiance (W/m²) `sh` gives a surface facing unit `n`: three.js's `shGetIrradianceAt` (first channel). */
export function shIrradiance(sh: SphericalHarmonics3, [x, y, z]: Vec3): number {
  const c = sh.coefficients.map((v) => v.x);
  return (
    c[0]! * 0.886227 +
    c[1]! * 2 * 0.511664 * y +
    c[2]! * 2 * 0.511664 * z +
    c[3]! * 2 * 0.511664 * x +
    c[4]! * 2 * 0.429043 * x * y +
    c[5]! * 2 * 0.429043 * y * z +
    c[6]! * (0.743125 * z * z - 0.247708) +
    c[7]! * 2 * 0.429043 * x * z +
    c[8]! * 0.429043 * (x * x - y * y)
  );
}
