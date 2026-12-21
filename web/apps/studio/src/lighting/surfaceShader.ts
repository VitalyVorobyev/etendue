/**
 * The 3-D view's surface character, spliced into a standard or physical material: a tri-planar
 * relief (`lighting/surfaceTextures.ts`) in the mesh's own space that bumps the shading normal and
 * the clear coat and varies the roughness, and, for a robot drawn in one material, its livery
 * (`lighting/robotLivery.ts`): end caps, the rings round them, sleeve bands and a bare tool
 * flange, each with its own colour and finish. Only the view's own materials are patched; the
 * camera previews draw the materials the files load with.
 */

import { Color, type MeshStandardMaterial, Vector4 } from "three";

import {
  CLEARCOAT,
  CLEARCOAT_NORMAL,
  FRAGMENT_HEADER,
  LIVERY_BANDS,
  LIVERY_CAPS,
  LIVERY_COLOUR,
  METALNESS,
  NORMAL,
  ROUGHNESS,
  VERTEX_HEADER,
} from "./surfaceGlsl";
import { type DetailKind, detailTexture } from "./surfaceTextures";

type V = [number, number, number];

/** A surface relief: `tile` m to a repeat, `bump` its height (m), `rough` the roughness's ± fraction. */
export interface Detail {
  kind: DetailKind;
  tile: number;
  bump: number;
  rough: number;
}

/** A joint's end cap: the face at `end` along `dir` from `origin`, of radius `radius` (m). */
export interface CapRegion {
  origin: V;
  dir: V;
  end: number;
  radius: number;
}

/** A tube's sleeve bands: radius `radius` about the line, at `from` and/or `to` along it, `width` wide. */
export interface BandRegion {
  origin: V;
  dir: V;
  radius: number;
  from: number;
  to: number;
  width: number;
  /** Which ends: 1 at `from`, 2 at `to`, 3 both. */
  ends: 1 | 2 | 3;
}

/** The tool flange: everything past `from` along `dir` from `origin` within `radius`. */
export interface FlangeRegion {
  origin: V;
  dir: V;
  from: number;
  radius: number;
}

/** Where a link's livery lies, in the mesh's own frame. */
export interface LiveryRegions {
  caps: CapRegion[];
  bands: BandRegion[];
  flange: FlangeRegion | null;
}

/** A livery's finish of one region: its colour (linear) and roughness. */
export interface RegionLook {
  color: Color;
  roughness: number;
}

/** A robot's livery: the looks of its caps, rings, bands and flange (the body keeps its paint). */
export interface LiveryLook {
  cap: RegionLook;
  ring: RegionLook;
  band: RegionLook;
  flange: RegionLook;
  /** How wide (m) a cap's ring is, and how deep it wraps the edge. */
  ringWidth: number;
  ringDepth: number;
}

export interface SurfaceOptions {
  detail?: Detail | undefined;
  livery?: { regions: LiveryRegions; look: LiveryLook } | undefined;
}

const vec4 = (v: V, w: number) => new Vector4(v[0], v[1], v[2], w);

function liveryUniforms(regions: LiveryRegions, look: LiveryLook) {
  const capA = Array.from({ length: LIVERY_CAPS }, () => new Vector4());
  const capB = Array.from({ length: LIVERY_CAPS }, () => new Vector4());
  regions.caps.slice(0, LIVERY_CAPS).forEach((c, i) => {
    capA[i] = vec4(c.origin, c.end);
    capB[i] = vec4(c.dir, c.radius);
  });
  const bandA = Array.from({ length: LIVERY_BANDS }, () => new Vector4());
  const bandB = Array.from({ length: LIVERY_BANDS }, () => new Vector4());
  const bandC = Array.from({ length: LIVERY_BANDS }, () => new Vector4());
  regions.bands.slice(0, LIVERY_BANDS).forEach((b, i) => {
    bandA[i] = vec4(b.origin, b.radius);
    bandB[i] = vec4(b.dir, b.from);
    bandC[i] = new Vector4(b.to, b.width, b.ends, 0);
  });
  const f = regions.flange;
  return {
    livCapA: { value: capA },
    livCapB: { value: capB },
    livCaps: { value: Math.min(regions.caps.length, LIVERY_CAPS) },
    livBandA: { value: bandA },
    livBandB: { value: bandB },
    livBandC: { value: bandC },
    livBands: { value: Math.min(regions.bands.length, LIVERY_BANDS) },
    livFlangeA: { value: f ? vec4(f.origin, f.from) : new Vector4() },
    livFlangeB: { value: f ? vec4(f.dir, f.radius) : new Vector4() },
    livCapColor: { value: look.cap.color.clone() },
    livRingColor: { value: look.ring.color.clone() },
    livBandColor: { value: look.band.color.clone() },
    livFlangeColor: { value: look.flange.color.clone() },
    livRough: {
      value: new Vector4(look.cap.roughness, look.ring.roughness, look.band.roughness, look.flange.roughness),
    },
    livRingWidth: { value: look.ringWidth },
    livRingDepth: { value: look.ringDepth },
  };
}

const after = (src: string, chunk: string, code: string) =>
  src.replace(`#include <${chunk}>`, `#include <${chunk}>\n${code}`);

/**
 * Patch `material` (in place) with `options`' relief and livery; a material with neither is left
 * as it is. Chains an `onBeforeCompile` the material already had.
 */
export function patchSurface(material: MeshStandardMaterial, options: SurfaceOptions): void {
  const { detail, livery } = options;
  if (!detail && !livery) return;
  const uniforms: Record<string, { value: unknown }> = {};
  const defines: Record<string, string> = {};
  if (detail) {
    defines.SURF_DETAIL = "";
    Object.assign(uniforms, {
      surfMap: { value: detailTexture(detail.kind) },
      surfTile: { value: detail.tile },
      surfBump: { value: detail.bump },
      surfRough: { value: detail.rough },
    });
  }
  if (livery) {
    defines.SURF_LIVERY = "";
    Object.assign(uniforms, liveryUniforms(livery.regions, livery.look));
  }
  material.defines = { ...material.defines, ...defines };
  const previous = material.onBeforeCompile.bind(material);
  const previousKey = material.customProgramCacheKey.bind(material);
  material.onBeforeCompile = (shader, renderer) => {
    previous(shader, renderer);
    Object.assign(shader.uniforms, uniforms);
    let v = after(shader.vertexShader, "common", VERTEX_HEADER);
    v = after(v, "beginnormal_vertex", "vSurfNrm = objectNormal;");
    shader.vertexShader = after(v, "begin_vertex", "vSurfPos = position;");
    let f = after(shader.fragmentShader, "common", FRAGMENT_HEADER);
    f = after(f, "color_fragment", LIVERY_COLOUR);
    f = after(f, "roughnessmap_fragment", ROUGHNESS);
    f = after(f, "metalnessmap_fragment", METALNESS);
    f = after(f, "normal_fragment_maps", NORMAL);
    f = after(f, "clearcoat_normal_fragment_maps", CLEARCOAT_NORMAL);
    shader.fragmentShader = after(f, "lights_physical_fragment", CLEARCOAT);
  };
  material.customProgramCacheKey = () => `${previousKey()}|surface:${detail?.kind ?? "-"}:${livery ? "livery" : "-"}`;
  material.needsUpdate = true;
}

/** `hex` (sRGB) as a linear colour. */
export const srgb = (hex: number) => new Color(hex);
