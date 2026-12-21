/**
 * The 3-D view's material library: a part's mesh material is drawn by its NAME, so a machine
 * shows what it is made of (extruded and anodised aluminium, powder-coated steel, PTFE panels, an
 * opal diffuser, a clear polycarbonate door, rubber, a PCB with its LEDs). Each name has tuned
 * physical parameters and, where it shows, a surface relief (`lighting/surfaceShader.ts`): brushed
 * streaks on extrusions and plates, orange peel on powder coat. A name not in the library draws in
 * the file's own colour and finish. Display only: what a camera preview sees and what the render
 * takes is the part's stated `reflectance`.
 *
 * Names match without case, a Blender-style `.001` suffix, or the American "aluminum"; a name
 * that starts with a library name and `_` takes it (`aluminium_extrusion_40x40`).
 */

import { Color, type Material, MeshPhysicalMaterial, MeshStandardMaterial } from "three";

import { type Detail, patchSurface } from "./surfaceShader";

export interface Look {
  /** sRGB; absent: the file's own colour. */
  color?: number;
  metalness: number;
  roughness: number;
  clearcoat?: number;
  /** A soft white sheen at grazing angles: a translucent white plastic's look. */
  sheen?: number;
  /** A clear panel's opacity (drawn without writing depth). */
  opacity?: number;
  /** An emitter's level, a multiple of the view's exposure: it glows whatever the light. */
  glow?: number;
  detail?: Detail;
}

const brushed = (tile: number, bump: number): Detail => ({ kind: "brushed", tile, bump, rough: 0.3 });
const peel = (tile: number, bump: number, rough = 0.2): Detail => ({ kind: "peel", tile, bump, rough });

/** The library, by material name. */
export const MATERIAL_LIBRARY: Readonly<Record<string, Look>> = {
  // Bare aluminium mostly as a bright diffuse grey: the view's room is too dim a mirror for full metal.
  aluminium_extrusion: { color: 0xc2c6ca, metalness: 0.6, roughness: 0.42, detail: brushed(0.06, 2e-6) },
  aluminium_plate: { color: 0xc9ccd0, metalness: 0.55, roughness: 0.38, detail: brushed(0.08, 1.5e-6) },
  aluminium_anodised_black: { color: 0x1c1d20, metalness: 0.7, roughness: 0.45, detail: peel(0.02, 6e-6) },
  aluminium_anodised: { metalness: 0.7, roughness: 0.4, detail: peel(0.02, 6e-6) },
  // Powder coat keeps the file's colour: one finish comes in many shades.
  steel_powder_coat_grey: { metalness: 0, roughness: 0.55, clearcoat: 0.1, detail: peel(0.025, 3e-5) },
  steel_powder_coat_white: { metalness: 0, roughness: 0.55, clearcoat: 0.1, detail: peel(0.025, 3e-5) },
  powder_coat: { metalness: 0, roughness: 0.55, clearcoat: 0.1, detail: peel(0.025, 3e-5) },
  paint: { metalness: 0, roughness: 0.35, clearcoat: 0.6, detail: peel(0.03, 4e-5, 0.25) },
  stainless: { color: 0xbcc0c3, metalness: 0.8, roughness: 0.25, detail: brushed(0.05, 1.5e-6) },
  ptfe_panel: { color: 0xf1f1ee, metalness: 0, roughness: 0.7, sheen: 0.6 },
  opal_diffuser: { color: 0xf6f6f4, metalness: 0, roughness: 0.35, clearcoat: 0.3, sheen: 0.5 },
  rubber: { color: 0x18191b, metalness: 0, roughness: 0.92, detail: peel(0.01, 1e-5, 0.1) },
  polycarbonate_clear: { color: 0xe6eef0, metalness: 0, roughness: 0.04, clearcoat: 1, opacity: 0.14 },
  pcb: { color: 0x1e4a2a, metalness: 0, roughness: 0.45, clearcoat: 0.6 },
  led: { color: 0xfff7e8, metalness: 0, roughness: 0.3, glow: 3 },
  cable: { color: 0x1f2124, metalness: 0, roughness: 0.55, clearcoat: 0.25 },
  plastic_dark: { color: 0x2b2d31, metalness: 0, roughness: 0.6, detail: peel(0.012, 1e-5, 0.15) },
  safety_yellow: { color: 0xe0ac1c, metalness: 0, roughness: 0.45, clearcoat: 0.3, detail: peel(0.025, 2e-5) },
  signal_red: { color: 0xc4161c, metalness: 0, roughness: 0.35, clearcoat: 0.6 },
  label: { color: 0xe9e9e6, metalness: 0, roughness: 0.55 },
};

/** The library's look for material name `name`, or null (the file's own then). */
export function lookFor(name: string): Look | null {
  const key = name
    .trim()
    .toLowerCase()
    .replace(/\.\d+$/, "")
    .replace(/aluminum/g, "aluminium");
  if (key in MATERIAL_LIBRARY) return MATERIAL_LIBRARY[key]!;
  let best: string | null = null;
  for (const k of Object.keys(MATERIAL_LIBRARY)) {
    if (key.startsWith(`${k}_`) && (best === null || k.length > best.length)) best = k;
  }
  return best === null ? null : MATERIAL_LIBRARY[best]!;
}

/** The emitters drawn by the library, whose glow follows the view's exposure. */
const glowing = new Map<MeshPhysicalMaterial, number>();
let viewExposure = 1;

/** Set the view's exposure: every library emitter glows at its level under it. */
export function setGlowExposure(exposure: number): void {
  viewExposure = exposure > 0 ? exposure : 1;
  for (const [m, level] of glowing) m.emissiveIntensity = level / viewExposure;
}

const made = new WeakMap<Material, Material>();

/**
 * The view's material for `source` (a part mesh's material as its file states it): the library's
 * by its name, made once per material; `source` itself when the name is not in the library or
 * it is not a standard material.
 */
export function displayMaterial(source: Material, software = false): Material {
  if (!(source instanceof MeshStandardMaterial)) return source;
  const look = lookFor(source.name);
  if (!look) return source;
  let m = made.get(source);
  if (!m) {
    const color = look.color === undefined ? source.color.clone() : new Color(look.color);
    const clear = look.opacity !== undefined;
    const physical = new MeshPhysicalMaterial({
      color,
      metalness: look.metalness,
      roughness: look.roughness,
      clearcoat: look.clearcoat ?? 0,
      clearcoatRoughness: 0.15,
      sheen: look.sheen ?? 0,
      sheenColor: new Color(0xffffff),
      sheenRoughness: 0.8,
      transparent: clear,
      opacity: look.opacity ?? 1,
      depthWrite: !clear,
      side: source.side,
      map: source.map,
    });
    physical.name = `${source.name} (view)`;
    if (look.glow !== undefined) {
      physical.emissive.copy(color);
      physical.emissiveIntensity = look.glow / viewExposure;
      glowing.set(physical, look.glow);
    }
    if (look.detail && !software) patchSurface(physical, { detail: look.detail });
    made.set(source, physical);
    m = physical;
  }
  return m;
}
