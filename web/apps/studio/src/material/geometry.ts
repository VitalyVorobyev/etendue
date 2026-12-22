/** What the material view lights and looks at a surface with, in the units its controls show. */

import type { FilmSpec, ReflectionGeometry, SeenSurface } from "@etendue/wasm";

import { fromDeg, toDeg } from "../units";

/** A polarising film as its controls hold it. */
export interface FilmSetting {
  on: boolean;
  /** Degrees: 0 across the plane of incidence, 90 in it. */
  angle: number;
}

export interface MaterialSetting {
  /** Degrees from the normal. */
  light: number;
  /** Degrees from the normal; negative on the mirror side. */
  view: number;
  /** The light's apparent size, degrees. */
  size: number;
  /** Share of the diffuse light that loses its polarisation. */
  depolarisation: number;
  lightFilm: FilmSetting;
  cameraFilm: FilmSetting;
  /** Of either film. */
  transmittance: number;
  extinction: number;
}

/** A light and a camera on the glare of a tilted target, without films. */
export const INITIAL: MaterialSetting = {
  light: 30,
  view: -30,
  size: 5,
  depolarisation: 0.9,
  lightFilm: { on: false, angle: 0 },
  cameraFilm: { on: false, angle: 90 },
  transmittance: 0.8,
  extinction: 500,
};

/** The largest angle the controls and the curves reach, degrees. */
export const MAX_ANGLE = 85;

export function geometryOf(s: MaterialSetting): ReflectionGeometry {
  const film = (f: FilmSetting): FilmSpec | null =>
    f.on ? { angle_rad: fromDeg(f.angle), transmittance: s.transmittance, extinction: s.extinction } : null;
  return {
    light_rad: fromDeg(s.light),
    view_rad: fromDeg(s.view),
    light_size_rad: fromDeg(s.size),
    depolarisation: s.depolarisation,
    light_film: film(s.lightFilm),
    camera_film: film(s.cameraFilm),
  };
}

/** One figure of the in-plane curve against the viewer's angle, in degrees. */
export const against = (curve: readonly SeenSurface[], f: (s: SeenSurface) => number): { x: number; y: number }[] =>
  curve.map((s) => ({ x: toDeg(s.view_rad), y: f(s) })).filter((p) => Math.abs(p.x) <= MAX_ANGLE + 1e-9);

/**
 * A lobe's length in the 3-D view for a BRDF (sr⁻¹): logarithmic, a twentieth of a metre for each
 * tenfold from 0.001, since glare is far above print and films take both down.
 */
export const lobeRadius = (brdf: number): number => 0.05 * Math.max(0, Math.log10(Math.max(brdf, 1e-9) / 1e-3));

/**
 * The surface of a lobe over the hemisphere: positions (z up) and triangles, from values row by
 * row (polar angle by azimuth).
 */
export function lobeMesh(
  polar: readonly number[],
  azimuth: readonly number[],
  values: readonly number[],
): { positions: Float32Array; indices: number[] } {
  const n = azimuth.length;
  const positions = new Float32Array(polar.length * n * 3);
  polar.forEach((t, i) => {
    azimuth.forEach((p, j) => {
      const r = lobeRadius(values[i * n + j] ?? 0);
      positions.set([r * Math.sin(t) * Math.cos(p), r * Math.sin(t) * Math.sin(p), r * Math.cos(t)], (i * n + j) * 3);
    });
  });
  const indices: number[] = [];
  for (let i = 0; i + 1 < polar.length; i++) {
    for (let j = 0; j < n; j++) {
      const k = (j + 1) % n;
      const [a, b, c, d] = [i * n + j, i * n + k, (i + 1) * n + j, (i + 1) * n + k];
      indices.push(a, c, b, b, c, d);
    }
  }
  return { positions, indices };
}
