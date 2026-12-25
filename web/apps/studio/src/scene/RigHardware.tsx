import type { CameraSpec, LaserSpec, RigSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer, setShadowFlags } from "@vitavision/three";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

import { mountLayout } from "./rigMount";
import { type Finish, type HardwarePart, byFinish, cameraParts, laserParts } from "./visionHardware";

/** Put rig hardware on the view's layer (the previews do not draw it), casting and taking the key light's shadows. */
function onViewLayer(root: THREE.Object3D): void {
  setLayer(root, GIZMO_LAYER);
  setShadowFlags([root], { cast: true, receive: true });
}

/** The hardware's shapes, made once and shared by every camera and laser (display only). */
let cameraShapes: HardwarePart[] | null = null;
let laserShapes: HardwarePart[] | null = null;
const shapesOfCamera = () => (cameraShapes ??= byFinish(cameraParts()));
const shapesOfLaser = () => (laserShapes ??= byFinish(laserParts()));

/** The finishes of a device: anodised black body and lens, bright machined mount, dark glass. */
function finishes(body: number, band: number, glow: number): Record<Finish, THREE.Material> {
  return {
    body: new THREE.MeshStandardMaterial({ color: body, metalness: 0.55, roughness: 0.5 }),
    fins: new THREE.MeshStandardMaterial({ color: body, metalness: 0.6, roughness: 0.42 }),
    mount: new THREE.MeshStandardMaterial({ color: 0xb9bec4, metalness: 0.9, roughness: 0.3 }),
    lens: new THREE.MeshStandardMaterial({ color: 0x141518, metalness: 0.35, roughness: 0.45 }),
    knurl: new THREE.MeshStandardMaterial({ color: 0x0c0d0f, metalness: 0.2, roughness: 0.7 }),
    glass: new THREE.MeshPhysicalMaterial({
      color: 0x0a0f18,
      metalness: 0,
      roughness: 0.04,
      clearcoat: 1,
      clearcoatRoughness: 0.02,
      iridescence: 0.8,
      iridescenceIOR: 1.38,
    }),
    rubber: new THREE.MeshStandardMaterial({ color: 0x18191b, metalness: 0, roughness: 0.85 }),
    band: new THREE.MeshStandardMaterial({ color: band, metalness: 0.5, roughness: 0.35 }),
    screw: new THREE.MeshStandardMaterial({ color: 0x8d9298, metalness: 0.9, roughness: 0.35 }),
    glow: new THREE.MeshStandardMaterial({ color: glow, emissive: glow, emissiveIntensity: 1.6 }),
  };
}

/** Draw `parts` in `materials`, on the view's layer, with optional picking. */
function Hardware({
  parts,
  materials,
  onSelect,
}: {
  parts: HardwarePart[];
  materials: Record<Finish, THREE.Material>;
  onSelect?: (() => void) | undefined;
}) {
  const groupRef = useRef<THREE.Group>(null);
  useEffect(() => {
    if (groupRef.current) onViewLayer(groupRef.current);
  }, [parts, materials]);
  useEffect(() => () => Object.values(materials).forEach((m) => m.dispose()), [materials]);
  const picking = onSelect
    ? {
        onClick: (e: { stopPropagation: () => void }) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};
  return (
    <group ref={groupRef} {...picking}>
      {parts.map((p) => (
        <mesh key={p.finish} geometry={p.geometry} material={materials[p.finish]} />
      ))}
    </group>
  );
}

/**
 * An industrial camera at the camera's optical origin (OpenCV frame: +Z forward, the hardware
 * behind `z = 0`; `visionHardware.ts`). Its mount's band shows what the camera is: amber when
 * selected, violet with a tilted (Scheimpflug) sensor, steel otherwise.
 */
