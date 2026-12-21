/**
 * Materials the 3-D view draws in place of the physical ones. The view and the camera previews
 * draw one scene (`preview/sharedPreviews.ts`), so a mesh can hold only one material at a time:
 * a mesh dressed for the view holds its view material, and keeps its physical one here, and each
 * preview draw puts the physical ones back for its length ({@link physicalForPreview}), as a laser
 * frame's draw dims the station (`previewScale.ts`). What a camera sees stays the physical scene:
 * a part in its stated reflectance, a robot in its mesh colours as loaded.
 *
 * The view's finishes: a robot's paint as a satin, clear-coated paint of the same colour
 * ({@link paintFinish}), which takes the view's key light and room reflections (`ViewLook.tsx`)
 * as painted metal does, over smooth normals ({@link smoothNormals}); a part in the materials its
 * mesh file states. A mesh's geometry can be dressed the same way ({@link dressGeometry}): the
 * previews draw the geometry as loaded.
 */

import { type BufferGeometry, type Material, MeshPhysicalMaterial, MeshStandardMaterial, type Object3D } from "three";
import { toCreasedNormals } from "three/examples/jsm/utils/BufferGeometryUtils.js";

type Materials = Material | Material[];
type Dressable = Object3D & { material: Materials };
type Shaped = Object3D & { geometry: BufferGeometry };

/** The physical material of each mesh dressed for the view. */
const physical = new WeakMap<Object3D, Materials>();
/** The geometry, as loaded, of each mesh whose geometry is dressed for the view. */
const loadedGeometry = new WeakMap<Object3D, BufferGeometry>();

/** Draw `mesh` with `view`'s geometry in the 3-D view, keeping its current one for the camera previews. */
export function dressGeometry(mesh: Shaped, view: BufferGeometry): void {
  if (!loadedGeometry.has(mesh)) loadedGeometry.set(mesh, mesh.geometry);
  mesh.geometry = view;
}

/** Undo {@link dressGeometry}: `mesh` holds its geometry as loaded again (a no-op if not dressed). */
export function undressGeometry(mesh: Shaped): void {
  const own = loadedGeometry.get(mesh);
  if (own === undefined) return;
  mesh.geometry = own;
  loadedGeometry.delete(mesh);
}

/** The geometry a camera preview draws `mesh` with: as loaded if dressed, else its own. */
export function physicalGeometry(mesh: Shaped): BufferGeometry {
  return loadedGeometry.get(mesh) ?? mesh.geometry;
}

/**
 * Normals are averaged across an edge whose faces meet within this angle (radians) and kept split
 * across a sharper one: a mesh exported with flat or seam-split normals draws smooth on its curved
 * casings and keeps its machined edges.
 */
export const CREASE_ANGLE = (40 * Math.PI) / 180;

const smoothed = new WeakMap<BufferGeometry, BufferGeometry>();

/**
 * `geometry` with its normals recomputed under {@link CREASE_ANGLE}, made once per geometry (the
 * positions are the same; three's `toCreasedNormals` returns the triangles unindexed).
 */
export function smoothNormals(geometry: BufferGeometry): BufferGeometry {
  let made = smoothed.get(geometry);
  if (!made) {
    // An unindexed geometry would be changed in place: the previews' own must stay as loaded.
    made = toCreasedNormals(geometry.index ? geometry : geometry.clone(), CREASE_ANGLE);
    made.name = `${geometry.name || "mesh"} (view)`;
    smoothed.set(geometry, made);
  }
  return made;
}

/** Draw `mesh` in `view` in the 3-D view, keeping its current material for the camera previews. */
export function dressForView(mesh: Dressable, view: Materials): void {
  if (!physical.has(mesh)) physical.set(mesh, mesh.material);
  mesh.material = view;
}

/** Undo {@link dressForView}: `mesh` holds its physical material again (a no-op if not dressed). */
export function undress(mesh: Dressable): void {
  const own = physical.get(mesh);
  if (own === undefined) return;
  mesh.material = own;
  physical.delete(mesh);
}

