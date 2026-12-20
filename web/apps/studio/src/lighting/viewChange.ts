/**
 * Whether the 3-D view's geometry changed since the last frame: the camera, and every visible
 * mesh's placement, geometry, material and whether it is see-through. The view renders every frame; its ambient occlusion
 * (`ViewOcclusion.tsx`) is computed again only when this changes, so a still view does not pay
 * for it at 60 frames a second.
 */

import type { BufferGeometry, Camera, Material, Matrix4, Object3D } from "three";

type Drawn = Object3D & { geometry?: BufferGeometry; material?: Material | Material[] };

/** A number for each material (three.js's material ids are not in its types). */
const materialIds = new WeakMap<Material, number>();
let nextMaterialId = 1;
function materialId(m: Material): number {
  let id = materialIds.get(m);
  if (id === undefined) materialIds.set(m, (id = nextMaterialId++));
  return id;
}

/**
 * What of a material decides whether it is in the depth (`occluders.ts`) and which faces: not its
 * `version`, which some materials bump every frame without changing what they cover.
 */
function seeThroughCode(m: Material): number {
  return (m.transparent ? 1 : 0) + (m.depthWrite ? 2 : 0) + (m.depthTest ? 4 : 0) + 8 * m.side + 32 * m.opacity;
}

/** Fold a matrix into the running sums, weighted by its position `k` in the walk. */
function fold(sums: Float64Array, m: Matrix4, k: number): void {
  const e = m.elements;
  for (let i = 0; i < 16; i++) {
    sums[0]! += e[i]!;
    sums[1]! += e[i]! * (k + 1) * (i + 1);
  }
}

/**
 * A fingerprint of what the view's depth and normals depend on. Two frames with the same one
 * draw the same depth (to the rounding of the sums, which a real move does not fall under).
 */
export function viewKey(root: Object3D, camera: Camera): Float64Array {
  const sums = new Float64Array(5);
  fold(sums, camera.matrixWorld, 0);
  fold(sums, camera.projectionMatrix, 1);
  let k = 2;
  root.traverseVisible((o) => {
    const d = o as Drawn;
    if (!d.geometry) return;
    fold(sums, o.matrixWorld, k);
    sums[2]! += (d.geometry.id + 1) * (k + 1);
    const materials = Array.isArray(d.material) ? d.material : d.material ? [d.material] : [];
    for (const m of materials) sums[3]! += (materialId(m) + seeThroughCode(m)) * (k + 1);
    k++;
  });
  sums[4] = k;
  return sums;
}

/** Whether two keys are the same. */
export function sameKey(a: Float64Array | null, b: Float64Array): boolean {
  return a !== null && a.length === b.length && a.every((v, i) => v === b[i]);
}
