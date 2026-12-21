import type { CameraSpec, LaserSpec, RigSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer, setShadowFlags } from "@vitavision/three";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

/** Put rig hardware on the view's layer (the previews do not draw it), casting and taking the key light's shadows. */
function onViewLayer(root: THREE.Object3D): void {
  setLayer(root, GIZMO_LAYER);
  setShadowFlags([root], { cast: true, receive: true });
}

/**
 * Machined industrial camera body + lens barrel + Scheimpflug tilt ring collar, placed at the
 * camera's optical origin (OpenCV frame: +Z forward, body behind `z = 0`).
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
  const groupRef = useRef<THREE.Group>(null);
  const tilted = camera.params.sensor.type === "scheimpflug";
  const ringColor = active ? 0xf59e0b : tilted ? 0xa855f7 : 0x38bdf8;

  useEffect(() => {
    if (groupRef.current) onViewLayer(groupRef.current);
  }, [active]);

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
      {/* Camera housing behind the entrance pupil */}
      <mesh position={[0, 0, -0.026]}>
        <boxGeometry args={[0.03, 0.03, 0.034]} />
        <meshStandardMaterial color={active ? 0x2d333b : 0x1f2328} metalness={0.5} roughness={0.45} />
      </mesh>
      {/* Scheimpflug tilt adapter collar (purple) or standard C-mount collar (cyan) */}
      <mesh position={[0, 0, -0.008]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[0.0135, 0.0145, 0.006, 20]} />
        <meshStandardMaterial color={ringColor} metalness={0.4} roughness={0.35} />
      </mesh>
      {/* Lens barrel */}
      <mesh position={[0, 0, 0.003]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[0.0115, 0.0125, 0.016, 20]} />
        <meshStandardMaterial color={0x0f1114} metalness={0.6} roughness={0.28} />
      </mesh>
      {/* Front glass element reflection */}
      <mesh position={[0, 0, 0.0112]}>
        <circleGeometry args={[0.0095, 20]} />
        <meshStandardMaterial color={0x0f172a} metalness={0.85} roughness={0.1} />
      </mesh>
    </group>
  );
}

/**
 * Machined laser line projector diode module placed at the laser's optical origin
 * (OpenCV-style +Z emission direction, housing behind `z = 0`).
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
  const groupRef = useRef<THREE.Group>(null);
  const beamColor = laser.wavelength_nm < 480 ? 0x8b5cf6 : laser.wavelength_nm < 580 ? 0x22c55e : 0xef4444;

  useEffect(() => {
    if (groupRef.current) onViewLayer(groupRef.current);
  }, [active]);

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
      {/* Anodized laser diode barrel behind the aperture */}
      <mesh position={[0, 0, -0.017]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[0.0075, 0.0075, 0.028, 18]} />
        <meshStandardMaterial color={active ? 0x3b4252 : 0x1f2328} metalness={0.62} roughness={0.36} />
      </mesh>
      {/* Brass / gold focus collimator collar */}
      <mesh position={[0, 0, -0.002]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[0.0082, 0.0082, 0.005, 18]} />
        <meshStandardMaterial color={active ? 0xf59e0b : 0xd97706} metalness={0.55} roughness={0.32} />
      </mesh>
      {/* Glowing emitter aperture */}
      <mesh position={[0, 0, 0.0008]}>
        <circleGeometry args={[0.0045, 16]} />
        <meshStandardMaterial color={beamColor} emissive={beamColor} emissiveIntensity={1.6} />
      </mesh>
    </group>
  );
}

const NO_LASERS: readonly LaserSpec[] = [];

/**
 * Machined aluminum ring / spider plate connecting cameras and lasers attached directly to a `rig` frame.
 * Rendered in the `rig` frame.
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
  const children = useMemo(() => cameras.filter((c) => c.parent === rig.id), [cameras, rig.id]);
  const laserChildren = useMemo(() => lasers.filter((l) => l.parent === rig.id), [lasers, rig.id]);

  const ringStats = useMemo(() => {
    if (children.length < 2) return null;
    const camPts = children.map((c) => new THREE.Vector3(...c.parent_se3_self.translation));
    const laserPts = laserChildren.map((l) => new THREE.Vector3(...l.parent_se3_self.translation));
    const meanZ = camPts.reduce((s, p) => s + p.z, 0) / camPts.length;
    const radii = camPts.map((p) => Math.hypot(p.x, p.y));
    const maxR = Math.max(...radii);
    if (maxR < 0.015) return null;
    const innerR = Math.max(0.012, maxR - 0.028);
    const outerR = maxR + 0.016;
    const shape = new THREE.Shape();
    shape.absarc(0, 0, outerR, 0, Math.PI * 2, false);
    const hole = new THREE.Path();
    hole.absarc(0, 0, innerR, 0, Math.PI * 2, true);
    shape.holes.push(hole);
    const plateGeom = new THREE.ExtrudeGeometry(shape, { depth: 0.007, bevelEnabled: false, curveSegments: 32 });
    return { camPts, laserPts, z: meanZ - 0.025, plateGeom };
  }, [children, laserChildren]);

  useEffect(() => () => ringStats?.plateGeom.dispose(), [ringStats]);
  useEffect(() => {
    if (groupRef.current) onViewLayer(groupRef.current);
  }, [ringStats]);

  if (!ringStats) return null;
  return (
    <group ref={groupRef}>
      {/* Solid 7 mm machined brushed-aluminum mounting ring */}
      <mesh position={[0, 0, ringStats.z - 0.0035]} geometry={ringStats.plateGeom} castShadow receiveShadow>
        <meshStandardMaterial color={0x94a3b8} metalness={0.72} roughness={0.32} />
      </mesh>
      {/* Radial spokes to camera mounts */}
      {ringStats.camPts.map((p, i) => {
        const r = Math.hypot(p.x, p.y);
        if (r < 1e-4) return null;
        const angle = Math.atan2(p.y, p.x);
        return (
          <mesh key={children[i]!.id} position={[p.x * 0.5, p.y * 0.5, ringStats.z]} rotation={[0, 0, angle]}>
            <boxGeometry args={[r, 0.012, 0.007]} />
            <meshStandardMaterial color={0x64748b} metalness={0.7} roughness={0.35} />
          </mesh>
        );
      })}
      {/* Radial struts to rig-mounted laser diodes */}
      {ringStats.laserPts.map((p, i) => {
        const r = Math.hypot(p.x, p.y);
        if (r < 1e-4) return null;
        const angle = Math.atan2(p.y, p.x);
        return (
          <mesh key={laserChildren[i]!.id} position={[p.x * 0.5, p.y * 0.5, ringStats.z]} rotation={[0, 0, angle]}>
            <boxGeometry args={[r, 0.007, 0.005]} />
            <meshStandardMaterial color={0x475569} metalness={0.68} roughness={0.38} />
          </mesh>
        );
      })}
    </group>
  );
}
