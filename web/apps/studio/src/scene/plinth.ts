/**
 * Where the 3-D view's shop floor is, and whether the cell stands on a display plinth. A cell
 * whose parts reach well below its mounting plane (a machine frame on its feet) stands on the
 * floor at its lowest point. A cell with nothing below the plane its robots and enclosures are
 * mounted on (most scenes: a robot base and a rig at the table's height) would otherwise float on
 * an endless plane at table height: the view stands it on a plinth, a plain machine base of
 * standard height whose top is the mounting plane, sized to the cell's footprint, with an opening
 * where a fixed rig's hardware reaches through it, and puts the floor under the plinth's feet.
 * Display only: the plinth is not in the scene, the camera previews or the render.
 */

type V = readonly [number, number, number];
type XY = [number, number];

/** A plinth's height (m): a standard machine-table height. */
export const PLINTH_HEIGHT = 0.8;
/** Parts this far (m) or more below the mounting plane stand the cell on its own feet. */
export const WELL_BELOW = 0.3;
/** The plinth's overhang (m) round the cell's footprint, and its smallest side. */
export const PLINTH_MARGIN = 0.1;
export const PLINTH_MIN_SIDE = 0.5;
/** A robot base's half-width (m) in the footprint. */
const BASE_HALF = 0.12;

export interface GroundInput {
  /** The robots' bases (world). */
  bases: readonly V[];
  /** The enclosures: floor height and plan rectangle (world). */
  enclosures: readonly { z: number; min: XY; max: XY }[];
  /** Fixed rigs: their origin and the radius their hardware needs (an opening in the plinth). */
  rigs: readonly { at: V; radius: number }[];
  /** Light faces: centre and radius. */
  lights: readonly { at: V; radius: number }[];
  /** The corners of the parts' boxes (world). */
  parts: readonly V[];
}

export interface Plinth {
  /** Its top: the mounting plane (m). */
  top: number;
  height: number;
  min: XY;
  max: XY;
  /** Openings in its top (rigs reaching through). */
  holes: { x: number; y: number; r: number }[];
}

export interface Ground {
  /** The floor's height (m). */
  floor: number;
  plinth: Plinth | null;
}

/** The floor and the plinth (if any) of a cell described by `input`. */
export function groundOf(input: GroundInput): Ground {
  const planes = [...input.bases.map((b) => b[2]), ...input.enclosures.map((e) => e.z)];
  const lowestPart = input.parts.length > 0 ? Math.min(...input.parts.map((p) => p[2])) : null;
  if (planes.length === 0) return { floor: lowestPart ?? 0, plinth: null };
  const top = Math.min(...planes);
  if (lowestPart !== null && lowestPart < top - WELL_BELOW) return { floor: lowestPart, plinth: null };

  const lo: XY = [Infinity, Infinity];
  const hi: XY = [-Infinity, -Infinity];
  const add = (x: number, y: number, r: number) => {
    lo[0] = Math.min(lo[0], x - r);
    lo[1] = Math.min(lo[1], y - r);
    hi[0] = Math.max(hi[0], x + r);
    hi[1] = Math.max(hi[1], y + r);
  };
  for (const b of input.bases) add(b[0], b[1], BASE_HALF);
  for (const e of input.enclosures) {
    add(e.min[0], e.min[1], 0);
    add(e.max[0], e.max[1], 0);
  }
  // What stands near the mounting plane: lights high above it do not widen the plinth.
  const near = (z: number) => Math.abs(z - top) < WELL_BELOW;
  for (const r of input.rigs) if (near(r.at[2])) add(r.at[0], r.at[1], r.radius);
  for (const l of input.lights) if (near(l.at[2])) add(l.at[0], l.at[1], l.radius);
  for (const p of input.parts) add(p[0], p[1], 0);
  const min: XY = [lo[0] - PLINTH_MARGIN, lo[1] - PLINTH_MARGIN];
  const max: XY = [hi[0] + PLINTH_MARGIN, hi[1] + PLINTH_MARGIN];
  for (const a of [0, 1] as const) {
    const short = PLINTH_MIN_SIDE - (max[a] - min[a]);
    if (short > 0) {
      min[a] -= short / 2;
      max[a] += short / 2;
    }
  }
  // An opening for each rig standing in the plane with hardware below it.
  const holes = input.rigs
    .filter((r) => Math.abs(r.at[2] - top) < 0.08)
    .map((r) => ({ x: r.at[0], y: r.at[1], r: r.radius }));
  return { floor: top - PLINTH_HEIGHT, plinth: { top, height: PLINTH_HEIGHT, min, max, holes } };
}
