/**
 * The emitting face of a rectangular (area) light, drawn in the 3-D view only: a luminous
 * rectangle in the light's tint at its radiance under the view's exposure, rolled off below white
 * as a station's face is (`lighting/diffuser.ts`), on its emitting side (+Z of the light frame).
 * So one sees where an LED strip's light leaves it; the camera previews see the light only by what
 * it lights, as before (the face is on the gizmo layer).
 */

import type { LightSpec } from "@etendue/wasm";
import { GIZMO_LAYER } from "@vitavision/three";
import { useMemo } from "react";
import * as THREE from "three";

import { faceRadiance } from "../lighting/diffuser";
import { stationRadiance, tint } from "../lighting/emitters";
import { useLighting } from "../lighting/store";
import { viewExposure } from "../lighting/viewExposure";

const onView = (o: THREE.Object3D | null) => o?.layers.set(GIZMO_LAYER);

export function AreaLightFace({ light }: { light: LightSpec }) {
  const view = viewExposure(useLighting());
  const shape = light.shape;
  const color = useMemo(() => {
    const level = faceRadiance(stationRadiance(light)[0] ?? 0, view);
    return new THREE.Color(...tint(light.color)).multiplyScalar(level);
  }, [light, view]);
  if (shape.type !== "area" || !(light.power_w > 0)) return null;
  const [w, h] = shape.size_m;
  return (
    <mesh ref={onView} position={[0, 0, 0.0005]} raycast={() => undefined}>
      <planeGeometry args={[w, h]} />
      <meshBasicMaterial color={color} side={THREE.FrontSide} />
    </mesh>
  );
}
