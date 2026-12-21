import type { LightSpec } from "@etendue/wasm";
import { PHYSICAL_LAYER, setLayer } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { type RefObject, useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

import { type Taper, faceRadiance, ringProfile, taperAt, taperedArea } from "../lighting/diffuser";
import { stationRadiance, tint } from "../lighting/emitters";
import { onPreviewScale, scaleEmission } from "../lighting/previewScale";
import { targetExposure, useLighting } from "../lighting/store";
import { viewExposure } from "../lighting/viewExposure";
import { dressForView, dressGeometry, undress, undressGeometry } from "../lighting/viewFinish";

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

/** One sector of an indirect station's bowl, glowing at its radiance (the view's level in the view). */
function BowlSector({
  geometry,
  color,
  physical,
  sector,
}: {
  geometry: THREE.BufferGeometry;
  color: string;
  physical: Physical;
  sector: number;
}) {
  const ref = useRef<THREE.Mesh>(null);
  useViewLevel(
    ref,
    (own) => {
      const m = own.clone() as THREE.MeshStandardMaterial;
      m.emissiveIntensity = physical.view[sector] ?? 0;
      return m;
    },
    [physical, sector],
  );
  return (
    <mesh ref={ref} geometry={geometry}>
      <meshStandardMaterial
        color={color}
        roughness={0.9}
        metalness={0}
        emissive={physical.color}
        emissiveIntensity={physical.radiance[sector] ?? 0}
        side={THREE.DoubleSide}
      />
    </mesh>
  );
}

function IndirectAnnularMesh({
  shape,
  active,
  onSelect,
  physical,
}: {
  shape: Extract<LightSpec["shape"], { type: "indirect_annular" }>;
  active: boolean;
  onSelect?: (() => void) | undefined;
  physical: Physical;
}) {
  const groupRef = useRef<THREE.Group>(null);
  useStationGroup(groupRef);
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

  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};

  const tone = Math.round(220 + 35 * albedo);
  const ptfeColor = `rgb(${tone}, ${tone}, ${Math.min(255, tone + 6)})`;
  const housingH = Math.max(0.02, rise + wall);
  const outerShellR = rOut + 0.01;
  const flangeR = rOut + 0.024;
  const boltRingR = rOut + 0.016;

  return (
    <group ref={groupRef} {...picking}>
      {/* Per-sector concave PTFE reflector bowl: active sectors glow violet-indigo in Shot A/B */}
      {bowlGeoms.map((g, i) => (
        // The bowl glows at its sector's radiance (what the reflector sends back).
        <BowlSector key={g.uuid} geometry={g} color={ptfeColor} physical={physical} sector={i} />
      ))}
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
    </group>
  );
}

