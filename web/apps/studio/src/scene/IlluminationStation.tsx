import type { LightSpec } from "@etendue/wasm";
import { GIZMO_LAYER, PHYSICAL_LAYER, setLayer } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

import { faceRadiance, ringProfile } from "../lighting/diffuser";
import { stationRadiance, tint } from "../lighting/emitters";
import { exposureOf, stationScale, useLighting } from "../lighting/store";

const SEGMENTS = 72;
const N_SECTORS = 16;
const BOLT_ANGLES = Array.from({ length: 8 }, (_, i) => (2 * Math.PI * i) / 8);

function buildLatheSector(
  inner: number,
  outer: number,
  rise: number,
  wall: number,
  a0: number,
  a1: number,
): THREE.BufferGeometry {
  const rings = 10;
  const arcSteps = 5;
  const pts: [number, number][] = [];
  for (let k = 0; k <= rings; k++) {
    const u = k / rings;
    pts.push([inner + (outer - inner) * u, rise * u * u]);
  }
  if (wall > 0) pts.push([outer, rise + wall]);

  const positions: number[] = [];
  const indices: number[] = [];
  const cols = arcSteps + 1;
  for (const [r, z] of pts) {
    for (let i = 0; i <= arcSteps; i++) {
      const a = a0 + ((a1 - a0) * i) / arcSteps;
      positions.push(r * Math.cos(a), r * Math.sin(a), z);
    }
  }
  for (let row = 0; row < pts.length - 1; row++) {
    const b0 = row * cols;
    const b1 = (row + 1) * cols;
    for (let i = 0; i < arcSteps; i++) {
      indices.push(b0 + i, b1 + i, b1 + i + 1, b0 + i, b1 + i + 1, b0 + i + 1);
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
  physical,
}: {
  shape: Extract<LightSpec["shape"], { type: "indirect_annular" }>;
  powerW: number;
  active: boolean;
  onSelect?: (() => void) | undefined;
  physical: Physical | null;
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

  const weights = useMemo(() => {
    const list = rawWeights && rawWeights.length > 0 ? rawWeights : Array.from({ length: N_SECTORS }, () => 1);
    const max = Math.max(...list, 1e-6);
    return list.map((w) => w / max);
  }, [rawWeights]);

  const sectorCount = weights.length;
  const bowlGeoms = useMemo(
    () =>
      Array.from({ length: sectorCount }, (_, i) =>
        buildLatheSector(rIn, rOut, rise, wall, (2 * Math.PI * i) / sectorCount, (2 * Math.PI * (i + 1)) / sectorCount),
      ),
    [rIn, rOut, rise, wall, sectorCount],
  );
  useEffect(() => () => bowlGeoms.forEach((g) => g.dispose()), [bowlGeoms]);

  const sectorGeoms = useMemo(() => {
    const rLedIn = Math.min(rIn + 0.006, 0.5 * (rIn + rOut));
    const rLedOut = Math.min(rIn + 0.024, 0.5 * (rIn + rOut));
    const zLed = Math.max(0.012, Math.min(baffle * 0.45, 0.026));
    return Array.from({ length: sectorCount }, (_, i) =>
      buildSectorArcGeometry(
        rLedIn,
        rLedOut,
        zLed,
        (2 * Math.PI * (i + 0.04)) / sectorCount,
        (2 * Math.PI * (i + 0.96)) / sectorCount,
      ),
    );
  }, [rIn, rOut, baffle, sectorCount]);
  useEffect(() => () => sectorGeoms.forEach((g) => g.dispose()), [sectorGeoms]);

  const haloGeoms = useMemo(() => {
    const rHIn = Math.min(rIn + 0.014, 0.42 * rIn + 0.58 * rOut);
    const rHOut = Math.max(rOut - 0.01, 0.25 * rIn + 0.75 * rOut);
    const zHalo = rise + wall * 0.65;
    return Array.from({ length: sectorCount }, (_, i) =>
      buildSectorArcGeometry(
        rHIn,
        rHOut,
        zHalo,
        (2 * Math.PI * (i + 0.04)) / sectorCount,
        (2 * Math.PI * (i + 0.96)) / sectorCount,
      ),
    );
  }, [rIn, rOut, rise, wall, sectorCount]);
  useEffect(() => () => haloGeoms.forEach((g) => g.dispose()), [haloGeoms]);

  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, physical ? PHYSICAL_LAYER : GIZMO_LAYER);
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
  const tone = Math.round(220 + 35 * albedo);
  const ptfeColor = `rgb(${tone}, ${tone}, ${Math.min(255, tone + 6)})`;
  const housingH = Math.max(0.02, rise + wall);
  const outerShellR = rOut + 0.01;
  const flangeR = rOut + 0.024;
  const boltRingR = rOut + 0.016;

  return (
    <group ref={groupRef} {...picking}>
      {/* Per-sector concave PTFE reflector bowl: active sectors glow violet-indigo in Shot A/B */}
      {bowlGeoms.map((g, i) => {
        const w = weights[i] ?? 0;
        const on = lit && w > 0;
        if (physical) {
          // The bowl glows at its sector's radiance (what the reflector sends back).
          return (
            <mesh key={g.uuid} geometry={g}>
              <meshStandardMaterial
                color={ptfeColor}
                roughness={0.9}
                metalness={0}
                emissive={physical.color}
                emissiveIntensity={physical.radiance[i] ?? 0}
                side={THREE.DoubleSide}
              />
            </mesh>
          );
        }
        return (
          <mesh key={g.uuid} geometry={g} castShadow receiveShadow>
            <meshStandardMaterial
              color={on ? 0xf5f3ff : ptfeColor}
              roughness={0.84}
              metalness={0.02}
              emissive={on ? 0x7c3aed : lit ? 0x2e2352 : 0x000000}
              emissiveIntensity={on ? 0.14 + 0.65 * w : lit ? 0.03 : 0}
              side={THREE.DoubleSide}
            />
          </mesh>
        );
      })}
      {/* Machined brushed-aluminum outer cylindrical chassis */}
      <mesh position={[0, 0, housingH / 2]} rotation={[Math.PI / 2, 0, 0]} castShadow receiveShadow>
        <cylinderGeometry args={[outerShellR, outerShellR, housingH, SEGMENTS, 1, true]} />
        <meshStandardMaterial
          color={active ? 0x94a3b8 : 0x7c8594}
          metalness={0.72}
          roughness={0.34}
          side={THREE.DoubleSide}
        />
      </mesh>
      {/* Top chamfered brushed-aluminum bezel rim */}
      <mesh position={[0, 0, housingH]}>
        <ringGeometry args={[rOut - 0.001, outerShellR + 0.003, SEGMENTS]} />
        <meshStandardMaterial
          color={active ? 0xe2e8f0 : 0xb8c0cc}
          metalness={0.78}
          roughness={0.26}
          side={THREE.DoubleSide}
        />
      </mesh>
      {/* Bottom table-mounting flange collar + 8 hex socket screws */}
      <mesh position={[0, 0, -0.004]} receiveShadow>
        <ringGeometry args={[Math.max(0.01, rIn * 0.9), flangeR, SEGMENTS]} />
        <meshStandardMaterial color={0x475569} metalness={0.65} roughness={0.38} side={THREE.DoubleSide} />
      </mesh>
      <mesh position={[0, 0, -0.004]} rotation={[Math.PI / 2, 0, 0]} castShadow>
        <cylinderGeometry args={[flangeR, flangeR, 0.008, SEGMENTS, 1, true]} />
        <meshStandardMaterial color={0x475569} metalness={0.65} roughness={0.38} side={THREE.DoubleSide} />
      </mesh>
      {BOLT_ANGLES.map((a) => (
        <mesh
          key={`bolt-${a}`}
          position={[boltRingR * Math.cos(a), boltRingR * Math.sin(a), 0.0015]}
          rotation={[Math.PI / 2, 0, 0]}
        >
          <cylinderGeometry args={[0.0045, 0.0045, 0.004, 6]} />
          <meshStandardMaterial color={0xcbd5e1} metalness={0.82} roughness={0.28} />
        </mesh>
      ))}
      {/* Inner matte optical-black glare-baffle collar */}
      {baffle > 0 && (
        <>
          <mesh position={[0, 0, baffle / 2]} rotation={[Math.PI / 2, 0, 0]}>
            <cylinderGeometry args={[rIn, rIn, baffle, SEGMENTS, 1, true]} />
            <meshStandardMaterial color={0x111317} roughness={0.96} metalness={0.04} side={THREE.DoubleSide} />
          </mesh>
          <mesh position={[0, 0, baffle]}>
            <ringGeometry args={[rIn - 0.004, rIn + 0.002, SEGMENTS]} />
            <meshStandardMaterial color={0x0b0d10} roughness={0.96} metalness={0.05} side={THREE.DoubleSide} />
          </mesh>
        </>
      )}
      {/* 16-sector 405 nm recessed LED segments (behind the baffle: no camera sees them) */}
      {!physical &&
        sectorGeoms.map((g, i) => {
          const w = weights[i] ?? 0;
          const on = lit && w > 0;
          return (
            <mesh key={g.uuid} geometry={g}>
              <meshStandardMaterial
                color={on ? 0xddd6fe : 0x1e1b2e}
                emissive={on ? 0x8b5cf6 : 0x000000}
                emissiveIntensity={on ? 2.4 * w : 0}
                side={THREE.DoubleSide}
              />
            </mesh>
          );
        })}
      {/* Soft 405 nm bounce-light halo over active sectors */}
      {lit &&
        !physical &&
        haloGeoms.map((g, i) => {
          const w = weights[i] ?? 0;
          if (w <= 0) return null;
          return (
            <mesh key={`halo-${g.uuid}`} geometry={g}>
              <meshBasicMaterial
                color={0xa78bfa}
                transparent
                opacity={0.14 * w}
                depthWrite={false}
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
  physical,
}: {
  inner: number;
  outer: number;
  powerW: number;
  active: boolean;
  onSelect?: (() => void) | undefined;
  physical: Physical | null;
}) {
  const groupRef = useRef<THREE.Group>(null);
  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, physical ? PHYSICAL_LAYER : GIZMO_LAYER);
  });
  const face = useMemo(
    () => (physical ? physical.color.clone().multiplyScalar(physical.radiance[0] ?? 0) : null),
    [physical],
  );
  const faceGeometry = useMemo(() => diffuserRing(Math.max(0.001, inner), outer), [inner, outer]);
  useEffect(() => () => faceGeometry.dispose(), [faceGeometry]);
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
      {/* Frosted diffuser face: with physical light, at the table's radiance */}
      <mesh position={[0, 0, 0.001]} geometry={faceGeometry}>
        {face ? (
          <meshBasicMaterial color={face} vertexColors side={THREE.DoubleSide} />
        ) : (
          <meshStandardMaterial
            color={0xeef2ff}
            emissive={lit ? 0xa78bfa : 0x000000}
            emissiveIntensity={lit ? 0.85 : 0}
            roughness={0.5}
            side={THREE.DoubleSide}
          />
        )}
      </mesh>
      {/* Brushed-aluminum bezel ring */}
      <mesh position={[0, 0, -0.008]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[outer + 0.009, outer + 0.009, 0.016, SEGMENTS, 1, true]} />
        <meshStandardMaterial
          color={active ? 0x94a3b8 : 0x7c8594}
          metalness={0.72}
          roughness={0.34}
          side={THREE.DoubleSide}
        />
      </mesh>
    </group>
  );
}

/**
 * An emissive drawing of the light's own surface, in its tint: its radiance (`stationRadiance`)
 * scaled as the station is (`stationScale`) and drawn on the face's shoulder (`faceRadiance`).
 */
interface Physical {
  color: THREE.Color;
  radiance: number[];
}

/** A flat ring whose vertex colours fall off toward both edges as a diffuser's face does (`ringProfile`). */
function diffuserRing(inner: number, outer: number): THREE.BufferGeometry {
  const g = new THREE.RingGeometry(inner, outer, SEGMENTS, 12);
  const pos = g.getAttribute("position");
  const colors = new Float32Array(pos.count * 3);
  for (let i = 0; i < pos.count; i++) {
    const r = Math.hypot(pos.getX(i), pos.getY(i));
    const v = ringProfile((r - inner) / Math.max(outer - inner, 1e-9));
    colors.set([v, v, v], 3 * i);
  }
  g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  return g;
}

/**
 * Physical 3D rendering of `annulus` and `indirect_annular` calibration illumination stations.
 * With `physical` light the emitting surface glows by the light's radiance — brighter with more
 * power, dimmer spread over more area, rolled off below white (`lighting/diffuser.ts`) — and the
 * station is on the physical layer, so a camera that sees it sees it lit; otherwise it is a decor
 * drawing for the 3-D view only.
 */
export function IlluminationStation({
  light,
  active,
  onSelect,
  physical = false,
}: {
  light: LightSpec;
  active: boolean;
  onSelect?: (() => void) | undefined;
  physical?: boolean;
}) {
  const state = useLighting();
  const exposure = exposureOf(state);
  const scale = stationScale(state);
  const glow = useMemo<Physical | null>(
    () =>
      physical
        ? {
            color: new THREE.Color(...tint(light.color)),
            radiance: stationRadiance(light).map((l) => faceRadiance(l * scale, exposure)),
          }
        : null,
    [physical, light, exposure, scale],
  );
  if (light.shape.type === "indirect_annular") {
    return (
      <IndirectAnnularMesh
        shape={light.shape}
        powerW={light.power_w}
        active={active}
        onSelect={onSelect}
        physical={glow}
      />
    );
  }
  if (light.shape.type === "annulus") {
    return (
      <FlatAnnulusStationMesh
        inner={light.shape.inner_radius_m}
        outer={light.shape.outer_radius_m}
        powerW={light.power_w}
        active={active}
        onSelect={onSelect}
        physical={glow}
      />
    );
  }
  return null;
}
