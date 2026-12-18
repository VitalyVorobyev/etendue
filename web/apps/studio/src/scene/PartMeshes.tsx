/**
 * A scene's parts (fixtures, workpieces) drawn from their meshes: the glTF binary each names,
 * relative to the scene file, at the part's frame, in one plain matte grey of the part's stated
 * reflectance (its albedo, as the render takes it: a Lambertian surface), or the renderer's grey
 * mesh material without one. A part whose mesh does not load (not served, a scene that is not a
 * file, no such file) is drawn as its frame's axes instead, without an error.
 */

import type { PartSpec } from "@etendue/wasm";
import { AtFrame, FrameAxes, invalidateScene, useFrameTree } from "@vitavision/three-react";
import { memo, useEffect, useMemo, useState } from "react";
import * as THREE from "three";

import { cachedMeshLoader } from "../kernel/meshCache";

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
  useEffect(() => {
    if (!object) return;
    object.traverse((o) => {
      if ((o as THREE.Mesh).isMesh) (o as THREE.Mesh).material = material;
    });
    // Camera previews draw on their own schedule: they see the part from now on.
    invalidateScene(runtime);
  }, [object, material, runtime]);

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