function FlatAnnulusStationMesh({
  inner,
  outer,
  taper,
  viewPeak,
  active,
  onSelect,
  physical,
}: {
  inner: number;
  outer: number;
  /** Its soft edges: the view draws the face's radiance profile across them. */
  taper: Taper | null;
  /** The view's level of its peak radiance (with soft edges, above the mean). */
  viewPeak: number;
  active: boolean;
  onSelect?: (() => void) | undefined;
  physical: Physical;
}) {
  const groupRef = useRef<THREE.Group>(null);
  useStationGroup(groupRef);
  const face = useMemo(() => physical.color.clone().multiplyScalar(physical.radiance[0] ?? 0), [physical]);
  const faceRef = useRef<THREE.Mesh>(null);
  useViewLevel(
    faceRef,
    (own) => {
      const m = own.clone() as THREE.MeshBasicMaterial;
      m.color.copy(physical.color).multiplyScalar(taper ? viewPeak : (physical.view[0] ?? 0));
      return m;
    },
    [physical, taper, viewPeak],
  );
  const faceGeometry = useMemo(() => diffuserRing(Math.max(0.001, inner), outer), [inner, outer]);
  useEffect(() => () => faceGeometry.dispose(), [faceGeometry]);
  // With soft edges the view draws the face's own profile, ramps and all (the previews keep theirs).
  useEffect(() => {
    const mesh = faceRef.current;
    if (!mesh || !taper) return;
    const profiled = taperedRing(Math.max(0.001, inner), outer, taper);
    dressGeometry(mesh, profiled);
    return () => {
      undressGeometry(mesh);
      profiled.dispose();
    };
  }, [inner, outer, taper]);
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
      {/* Frosted diffuser face, at the table's radiance */}
      <mesh ref={faceRef} position={[0, 0, 0.001]} geometry={faceGeometry}>
        <meshBasicMaterial color={face} vertexColors side={THREE.DoubleSide} />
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
 * drawn on the face's shoulder (`faceRadiance`) under the shared exposure the camera previews
 * take (`radiance`), and under the 3-D view's own (`view`, `lighting/viewExposure.ts`), which the
 * view draws it with (`lighting/viewFinish.ts`).
 */
interface Physical {
  color: THREE.Color;
  radiance: number[];
  view: number[];
}

/**
 * Draw the mesh at `ref` in the view with `make(physical)` (a copy of its material at the view's
 * level); the camera previews keep its own. Made again when `deps` change.
 */
function useViewLevel(
  ref: RefObject<THREE.Mesh | null>,
  make: (own: THREE.Material) => THREE.Material,
  deps: unknown[],
) {
  useEffect(() => {
    const mesh = ref.current;
    if (!mesh) return;
    const view = make(mesh.material as THREE.Material);
    dressForView(mesh, view);
    return () => {
      undress(mesh);
      view.dispose();
    };
    // `make` reads only what `deps` names.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ref, ...deps]);
}

/**
 * Put a station's drawing on the physical layer, so a camera that sees it sees it lit, and dim
 * its glow in a laser frame's previews (`lighting/previewScale.ts`; at that fraction the face is
 * far below black, so its shoulder is left linear).
 */
function useStationGroup(ref: RefObject<THREE.Group | null>): void {
  useEffect(() => {
    if (ref.current) setLayer(ref.current, PHYSICAL_LAYER);
  });
  useEffect(() => onPreviewScale((scale) => (ref.current ? scaleEmission(ref.current, scale) : () => {})), [ref]);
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
 * The 3-D drawing of `annulus` and `indirect_annular` calibration illumination stations. The
 * emitting surface glows by the light's radiance — brighter with more power, dimmer spread over
 * more area, rolled off below white (`lighting/diffuser.ts`) — and the station is on the physical
 * layer, so a camera that sees it sees it lit.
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
  const state = useLighting();
  const exposure = targetExposure(state);
  const view = viewExposure(state);
  const glow = useMemo<Physical>(() => {
    const radiance = stationRadiance(light);
    return {
      color: new THREE.Color(...tint(light.color)),
      radiance: radiance.map((l) => faceRadiance(l, exposure)),
      view: radiance.map((l) => faceRadiance(l, view)),
    };
  }, [light, exposure, view]);
  if (light.shape.type === "indirect_annular") {
    return <IndirectAnnularMesh shape={light.shape} active={active} onSelect={onSelect} physical={glow} />;
  }
  if (light.shape.type === "annulus") {
    const { inner_radius_m: inner, outer_radius_m: outer } = light.shape;
    const taper = light.shape.edge_taper ?? null;
    const peak = taper ? Math.max(0, light.power_w) / (Math.PI * taperedArea(inner, outer, taper)) : 0;
    return (
      <FlatAnnulusStationMesh
        inner={inner}
        outer={outer}
        taper={taper}
        viewPeak={faceRadiance(peak, view)}
        active={active}
        onSelect={onSelect}
        physical={glow}
      />
    );
  }
  return null;
}

/** A flat ring whose vertex colours follow an annulus's radiance across its soft edges (`taperAt`). */
function taperedRing(inner: number, outer: number, taper: Taper): THREE.BufferGeometry {
  const g = new THREE.RingGeometry(inner, outer, SEGMENTS, 48);
  const pos = g.getAttribute("position");
  const colors = new Float32Array(pos.count * 3);
  for (let i = 0; i < pos.count; i++) {
    const v = taperAt(Math.hypot(pos.getX(i), pos.getY(i)), inner, outer, taper);
    colors.set([v, v, v], 3 * i);
  }
  g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  return g;
}
