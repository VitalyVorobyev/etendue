import type { LightSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

const SEGMENTS = 72;
const N_SECTORS = 16;

function buildLatheProfile(inner: number, outer: number, rise: number, wall: number): THREE.BufferGeometry {
  const rings = 10;
  const pts: [number, number][] = [];
  for (let k = 0; k <= rings; k++) {
    const u = k / rings;
    pts.push([inner + (outer - inner) * u, rise * u * u]);
  }
  if (wall > 0) pts.push([outer, rise + wall]);

  const positions: number[] = [];
  const indices: number[] = [];
  for (const [r, z] of pts) {
    for (let i = 0; i < SEGMENTS; i++) {
      const a = (2 * Math.PI * i) / SEGMENTS;
      positions.push(r * Math.cos(a), r * Math.sin(a), z);
    }
  }
  for (let row = 0; row < pts.length - 1; row++) {
    const b0 = row * SEGMENTS;
    const b1 = (row + 1) * SEGMENTS;
    for (let i = 0; i < SEGMENTS; i++) {
      const ni = (i + 1) % SEGMENTS;
      indices.push(b0 + i, b1 + i, b1 + ni, b0 + i, b1 + ni, b0 + ni);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  g.setIndex(indices);
  g.computeVertexNormals();
  return g;
}

function buildSectorArcGeometry(
  rInner: number,
  rOuter: number,
  z: number,
  a0: number,
  a1: number,
): THREE.BufferGeometry {
  const steps = 4;
  const pos: number[] = [];
  const idx: number[] = [];
  for (let j = 0; j <= steps; j++) {
    const a = a0 + ((a1 - a0) * j) / steps;
    const ca = Math.cos(a);
    const sa = Math.sin(a);
    pos.push(rInner * ca, rInner * sa, z, rOuter * ca, rOuter * sa, z);
  }
  for (let j = 0; j < steps; j++) {
    const k = 2 * j;
    idx.push(k, k + 2, k + 3, k, k + 3, k + 1);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(idx);
  g.computeVertexNormals();
  return g;
}

function IndirectAnnularMesh({
  shape,
  powerW,
  active,
  onSelect,
}: {
  shape: Extract<LightSpec["shape"], { type: "indirect_annular" }>;
  powerW: number;
  active: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const groupRef = useRef<THREE.Group>(null);
  const {
    inner_radius_m: rIn,
    outer_radius_m: rOut,
    bowl_rise_m: rise,
    side_wall_height_m: wall,
    baffle_height_m: baffle,
    reflector_albedo: albedo,
    sector_weights: rawWeights,
  } = shape;

  const bowlGeom = useMemo(() => buildLatheProfile(rIn, rOut, rise, wall), [rIn, rOut, rise, wall]);
  useEffect(() => () => bowlGeom.dispose(), [bowlGeom]);

  const weights = useMemo(() => {
    const list = rawWeights && rawWeights.length > 0 ? rawWeights : Array.from({ length: N_SECTORS }, () => 1);
    const max = Math.max(...list, 1e-6);
    return list.map((w) => w / max);
  }, [rawWeights]);

  const sectorGeoms = useMemo(() => {
    const rLedIn = Math.min(rIn + 0.006, 0.5 * (rIn + rOut));
    const rLedOut = Math.min(rIn + 0.022, 0.5 * (rIn + rOut));
    const zLed = Math.max(0.012, Math.min(baffle * 0.45, 0.026));
    const n = weights.length;
    return weights.map((_, i) =>
      buildSectorArcGeometry(rLedIn, rLedOut, zLed, (2 * Math.PI * i) / n, (2 * Math.PI * (i + 1)) / n),
    );
  }, [rIn, rOut, baffle, weights]);
  useEffect(() => () => sectorGeoms.forEach((g) => g.dispose()), [sectorGeoms]);

  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, GIZMO_LAYER);
  });

  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};

  const lit = powerW > 0;
  const tone = Math.round(215 + 40 * albedo);
  const ptfeColor = `rgb(${tone}, ${tone}, ${Math.min(255, tone + 6)})`;

  return (
    <group ref={groupRef} {...picking}>
      {/* Matte PTFE diffuse reflector bowl + outer side wall */}
      <mesh geometry={bowlGeom} castShadow receiveShadow>
        <meshStandardMaterial
          color={ptfeColor}
          roughness={0.86}
          metalness={0.02}
          emissive={lit ? 0x6d28d9 : 0x000000}
          emissiveIntensity={lit ? 0.16 : 0}
          side={THREE.DoubleSide}
        />
      </mesh>
      {/* Outer anodized housing cylinder */}
      <mesh position={[0, 0, (rise + wall) / 2]} rotation={[Math.PI / 2, 0, 0]} castShadow>
        <cylinderGeometry args={[rOut + 0.008, rOut + 0.008, Math.max(0.02, rise + wall), SEGMENTS, 1, true]} />
        <meshStandardMaterial
          color={active ? 0x475569 : 0x26292e}
          metalness={0.6}
          roughness={0.42}
          side={THREE.DoubleSide}
        />
      </mesh>
      {/* Inner matte-black baffle collar */}
      {baffle > 0 && (
        <mesh position={[0, 0, baffle / 2]} rotation={[Math.PI / 2, 0, 0]}>
          <cylinderGeometry args={[rIn, rIn, baffle, SEGMENTS, 1, true]} />
          <meshStandardMaterial color={0x111317} roughness={0.95} metalness={0.05} side={THREE.DoubleSide} />
        </mesh>
      )}
      {/* 16-sector 405 nm recessed LED segments */}
      {sectorGeoms.map((g, i) => {
        const w = weights[i] ?? 0;
        const on = lit && w > 0;
        return (
          <mesh key={g.uuid} geometry={g}>
            <meshStandardMaterial
              color={on ? 0xc4b5fd : 0x1e1b2e}
              emissive={on ? 0x8b5cf6 : 0x000000}
              emissiveIntensity={on ? 1.8 * w : 0}
              side={THREE.DoubleSide}
            />
          </mesh>
        );
      })}
    </group>
  );
}

function FlatAnnulusStationMesh({
  inner,
  outer,
  powerW,
  active,
  onSelect,
}: {
  inner: number;
  outer: number;
  powerW: number;
  active: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const groupRef = useRef<THREE.Group>(null);
  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, GIZMO_LAYER);
  });
  const lit = powerW > 0;
  return (
    <group
      ref={groupRef}
      {...(onSelect
        ? {
            onClick: (e: ThreeEvent<MouseEvent>) => {
              e.stopPropagation();
              onSelect();
            },
          }
        : {})}
    >
      {/* Frosted diffuser face */}
      <mesh position={[0, 0, 0.001]}>
        <ringGeometry args={[Math.max(0.001, inner), outer, SEGMENTS]} />
        <meshStandardMaterial
          color={0xeef2ff}
          emissive={lit ? 0xa78bfa : 0x000000}
          emissiveIntensity={lit ? 0.85 : 0}
          roughness={0.5}
          side={THREE.DoubleSide}
        />
      </mesh>
      {/* Anodized bezel ring */}
      <mesh position={[0, 0, -0.008]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[outer + 0.008, outer + 0.008, 0.016, SEGMENTS, 1, true]} />
        <meshStandardMaterial
          color={active ? 0x475569 : 0x26292e}
          metalness={0.65}
          roughness={0.38}
          side={THREE.DoubleSide}
        />
      </mesh>
    </group>
  );
}

/**
 * Physical 3D rendering of `annulus` and `indirect_annular` calibration illumination stations.
 */
export function IlluminationStation({
  light,
  active,
  onSelect,
}: {
  light: LightSpec;
  active: boolean;
  onSelect?: (() => void) | undefined;
}) {
  if (light.shape.type === "indirect_annular") {
    return <IndirectAnnularMesh shape={light.shape} powerW={light.power_w} active={active} onSelect={onSelect} />;
  }
  if (light.shape.type === "annulus") {
    return (
      <FlatAnnulusStationMesh
        inner={light.shape.inner_radius_m}
        outer={light.shape.outer_radius_m}
        powerW={light.power_w}
        active={active}
        onSelect={onSelect}
      />
    );
  }
  return null;
}
