/**
 * The 3-D view's surface detail: small tileable height fields that give a finish its texture at
 * close range (`lighting/surfaceShader.ts` maps them tri-planar in the mesh's own space, since the
 * meshes carry no texture coordinates). Red is the fine relief the shading bumps over, green a
 * slow variation the roughness follows. Deterministic (a hash, no `Math.random`), made once.
 *
 * - `peel`: the orange peel of a sprayed or powder-coated finish, round bumps a few to a tile;
 * - `brushed`: fine streaks along the tile's first axis, as a brushed or extruded metal shows.
 */

import { DataTexture, LinearFilter, LinearMipmapLinearFilter, RGBAFormat, RepeatWrapping } from "three";

export type DetailKind = "peel" | "brushed";

/** The side of a detail tile, px (a power of two, so the texture mipmaps). */
export const DETAIL_SIZE = 256;

/** A hash of the integer lattice point (i, j) in [0, 1), the same on every platform. */
function hash(i: number, j: number, seed: number): number {
  let h = Math.imul(i, 374761393) ^ Math.imul(j, 668265263) ^ Math.imul(seed, 2147483647);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

const smooth = (t: number) => t * t * (3 - 2 * t);

/**
 * Value noise at (u, v) in tile units ([0, 1) each), `cu` × `cv` cells to the tile, wrapping at
 * the tile's edges so the tile repeats without a seam.
 */
export function tileNoise(u: number, v: number, cu: number, cv: number, seed: number): number {
  const x = u * cu;
  const y = v * cv;
  const i = Math.floor(x);
  const j = Math.floor(y);
  const fx = smooth(x - i);
  const fy = smooth(y - j);
  const at = (a: number, b: number) => hash(((a % cu) + cu) % cu, ((b % cv) + cv) % cv, seed);
  const top = at(i, j) + (at(i + 1, j) - at(i, j)) * fx;
  const bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * fx;
  return top + (bottom - top) * fy;
}

/** The fine relief (red) and the slow roughness variation (green) of `kind` at (u, v), each in [0, 1]. */
export function detailAt(kind: DetailKind, u: number, v: number): [number, number] {
  if (kind === "peel") {
    const fine = 0.65 * tileNoise(u, v, 14, 14, 1) + 0.35 * tileNoise(u, v, 29, 29, 2);
    const slow = 0.6 * tileNoise(u, v, 3, 3, 3) + 0.4 * tileNoise(u, v, 6, 6, 4);
    return [fine, slow];
  }
  // Streaks along u: many cells across v, few along u.
  const fine = 0.7 * tileNoise(u, v, 2, 160, 5) + 0.3 * tileNoise(u, v, 5, 64, 6);
  const slow = 0.7 * tileNoise(u, v, 2, 5, 7) + 0.3 * tileNoise(u, v, 4, 11, 8);
  return [fine, slow];
}

/** The RGBA bytes of a `size` × `size` tile of `kind` (blue 0, alpha 255). */
export function detailPixels(kind: DetailKind, size = DETAIL_SIZE): Uint8Array {
  const data = new Uint8Array(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const [fine, slow] = detailAt(kind, x / size, y / size);
      const k = 4 * (y * size + x);
      data[k] = Math.round(255 * fine);
      data[k + 1] = Math.round(255 * slow);
      data[k + 2] = 0;
      data[k + 3] = 255;
    }
  }
  return data;
}

const textures = new Map<DetailKind, DataTexture>();

/** The repeating, mipmapped texture of `kind`, made once and shared. */
export function detailTexture(kind: DetailKind): DataTexture {
  let t = textures.get(kind);
  if (!t) {
    t = new DataTexture(detailPixels(kind), DETAIL_SIZE, DETAIL_SIZE, RGBAFormat);
    t.wrapS = RepeatWrapping;
    t.wrapT = RepeatWrapping;
    t.magFilter = LinearFilter;
    t.minFilter = LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.anisotropy = 4;
    t.name = `surface detail (${kind})`;
    t.needsUpdate = true;
    textures.set(kind, t);
  }
  return t;
}
