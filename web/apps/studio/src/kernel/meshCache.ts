/**
 * Robot meshes, fetched and parsed once per URL. Every bake builds a new frame tree, and
 * `Robot` loads its meshes again for it: from this cache that is a clone, not a download.
 *
 * A clone shares the cached geometry. `Robot` disposes what it attached when it unmounts, which
 * only frees the GPU copy: three.js uploads the geometry again when a later clone is drawn.
 *
 * The file's bytes are fetched once too, and shared with the kernel, which tests target points
 * against the same meshes (self-occlusion, `occluders.ts`).
 *
 * A material that does not state its metalness is made paint as it loads (`meshPaint.ts`), and
 * the scene records whether its file states its materials at all (`STATED_MATERIALS` in its
 * `userData`, which a clone copies).
 */

import type { MeshLoader } from "@vitavision/three";
import type { Object3D } from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";

import { STATED_MATERIALS, paintUnstated, statesMaterials } from "./meshPaint";

const cache = new Map<string, Promise<Object3D>>();
const bytes = new Map<string, Promise<Uint8Array<ArrayBuffer> | null>>();
let gltf: GLTFLoader | undefined;

/** The bytes of the file at `url`, fetched once; `null` if it does not fetch. */
export function meshBytes(url: string): Promise<Uint8Array<ArrayBuffer> | null> {
  let got = bytes.get(url);
  if (!got) {
    got = fetch(url)
      .then((r) => (r.ok ? r.arrayBuffer() : null))
      .then((b) => (b ? new Uint8Array(b) : null))
      .catch(() => null);
    bytes.set(url, got);
  }
  return got;
}

async function parse(url: string): Promise<Object3D> {
  gltf ??= new GLTFLoader();
  const glb = await meshBytes(url);
  // A file that does not fetch: the loader asks for it and reports why it failed.
  const loaded = glb ? await gltf.parseAsync(glb.buffer, "") : await gltf.loadAsync(url);
  paintUnstated(loaded);
  loaded.scene.userData[STATED_MATERIALS] = statesMaterials(loaded);
  return loaded.scene;
}

/** A glTF loader that downloads each URL once and hands out clones. */
export const cachedMeshLoader: MeshLoader = {
  load(url: string): Promise<Object3D> {
    let mesh = cache.get(url);
    if (!mesh) {
      // A failure is kept too: a missing mesh (robot assets not built) is not asked for again at
      // every bake. Reloading the app retries.
      mesh = parse(url);
      cache.set(url, mesh);
    }
    return mesh.then((m) => m.clone(true));
  },
};
