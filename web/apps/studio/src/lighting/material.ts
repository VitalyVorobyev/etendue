/**
 * A target's surface optics (`SurfaceSpec`, etendue-scene's `surface.rs`) as the parameters of a
 * lit three.js material: the pattern's two Lambertian reflectances, and the specular interface a
 * light source mirrors in (the cover's top, or the surface's own film).
 *
 * The interface is the material's base specular lobe — `ior` sets its normal-incidence
 * reflectance `F0 = ((n − 1)/(n + 1))²`, `roughness` its width — and not a clearcoat: three.js
 * lights a clearcoat with punctual lights and the environment only, never with a
 * `RectAreaLight`, so a light table would not show in it. With a cover, the cover's top is the
 * interface the station mirrors in (the film under it is left out).
 */

import type { SurfaceSpec } from "@etendue/wasm";

/** sRGB-encoded `[0, 1]` to linear. */
export function srgbToLinear(c: number): number {
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

/**
 * Paper and ink of a target without surface optics: the sRGB 242 and 26 of 255 that
 * `@vitavision/three`'s `TargetBoard` prints in, as linear reflectances.
 */
export const PAPER = srgbToLinear(242 / 255);
export const INK = srgbToLinear(26 / 255);

/** Roughness of a polished ("clear") cover: as sharp a mirror image as three.js draws. */
export const CLEAR_ROUGHNESS = 0.06;

/**
 * GGX roughness whose reflected lobe has full width at half maximum `fwhm` (rad). For small
 * widths GGX's half-vector distribution falls to half at `θh ≈ 0.644 α` (`α = roughness²`), and
 * the reflected direction turns twice the half vector: `fwhm ≈ 2.574 α`.
 */
export function roughnessFromLobe(fwhm: number): number {
  const alpha = fwhm / 2.574;
  return Math.min(1, Math.max(CLEAR_ROUGHNESS, Math.sqrt(Math.max(0, alpha))));
}

/** The material parameters of a target's pattern. */
export interface TargetOptics {
  /** Linear diffuse reflectance of the light state. */
  white: number;
  /** Linear diffuse reflectance of the dark state. */
  black: number;
  /** Whether the surface has a specular interface (a cover or a film). */
  specular: boolean;
  /** Refractive index of that interface (1.5 when it has none; unused then). */
  ior: number;
  /** Roughness of its lobe (1 when it has none). */
  roughness: number;
  /** Whether the interface is a cover (a sheet over the pattern). */
  covered: boolean;
}

/** The optics of a target with `surface`, or fixed paper and ink without one. */
export function targetOptics(surface: SurfaceSpec | null | undefined): TargetOptics {
  if (!surface) return { white: PAPER, black: INK, specular: false, ior: 1.5, roughness: 1, covered: false };
  const base = { white: surface.white_reflectance, black: surface.black_reflectance };
  const cover = surface.cover;
  if (cover) {
    const roughness =
      cover.finish.type === "anti_glare" ? roughnessFromLobe(cover.finish.lobe_fwhm_rad) : CLEAR_ROUGHNESS;
    return { ...base, specular: true, ior: cover.refractive_index ?? 1.5, roughness, covered: true };
  }
  if (surface.specular) {
    return {
      ...base,
      specular: true,
      ior: surface.specular.refractive_index,
      roughness: roughnessFromLobe(surface.specular.lobe_fwhm_rad),
      covered: false,
    };
  }
  return { ...base, specular: false, ior: 1.5, roughness: 1, covered: false };
}

/** Normal-incidence Fresnel reflectance of an interface of index `n` (in air). */
export function fresnelF0(n: number): number {
  const r = (n - 1) / (n + 1);
  return r * r;
}
