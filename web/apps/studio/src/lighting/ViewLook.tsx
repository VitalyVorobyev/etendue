/**
 * The 3-D view's display aids, none of which a camera preview sees or a number reads: one key
 * light that casts soft shadows (`keyLight.ts`), on the gizmo layer, and the level of the room
 * environment that `SceneCanvas` puts on the scene for metal to reflect (lifted off the scene for
 * each preview draw, `preview/sharedPreviews.ts`). Both are held at a fixed display level
 * whatever the exposure, as the viewer's fill is (`PhysicalLights.tsx`).
 */

import type { BakedScenario, SceneSpec } from "@etendue/wasm";
import { GIZMO_LAYER } from "@vitavision/three";
import { useEffect, useMemo } from "react";
import { DirectionalLight } from "three";

import { type Bounds, keyLight } from "./keyLight";

/** The linear level (before tone mapping) the key light adds to a white surface facing it. */
export const KEY_LEVEL = 1.6;
/** The room environment's strength, as a linear display level. */
export const ENV_LEVEL = 0.04;
/** The key's shadow map, px a side. */
const SHADOW_MAP = 2048;

/** The room environment's intensity at `exposure`, so it shows at {@link ENV_LEVEL}. */
export function environmentIntensity(exposure: number): number {
  return ENV_LEVEL / Math.max(exposure, 1e-9);
}

/** Stand `light` at `2·radius` from the bounds' centre along `direction`, its shadow covering them. */
function placeKey(light: DirectionalLight, direction: readonly [number, number, number], bounds: Bounds): void {
  const { centre, radius } = bounds;
  light.position.set(
    centre[0] + 2 * radius * direction[0],
    centre[1] + 2 * radius * direction[1],
    centre[2] + 2 * radius * direction[2],
  );
  light.target.position.set(...centre);
  light.target.updateMatrixWorld();
  const cam = light.shadow.camera;
  cam.left = -radius;
  cam.right = radius;
  cam.top = radius;
  cam.bottom = -radius;
  cam.near = 0.01;
  cam.far = 4 * radius;
  cam.updateProjectionMatrix();
  light.shadow.needsUpdate = true;
}

/** Hold `light` at {@link KEY_LEVEL} under `exposure`, casting shadows with `shadows`. */
function levelKey(light: DirectionalLight, exposure: number, shadows: boolean): void {
  // three.js's diffuse response to a directional light of intensity I is ρ·I/π.
  light.intensity = (Math.PI * KEY_LEVEL) / Math.max(exposure, 1e-9);
  light.castShadow = shadows;
}

/**
 * The key light of `scene` (placed by `baked`'s first sample), adding {@link KEY_LEVEL} to a white
 * surface facing it at `exposure`; it casts soft shadows with `shadows`.
 */
export function ViewKeyLight({
  scene,
  baked,
  exposure,
  shadows,
}: {
  scene: SceneSpec;
  baked: BakedScenario;
  exposure: number;
  shadows: boolean;
}) {
  const { direction, bounds } = useMemo(() => keyLight(scene, baked), [scene, baked]);
  const light = useMemo(() => {
    const l = new DirectionalLight(0xfff8f0, 1);
    l.layers.set(GIZMO_LAYER);
    l.shadow.mapSize.set(SHADOW_MAP, SHADOW_MAP);
    l.shadow.radius = 10;
    l.shadow.blurSamples = 16;
    l.shadow.bias = -0.0004;
    l.shadow.normalBias = 0.004;
    return l;
  }, []);
  useEffect(() => () => light.dispose(), [light]);
  useEffect(() => placeKey(light, direction, bounds), [light, direction, bounds]);
  useEffect(() => levelKey(light, exposure, shadows), [light, exposure, shadows]);
  return (
    <>
      <primitive object={light} />
      <primitive object={light.target} />
    </>
  );
}