/** The material a camera preview draws `mesh` with: its physical one if dressed, else its own. */
export function physicalMaterial(mesh: Dressable): Materials {
  return physical.get(mesh) ?? mesh.material;
}

/** Put something the view draws its own way back as the camera sees it, for one draw; returns what undoes it. */
export type PhysicalFor = () => () => void;

const restorers = new Set<PhysicalFor>();

/**
 * Register what puts a view-only setting other than a material back for each preview draw (a
 * light the view draws at its own strength); returns the unregister function.
 */
export function onPhysicalForPreview(fn: PhysicalFor): () => void {
  restorers.add(fn);
  return () => {
    restorers.delete(fn);
  };
}

/**
 * Put every dressed mesh under `root` back in its physical material, and every registered setting
 * as the camera sees it ({@link onPhysicalForPreview}), for one preview draw; returns what dresses
 * them again.
 */
export function physicalForPreview(root: Object3D): () => void {
  const undo = [...restorers].map((fn) => fn());
  const swapped: [Dressable, Materials][] = [];
  const reshaped: [Shaped, BufferGeometry][] = [];
  root.traverse((o) => {
    const own = physical.get(o);
    if (own !== undefined) {
      const mesh = o as Dressable;
      swapped.push([mesh, mesh.material]);
      mesh.material = own;
    }
    const loaded = loadedGeometry.get(o);
    if (loaded !== undefined) {
      const mesh = o as Shaped;
      reshaped.push([mesh, mesh.geometry]);
      mesh.geometry = loaded;
    }
  });
  return () => {
    for (const [mesh, view] of swapped) mesh.material = view;
    for (const [mesh, view] of reshaped) mesh.geometry = view;
    undo.forEach((u) => u());
  };
}

/** A painted surface's finish in the view: satin, under a thin clear coat. */
export const PAINT_FINISH = { roughness: 0.42, clearcoat: 0.6, clearcoatRoughness: 0.22 } as const;

/** Above this a material is metal (a stated metalness), and keeps its own finish. */
const METAL = 0.5;

const finishes = new WeakMap<Material, Material>();

/**
 * The view's finish of `source`, made once per material: a paint (not metal) as satin paint of
 * the same colour and texture under a clear coat ({@link PAINT_FINISH}); metal and anything that
 * is not a standard material as it is.
 */
export function paintFinish(source: Material): Material {
  if (!(source instanceof MeshStandardMaterial) || source.metalness > METAL) return source;
  let made = finishes.get(source);
  if (!made) {
    const paint = new MeshPhysicalMaterial({
      color: source.color,
      map: source.map,
      normalMap: source.normalMap,
      aoMap: source.aoMap,
      transparent: source.transparent,
      opacity: source.opacity,
      side: source.side,
      metalness: 0,
      roughness: Math.min(source.roughness, PAINT_FINISH.roughness),
      clearcoat: PAINT_FINISH.clearcoat,
      clearcoatRoughness: PAINT_FINISH.clearcoatRoughness,
    });
    paint.name = `${source.name || "paint"} (view)`;
    finishes.set(source, paint);
    made = paint;
  }
  return made;
}

/**
 * Dress every mesh under `root` in the view's finish of its material ({@link paintFinish}), over
 * smooth normals ({@link smoothNormals}).
 */
export function dressInPaint(root: Object3D): void {
  root.traverse((o) => {
    const mesh = o as Partial<Dressable & Shaped> & Object3D;
    if (!(o as { isMesh?: boolean }).isMesh || mesh.material === undefined) return;
    const own = mesh.material;
    const view = Array.isArray(own) ? own.map(paintFinish) : paintFinish(own);
    if (view !== own) dressForView(mesh as Dressable, view);
    if (mesh.geometry?.getAttribute("position") !== undefined && !loadedGeometry.has(o)) {
      dressGeometry(mesh as Shaped, smoothNormals(mesh.geometry));
    }
  });
}
