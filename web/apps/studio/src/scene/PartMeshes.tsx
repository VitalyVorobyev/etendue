/**
 * A scene's parts (fixtures, workpieces) drawn from their meshes: the glTF binary each names,
 * relative to the scene file, at the part's frame. The camera previews see it in one plain matte
 * grey of the part's stated reflectance (its albedo, as the render takes it: a Lambertian
 * surface), or the renderer's grey mesh material without one. The 3-D view draws a mesh whose
 * file states its materials (`kernel/meshPaint.ts`'s `statesMaterials`) in those materials: by
 * name from the view's material library where it has the name (`lighting/displayMaterials.ts`),
 * else in their own colours and metal; one that states none in the same grey
 * (`lighting/viewFinish.ts`). A part
 * casts and takes the view's key-light shadows. A part whose mesh does not load (not served, a
 * scene that is not a file, no such file) is drawn as its frame's axes instead, without an error.
 */

import type { PartSpec } from "@etendue/wasm";
import { FrameAxes, invalidateScene, useFrameTree } from "@vitavision/three-react";
import { memo, useEffect, useMemo, useState } from "react";
import * as THREE from "three";

import { displayMaterial } from "../lighting/displayMaterials";
import { dressForView, undress } from "../lighting/viewFinish";
import { AtFrame } from "./AtFrame";
import { isSoftwareWebGL } from "./softwareWebGL";
import { cachedMeshLoader } from "../kernel/meshCache";
import { STATED_MATERIALS } from "../kernel/meshPaint";
import { reportPartBox } from "./partBounds";

/** The renderer's grey of a mesh without a stated reflectance (the Blender backend's robot material). */
export const DEFAULT_PART_GREY = 0.35;

/** The matte material of a part of reflectance `rho` (linear, so the grey is the albedo). */
export function partMaterial(rho: number | null | undefined): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: new THREE.Color().setScalar(rho ?? DEFAULT_PART_GREY),
    roughness: 1,
    metalness: 0,
  });
}

type PartMesh = THREE.Mesh<THREE.BufferGeometry, THREE.Material | THREE.Material[]>;

/**
 * Put `material` (the part's grey) on every mesh of `object`, for the camera previews; where the
 * file states its materials, the view keeps drawing the mesh's own (`own`, kept from the first
 * call: a clone loads with them). Every mesh casts and takes shadows.
 */
export function applyPartMaterial(
  object: THREE.Object3D,
  material: THREE.Material,
  own: WeakMap<THREE.Object3D, THREE.Material | THREE.Material[]>,
): void {
  const stated = object.userData[STATED_MATERIALS] === true;
  object.traverse((o) => {
    if (!(o as THREE.Mesh).isMesh) return;
    const mesh = o as PartMesh;
    if (!own.has(mesh)) own.set(mesh, mesh.material);
    undress(mesh);
    mesh.material = material;
    if (stated) {
      const file = own.get(mesh)!;
      const software = isSoftwareWebGL();
      dressForView(
        mesh,
        Array.isArray(file) ? file.map((m) => displayMaterial(m, software)) : displayMaterial(file, software),
      );
    }
    mesh.castShadow = true;
    mesh.receiveShadow = true;
  });
}

/** The box of `object`'s meshes in `object`'s own frame (wherever its parent stands). */
export function boundsInFrame(object: THREE.Object3D): THREE.Box3 {
  object.updateMatrixWorld(true);
  const toObject = object.matrixWorld.clone().invert();
  const box = new THREE.Box3();
  object.traverse((o) => {
    const mesh = o as THREE.Mesh;
    if (!mesh.isMesh) return;
    mesh.geometry.computeBoundingBox();
    const b = mesh.geometry.boundingBox;
    if (b) box.union(b.clone().applyMatrix4(toObject.clone().multiply(mesh.matrixWorld)));
  });
  return box;
}

/** What became of a part's mesh. */
type Loaded = { url: string; object: THREE.Object3D } | { url: string | null; object: null };

const PartMesh = memo(function PartMesh({
  part,
  url,
  axes,
}: {
  part: PartSpec;
  /** The mesh's URL; null when the scene has no folder to resolve it in. */
  url: string | null;
  /** Whether to draw the part's axes when its mesh does not load (the view draws them otherwise). */
  axes: boolean;
}) {
  const runtime = useFrameTree();
  const [loaded, setLoaded] = useState<Loaded>({ url: null, object: null });
  const material = useMemo(() => partMaterial(part.reflectance), [part.reflectance]);
  useEffect(() => () => material.dispose(), [material]);

  useEffect(() => {
    if (url === null) return;
    let live = true;
    cachedMeshLoader
      .load(url)
      .then((object) => live && setLoaded({ url, object }))
      .catch(() => live && setLoaded({ url, object: null }));
    return () => {
      live = false;
    };
  }, [url]);

  const object = loaded.url === url ? loaded.object : null;
  const own = useMemo(() => new WeakMap<THREE.Object3D, THREE.Material | THREE.Material[]>(), []);
  useEffect(() => {
    if (!object) return;
    applyPartMaterial(object, material, own);
    // Camera previews draw on their own schedule: they see the part from now on.
    invalidateScene(runtime);
  }, [object, material, runtime, own]);
  // The mesh's bounds in the part's frame, for the view's floor (`partBounds.ts`).
  useEffect(() => {
    if (!object) return;
    const box = boundsInFrame(object);
    reportPartBox(part.id, box.isEmpty() ? null : { min: box.min.toArray(), max: box.max.toArray() });
    return () => reportPartBox(part.id, null);
  }, [object, part.id]);

  return (
    <AtFrame name={part.id}>
      {object ? (
        <primitive object={object} />
      ) : (
        axes && (loaded.url === url || url === null) && <FrameAxes size={0.04} />
      )}
    </AtFrame>
  );
});

/**
 * Every part of the scene; `meshUrl` resolves a scene-relative mesh path (null: the scene is not
 * a file). `axes`: draw a part's axes when its mesh fails, because the view does not draw them.
 */
export function PartMeshes({
  parts,
  meshUrl,
  axes,
}: {
  parts: readonly PartSpec[];
  meshUrl: ((path: string) => string) | null;
  axes: boolean;
}) {
  return (
    <>
      {parts.map((p) => (
        <PartMesh key={p.id} part={p} url={meshUrl ? meshUrl(p.mesh) || null : null} axes={axes} />
      ))}
    </>
  );
}
