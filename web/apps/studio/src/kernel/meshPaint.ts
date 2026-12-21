/**
 * A mesh file that does not say how metallic its surface is was painted, not machined.
 *
 * glTF's default metalness is 1: a material without `metallicFactor`, and a primitive without
 * any material (three.js's default material), load as bare metal. Metal has no diffuse colour,
 * and the view lights matte surfaces only (the cell's strips and the walls' probe; there is no
 * environment to reflect), so such a robot drew black whatever the light. URDF colours and
 * material-less meshes come out of robot descriptions that way (the asset builder now states
 * the metalness; meshes built before it did still load here).
 *
 * A material whose file states its metalness (a factor or a metallic-roughness texture) is
 * left exactly as the file has it.
 */

import { Mesh, MeshStandardMaterial, type Object3D } from "three";

/** A painted surface's roughness: a satin finish, between gloss and the matte default of 1. */
export const PAINT_ROUGHNESS = 0.6;

/** The albedo of a mesh with no material at all (linear): white paint's, not glTF's default 1. */
export const PAINT_ALBEDO = 0.8;

/** The part of a glTF material definition this reads. */
interface MaterialDef {
  pbrMetallicRoughness?: {
    baseColorFactor?: unknown;
    baseColorTexture?: unknown;
    metallicFactor?: number;
    roughnessFactor?: number;
    metallicRoughnessTexture?: unknown;
  };
}

/** What `paintUnstated` needs of a loaded glTF: its scene and its parser's bookkeeping. */
export interface LoadedGltf {
  scene: Object3D;
  parser: { json: { materials?: MaterialDef[] }; associations: Map<unknown, { materials?: number }> };
}

/** Whether `def` (absent: three.js's default material) states the surface's metalness. */
export function statesMetalness(def: MaterialDef | undefined): boolean {
  const pbr = def?.pbrMetallicRoughness;
  return pbr?.metallicFactor !== undefined || pbr?.metallicRoughnessTexture !== undefined;
}

/**
 * Whether `gltf`'s file states how its surfaces look: any material with a base colour (a factor
 * or a texture) or a stated metalness. A part drawn from such a file shows its own materials in
 * the 3-D view (`scene/PartMeshes.tsx`).
 */
export function statesMaterials(gltf: Pick<LoadedGltf, "parser">): boolean {
  return (gltf.parser.json.materials ?? []).some((def) => {
    const pbr = def.pbrMetallicRoughness;
    return pbr?.baseColorFactor !== undefined || pbr?.baseColorTexture !== undefined || statesMetalness(def);
  });
}

/** The key of a loaded scene's `userData` that records {@link statesMaterials}. */
export const STATED_MATERIALS = "etendueStatedMaterials";

/** Make every material of `gltf` that does not state its metalness paint: metalness 0 and,
 * unless the file states one, `PAINT_ROUGHNESS`; a mesh without a material is `PAINT_ALBEDO` grey. */
export function paintUnstated(gltf: LoadedGltf): void {
  const defs = gltf.parser.json.materials ?? [];
  const seen = new Set<MeshStandardMaterial>();
  gltf.scene.traverse((node) => {
    if (!(node instanceof Mesh)) return;
    const own: unknown = node.material;
    const materials: unknown[] = Array.isArray(own) ? own : [own];
    for (const m of materials) {
      if (!(m instanceof MeshStandardMaterial) || seen.has(m)) continue;
      seen.add(m);
      const index = gltf.parser.associations.get(m)?.materials;
      const def = index === undefined ? undefined : defs[index];
      if (statesMetalness(def)) continue;
      m.metalness = 0;
      if (def?.pbrMetallicRoughness?.roughnessFactor === undefined) m.roughness = PAINT_ROUGHNESS;
      if (def === undefined) m.color.setScalar(PAINT_ALBEDO);
    }
  });
}
