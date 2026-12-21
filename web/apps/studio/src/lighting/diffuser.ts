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

/** An annulus's soft edges: the widths (m) of its raised-cosine ramps at the inner and outer edge. */
export interface Taper {
  inner_width_m: number;
  outer_width_m: number;
}

/**
 * The relative radiance of an annulus from `inner` to `outer` with soft edges `taper` at radius
 * `r`: 0 outside, rising from 0 at each edge to 1 over the edge's width as a raised cosine
 * (etendue-scene's `AnnulusTaper`); 1 across the ring without a taper.
 */
export function taperAt(r: number, inner: number, outer: number, taper: Taper | null | undefined): number {
  if (r < inner || r > outer) return 0;
  const ramp = (d: number, w: number) => (w > 0 && d < w ? (1 - Math.cos((Math.PI * d) / w)) / 2 : 1);
  return taper ? ramp(r - inner, taper.inner_width_m) * ramp(outer - r, taper.outer_width_m) : 1;
}

/** The area (m²) an annulus with soft edges `taper` emits over, each ring weighted by {@link taperAt}. */
export function taperedArea(inner: number, outer: number, taper: Taper | null | undefined): number {
  const n = 400;
  const dr = (outer - inner) / n;
  let area = 0;
  for (let i = 0; i < n; i++) {
    const r = inner + (i + 0.5) * dr;
    area += taperAt(r, inner, outer, taper) * 2 * Math.PI * r * dr;
  }
  return area;
}
