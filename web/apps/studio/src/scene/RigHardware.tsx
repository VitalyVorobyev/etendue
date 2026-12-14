import type { CameraSpec, RigSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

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
    if (groupRef.current) setLayer(groupRef.current, GIZMO_LAYER);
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
 * Machined aluminum ring / spider plate connecting cameras attached directly to a `rig` frame.
 * Rendered in the `rig` frame.
 */
export function RigMountPlate({ rig, cameras }: { rig: RigSpec; cameras: readonly CameraSpec[] }) {
  const groupRef = useRef<THREE.Group>(null);
  const children = useMemo(() => cameras.filter((c) => c.parent === rig.id), [cameras, rig.id]);

  const ringStats = useMemo(() => {
    if (children.length < 2) return null;
    const pts = children.map((c) => new THREE.Vector3(...c.parent_se3_self.translation));
    const meanZ = pts.reduce((s, p) => s + p.z, 0) / pts.length;
    const radii = pts.map((p) => Math.hypot(p.x, p.y));
    const maxR = Math.max(...radii);
    if (maxR < 0.015) return null;
    const innerR = Math.max(0.012, maxR - 0.028);
    const outerR = maxR + 0.016;
    return { pts, z: meanZ - 0.022, innerR, outerR };
  }, [children]);

  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, GIZMO_LAYER);
  }, [ringStats]);

  if (!ringStats) return null;
  return (
    <group ref={groupRef}>
      {/* Central anodized mounting ring */}
      <mesh position={[0, 0, ringStats.z]}>
        <ringGeometry args={[ringStats.innerR, ringStats.outerR, 48]} />
        <meshStandardMaterial color={0x94a3b8} metalness={0.72} roughness={0.32} side={THREE.DoubleSide} />
      </mesh>
      {/* Spokes from ring to each camera mount */}
      {ringStats.pts.map((p, i) => {
        const r = Math.hypot(p.x, p.y);
        if (r < 1e-4) return null;
        const angle = Math.atan2(p.y, p.x);
        return (
          <mesh key={children[i]!.id} position={[p.x * 0.5, p.y * 0.5, ringStats.z]} rotation={[0, 0, angle]}>
            <boxGeometry args={[r, 0.012, 0.008]} />
            <meshStandardMaterial color={0x64748b} metalness={0.7} roughness={0.35} />
          </mesh>
        );
      })}
    </group>
  );
}
