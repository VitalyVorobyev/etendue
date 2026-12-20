/**
 * The station light as the camera previews see it in a laser frame (`store.ts`'s
 * `stationScale`): a 90 µs snap records the station's light, and the walls' light it makes, at
 * a fraction of the target frame's level. The 3-D view and the previews draw one scene, so what
 * the station lights is scaled only for the length of a preview's draw (`sharedPreviews.ts`) and
 * put back at once: the 3-D view always shows the station at full power.
 *
 * Whatever emits or carries the station's light registers here: its lights, its glowing faces,
 * the walls at their solved radiance and the walls' light probe.
 */

import type { Light, Material, Object3D } from "three";
import { Color } from "three";

/** Scale for one draw; returns what puts it back. */
export type ScaleFor = (scale: number) => () => void;

const registered = new Set<ScaleFor>();

/** Register `fn`; returns the unregister function. */
export function onPreviewScale(fn: ScaleFor): () => void {
  registered.add(fn);
  return () => {
    registered.delete(fn);
  };
}

/** Scale everything registered by `scale` (≠ 1) for one draw; returns what puts it all back. */
export function scaleForPreview(scale: number): () => void {
  if (scale === 1) return () => {};
  const restore = [...registered].map((fn) => fn(scale));
  return () => restore.forEach((r) => r());
}

/**
 * Scale the light that `root` emits or carries: every light's intensity, every unlit material's
 * colour (a face drawn at its radiance) and every lit material's emission. Returns what puts it
 * back.
 */
export function scaleEmission(root: Object3D, scale: number): () => void {
  const undo: (() => void)[] = [];
  const seen = new Set<Material>();
  root.traverse((o) => {
    if ((o as Light).isLight) {
      const light = o as Light;
      const was = light.intensity;
      light.intensity = was * scale;
      undo.push(() => {
        light.intensity = was;
      });
      return;
    }
    const material = (o as Object3D & { material?: Material | Material[] }).material;
    for (const m of Array.isArray(material) ? material : material ? [material] : []) {
      if (seen.has(m)) continue;
      seen.add(m);
      const lit = m as Material & { emissiveIntensity?: number; color?: Color; isMeshBasicMaterial?: boolean };
      if (lit.isMeshBasicMaterial && lit.color instanceof Color) {
        const was = lit.color.clone();
        lit.color.multiplyScalar(scale);
        undo.push(() => lit.color!.copy(was));
      } else if (typeof lit.emissiveIntensity === "number" && lit.emissiveIntensity > 0) {
        const was = lit.emissiveIntensity;
        lit.emissiveIntensity = was * scale;
        undo.push(() => {
          lit.emissiveIntensity = was;
        });
      }
    }
  });
  return () => undo.forEach((u) => u());
}