export function CameraHousing({
  camera,
  active,
  onSelect,
}: {
  camera: CameraSpec;
  active: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const tilted = camera.params.sensor.type === "scheimpflug";
  const band = active ? 0xf59e0b : tilted ? 0x7c4dbd : 0x5d6a78;
  const materials = useMemo(() => finishes(active ? 0x3a414a : 0x24282d, band, 0x22c55e), [active, band]);
  return <Hardware parts={shapesOfCamera()} materials={materials} onSelect={onSelect} />;
}

/**
 * A laser line module at the laser's optical origin (+Z emission, the hardware behind `z = 0`),
 * its line window glowing in the laser's colour.
 */
export function LaserHousing({
  laser,
  active,
  onSelect,
}: {
  laser: LaserSpec;
  active: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const beam = laser.wavelength_nm < 480 ? 0x8b5cf6 : laser.wavelength_nm < 580 ? 0x22c55e : 0xef4444;
  const materials = useMemo(() => finishes(active ? 0x4a5160 : 0x2a2f36, 0xd97706, beam), [active, beam]);
  return <Hardware parts={shapesOfLaser()} materials={materials} onSelect={onSelect} />;
}

const NO_LASERS: readonly LaserSpec[] = [];

/**
 * The plate the cameras and lasers of a `rig` stand on (`rigMount.ts`): a machined ring under
 * their backs, a post from it to each device's cable gland, and a hub below. In the `rig` frame.
 */
export function RigMountPlate({
  rig,
  cameras,
  lasers = NO_LASERS,
}: {
  rig: RigSpec;
  cameras: readonly CameraSpec[];
  lasers?: readonly LaserSpec[];
}) {
  const groupRef = useRef<THREE.Group>(null);
  const layout = useMemo(() => {
    const own = [...cameras.filter((c) => c.parent === rig.id), ...lasers.filter((l) => l.parent === rig.id)];
    return own.length >= 2 ? mountLayout(own) : null;
  }, [cameras, lasers, rig.id]);

  const shapes = useMemo(() => {
    if (!layout) return null;
    const { inner, outer, top, thickness, posts, hub } = layout;
    const ring = new THREE.Shape();
    ring.absarc(0, 0, outer, 0, Math.PI * 2, false);
    const hole = new THREE.Path();
    hole.absarc(0, 0, inner, 0, Math.PI * 2, true);
    ring.holes.push(hole);
    const plate = new THREE.ExtrudeGeometry(ring, {
      depth: thickness - 1e-3,
      bevelEnabled: true,
      bevelThickness: 5e-4,
      bevelSize: 5e-4,
      bevelSegments: 1,
      curveSegments: 48,
    });
    plate.translate(0, 0, top - thickness + 5e-4);
    const stands = posts.map((p) => {
      const length = Math.max(p.length, 1e-3);
      const g = new THREE.CylinderGeometry(p.radius, p.radius * 1.15, length, 16);
      g.rotateX(Math.PI / 2);
      g.translate(p.foot[0], p.foot[1], top + length / 2);
      return g;
    });
    const hubGeometry = new THREE.CylinderGeometry(hub.radius, hub.radius, hub.length, 32);
    hubGeometry.rotateX(Math.PI / 2);
    hubGeometry.translate(0, 0, top - thickness - hub.length / 2);
    return { plate, stands, hub: hubGeometry };
  }, [layout]);

  const materials = useMemo(
    () => ({
      plate: new THREE.MeshStandardMaterial({ color: 0xa7adb4, metalness: 0.75, roughness: 0.34 }),
      post: new THREE.MeshStandardMaterial({ color: 0x2b2f35, metalness: 0.55, roughness: 0.45 }),
    }),
    [],
  );
  useEffect(
    () => () => {
      shapes?.plate.dispose();
      shapes?.hub.dispose();
      shapes?.stands.forEach((g) => g.dispose());
    },
    [shapes],
  );
  useEffect(() => () => Object.values(materials).forEach((m) => m.dispose()), [materials]);
  useEffect(() => {
    if (groupRef.current) onViewLayer(groupRef.current);
  }, [shapes]);

  if (!shapes) return null;
  return (
    <group ref={groupRef}>
      <mesh geometry={shapes.plate} material={materials.plate} />
      <mesh geometry={shapes.hub} material={materials.plate} />
      {shapes.stands.map((g) => (
        <mesh key={g.uuid} geometry={g} material={materials.post} />
      ))}
    </group>
  );
}
