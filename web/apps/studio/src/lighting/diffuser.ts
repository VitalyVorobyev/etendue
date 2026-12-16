/**
 * How an emitter's own face is drawn: a light's surface is far brighter than anything it lights,
 * so drawn at its radiance through the shared exposure it clips to a flat white disc. Instead its
 * exposed level rolls off on a soft shoulder below the display's white, and its face falls off
 * toward its edges as a diffuser's does, so it reads as a luminous surface with a shape while the
 * light shows itself mostly by what it lights. A drawing choice for the face only: the light it
 * casts keeps its radiance.
 */

/** The exposed level a face approaches and never reaches (before tone mapping). */
export const FACE_SHOULDER = 0.6;

/** `v` (an exposed level, ≥ 0) on a soft shoulder: `k·v / (k + v)`, linear near 0, below `k`. */
export function shoulder(v: number, k = FACE_SHOULDER): number {
  return v > 0 ? (k * v) / (k + v) : 0;
}

/** The radiance a face of radiance `radiance` is drawn at under `exposure`, so its exposed level is on the shoulder. */
export function faceRadiance(radiance: number, exposure: number): number {
  return exposure > 0 ? shoulder(radiance * exposure) / exposure : 0;
}

/**
 * The relative brightness across a diffuser ring at `t` ∈ [0, 1] from its inner to its outer edge:
 * full in the middle, soft toward both edges.
 */
export function ringProfile(t: number): number {
  const s = Math.sin(Math.PI * Math.min(1, Math.max(0, t)));
  return 0.35 + 0.65 * Math.sqrt(s);
}
