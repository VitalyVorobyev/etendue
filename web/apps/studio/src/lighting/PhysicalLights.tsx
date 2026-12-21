import type { AmbientSpec, LightSpec } from "@etendue/wasm";
import { GIZMO_LAYER } from "@vitavision/three";
import { useEffect, useMemo, useRef } from "react";
import {
  Color,
  type Group,
  LightProbe,
  Matrix4,
  Object3D,
  Quaternion,
  type SphericalHarmonics3,
  SpotLight,
  Vector3,
} from "three";
import { RectAreaLightUniformsLib } from "three/examples/jsm/lights/RectAreaLightUniformsLib.js";

import { type Emitter, type RectEmitter, emittersOf, tint } from "./emitters";
import { WHITE_KEY } from "./exposure";
import { PAPER } from "./material";
import { onPreviewScale, scaleEmission } from "./previewScale";
import { onPhysicalForPreview } from "./viewFinish";

let rectAreaReady = false;
/** `RectAreaLight` needs its lookup tables registered once per page. */
export function ensureRectAreaLight(): void {
  if (!rectAreaReady) {
    RectAreaLightUniformsLib.init();
    rectAreaReady = true;
  }
}

/**
 * The orientation of a three.js `RectAreaLight` for `e`: it emits along its local −Z, with its
 * width along local X and its height along local Y.
 */
export function rectQuaternion(e: RectEmitter): Quaternion {
  const x = new Vector3(...e.u);
  const z = new Vector3(...e.normal).negate();
  const y = new Vector3().crossVectors(z, x);
  return new Quaternion().setFromRotationMatrix(new Matrix4().makeBasis(x, y, z));
}

function SpotEmitterLight({ e, color }: { e: Extract<Emitter, { kind: "spot" }>; color: Color }) {
  const [light, target] = useMemo(() => {
    const s = new SpotLight(color, e.intensity, 0, e.halfAngle, e.penumbra, 2);
    s.position.set(...e.center);
    const t = new Object3D();
    t.position.set(e.center[0] + e.axis[0], e.center[1] + e.axis[1], e.center[2] + e.axis[2]);
    s.target = t;
    return [s, t];
  }, [e, color]);
  useEffect(() => () => light.dispose(), [light]);
  return (
    <>
      <primitive object={light} />
      <primitive object={target} />
    </>
  );
}

/**
 * A scene light as three.js lights, in its own frame (mount it in the light's `AtFrame`): a ring
 * or a table as rectangular area lights of its radiance, a point or a spot as one. On software
 * WebGL (`software`) each rectangle becomes a point light of its on-axis intensity `L·A`, which
 * three.js draws far more cheaply. On the physical layer: the camera previews are lit by them,
 * dimmed in a laser frame's (`previewScale.ts`).
 */
export function PhysicalLight({ light, software }: { light: LightSpec; software: boolean }) {
  const emitters = useMemo(() => emittersOf(light), [light]);
  const color = useMemo(() => new Color(...tint(light.color)), [light.color]);
  const group = useRef<Group>(null);
  useEffect(() => {
    if (!software) ensureRectAreaLight();
  }, [software]);
  useEffect(() => onPreviewScale((scale) => (group.current ? scaleEmission(group.current, scale) : () => {})), []);
  return (
    <group ref={group}>
      {emitters.map((e) => {
        const key = `${e.kind}-${e.center.join(",")}`;
        if (e.kind === "rect") {
          return software ? (
            <pointLight
              key={key}
              position={e.center}
              color={color}
              intensity={e.radiance * e.width * e.height}
              distance={0}
              decay={2}
            />
          ) : (
            <rectAreaLight
              key={key}
              position={e.center}
              quaternion={rectQuaternion(e)}
              args={[color, 1, e.width, e.height]}
              intensity={e.radiance}
            />
          );
        }
        if (e.kind === "point") {
          return (
            <pointLight key={key} position={e.center} color={color} intensity={e.intensity} distance={0} decay={2} />
          );
        }
        return <SpotEmitterLight key={key} e={e} color={color} />;
      })}
    </group>
  );
}

