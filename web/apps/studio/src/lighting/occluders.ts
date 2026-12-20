/**
 * What casts ambient occlusion in the 3-D view (`ViewOcclusion.tsx`): opaque surfaces only. Lines
 * (frustums, outlines, axes), points, sprites and see-through or overlay meshes (a laser's fan,
 * an estimate's face, the gizmo's handles) are drawings, not matter, and must not shade what is
 * behind them.
 */

import type { BufferGeometry, Material, Object3D } from "three";

function seeThrough(material: Material | Material[]): boolean {
  const all = Array.isArray(material) ? material : [material];
  return all.every((m) => (m.transparent && m.opacity < 1) || !m.depthWrite || !m.depthTest);
}

type Drawn = Object3D & {
  isLine?: boolean;
  isPoints?: boolean;
  isSprite?: boolean;
  isMesh?: boolean;
  material?: Material | Material[];
  geometry?: BufferGeometry;
};

/**
 * Whether `o` is drawn but does not occlude. A mesh without normals is left out too: the
 * occlusion orients its hemisphere by the surface's normal and would read a zero one as black.
 */
export function isNonOccluder(o: Object3D): boolean {
  const d = o as Drawn;
  if (d.isLine || d.isPoints || d.isSprite) return true;
  if (d.isMesh !== true) return false;
  return (d.material !== undefined && seeThrough(d.material)) || d.geometry?.getAttribute("normal") === undefined;
}

/** Hide every visible non-occluder under `root`; returns them, to be shown again. */
export function hideNonOccluders(root: Object3D): Object3D[] {
  const hidden: Object3D[] = [];
  root.traverseVisible((o) => {
    if (isNonOccluder(o)) hidden.push(o);
  });
  for (const o of hidden) o.visible = false;
  return hidden;
}
