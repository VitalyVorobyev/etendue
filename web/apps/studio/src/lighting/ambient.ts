import type { AmbientSpec, SceneSpec } from "@etendue/wasm";

/** White: the colour of an ambient light with none given. */
const WHITE: [number, number, number] = [1, 1, 1];

/**
 * `scene` with its ambient light at `radiance` (W/(m²·sr), uniform over the sphere); 0 or less
 * removes it, so a document without one stays without one. The colour is kept.
 */
export function withAmbient(scene: SceneSpec, radiance: number): SceneSpec {
  const { ambient: _, ...rest } = scene;
  if (!(radiance > 0)) return rest;
  const color = scene.ambient?.color ?? WHITE;
  const ambient: AmbientSpec = { radiance, color };
  return { ...rest, ambient };
}