/**
 * The scene's uniform ambient light on the physical layer (`ambient`, radiance in W/(m²·sr)). A
 * cell with neither lights nor an ambient light gets one that draws paper at the display level a
 * metered white gets, so it still shows its pattern (and says so in the view).
 */
export function UniformAmbient({ ambient }: { ambient?: AmbientSpec | null | undefined }) {
  // three.js's diffuse response to an ambient of intensity I is ρ·I/π. The scene's ambient light
  // of radiance L (W/(m²·sr)) gives a surface ρ·L, as an area light's radiance does, so its
  // intensity is π·L: it brightens with the lights, under the same exposure.
  const radiance = ambient?.radiance ?? 0;
  const color = useMemo(() => new Color(...tint(ambient?.color ?? [1, 1, 1])), [ambient?.color]);
  if (radiance > 0) return <ambientLight color={color} intensity={Math.PI * radiance} />;
  return <ambientLight intensity={(Math.PI * WHITE_KEY) / PAPER} />;
}

/**
 * How much of the walls' light the 3-D view gives what stands in the cell. The probe is one smooth
 * light from every side (`wallsProbe.ts`), so in a white cell it draws a white robot as a flat
 * silhouette the colour of the walls; the view turns it down by this much and lets its key light
 * (`ViewLook.tsx`) give the form instead. A display aid: the camera previews take it in full.
 */
export const VIEW_WALLS_LIGHT = 0.4;

/**
 * An enclosure's walls' light on the physical layer: the solved walls as a light probe
 * (`wallsProbe.ts`, radiance in W/(m²·sr), so it brightens with the strips under the same
 * exposure). Every lit surface takes it by the direction it faces, the camera previews in full,
 * the 3-D view at {@link VIEW_WALLS_LIGHT}; a laser frame's previews dim it with the strips
 * (`previewScale.ts`).
 */
export function WallsLight({ sh }: { sh: SphericalHarmonics3 }) {
  const probe = useMemo(() => new LightProbe(sh, VIEW_WALLS_LIGHT), [sh]);
  useEffect(
    () =>
      onPhysicalForPreview(() => {
        probe.intensity = 1;
        return () => {
          probe.intensity = VIEW_WALLS_LIGHT;
        };
      }),
    [probe],
  );
  useEffect(() => onPreviewScale((scale) => scaleEmission(probe, scale)), [probe]);
  return <primitive object={probe} />;
}

/**
 * A faint fill on the gizmo layer, for the 3-D view only (the camera previews never see it): a
 * display aid where the cell's light has no walls to bounce off, enough to make out what it
 * leaves dark, at about `level` of the display's white, whatever the exposure.
 */
export function ViewerFill({ exposure, level = 0.15 }: { exposure: number; level?: number }) {
  return (
    <hemisphereLight
      ref={(o) => {
        o?.layers.set(GIZMO_LAYER);
      }}
      args={[0xe8edf2, 0x5a5d60]}
      intensity={(Math.PI * level) / Math.max(exposure, 1e-9)}
    />
  );
}

/** The viewer's floor: a dark neutral grey (linear albedo 0.06), a lab's floor round the cell. */
const FLOOR = new Color().setScalar(0.06);

/**
 * A neutral matte floor under the cell, at `z` (world), for the 3-D view only (the gizmo layer:
 * the scene document has no floor, so the camera previews do not see one). It takes the cell's
 * light and the viewer's fill like everything else, and the key light's shadows, so the cell
 * stands on something.
 */
export function PhysicalFloor({ z, size = 8 }: { z: number; size?: number }) {
  return (
    <mesh
      position={[0, 0, z - 5e-4]}
      ref={(o) => {
        o?.layers.set(GIZMO_LAYER);
      }}
      raycast={() => undefined}
      receiveShadow
    >
      <planeGeometry args={[size, size]} />
      {/* Pushed back further than an enclosure's walls, so one standing on this floor shows its own. */}
      <meshStandardMaterial
        color={FLOOR}
        roughness={1}
        metalness={0}
        polygonOffset
        polygonOffsetFactor={8}
        polygonOffsetUnits={8}
      />
    </mesh>
  );
}
