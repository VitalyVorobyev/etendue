import type { EtendueScene, TargetSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import {
  BufferAttribute,
  BufferGeometry,
  Color,
  DoubleSide,
  type Group,
  MeshBasicMaterial,
  SRGBColorSpace,
} from "three";

/**
 * Paper and ink, the sRGB colours `@vitavision/three`'s `TargetBoard` prints in (242 and 26 of
 * 255): a physical object, the same in every theme, so not design tokens.
 */
const PAPER = new Color().setRGB(242 / 255, 242 / 255, 242 / 255, SRGBColorSpace);
const INK = new Color().setRGB(26 / 255, 26 / 255, 26 / 255, SRGBColorSpace);

interface PlanarBounds {
  cx: number;
  cy: number;
  w: number;
  h: number;
}

/**
 * Machined E-Ink / calibration target housing (backing plate + mounting flange) and optional
 * translucent cover glass slab, placed on `GIZMO_LAYER` so camera views (`SensorImage`) stay
 * 100% pure optical pattern renders.
 */
function TargetHardware({
  bounds,
  target,
  onSelect,
}: {
  bounds: PlanarBounds;
  target: TargetSpec;
  onSelect?: (() => void) | undefined;
}) {
  const hwRef = useRef<Group>(null);
  const cover = target.surface?.cover ?? null;
  useEffect(() => {
    if (hwRef.current) setLayer(hwRef.current, GIZMO_LAYER);
  });

  const frameThick = 0.008;
  const pad = 0.012;
  const outerW = bounds.w + pad;
  const outerH = bounds.h + pad;
  const glassThick = cover ? Math.max(0.0022, cover.thickness_m) : 0;
  const antiGlare = cover?.finish.type === "anti_glare";
  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};

  return (
    <group ref={hwRef} {...picking}>
      {/* Solid dark-anodized machined target backing housing behind the z = 0 print plane */}
      <mesh position={[bounds.cx, bounds.cy, -frameThick / 2 - 0.0005]} castShadow receiveShadow>
        <boxGeometry args={[outerW, outerH, frameThick]} />
        <meshStandardMaterial color={0x282d35} metalness={0.55} roughness={0.42} />
      </mesh>
      {/* Brushed-aluminum outer bezel rim strips around the 4 edges */}
      <mesh position={[bounds.cx, bounds.cy + outerH / 2 - 0.0025, -0.001]} receiveShadow>
        <boxGeometry args={[outerW + 0.002, 0.005, 0.003]} />
        <meshStandardMaterial color={0x94a3b8} metalness={0.75} roughness={0.3} />
      </mesh>
      <mesh position={[bounds.cx, bounds.cy - outerH / 2 + 0.0025, -0.001]} receiveShadow>
        <boxGeometry args={[outerW + 0.002, 0.005, 0.003]} />
        <meshStandardMaterial color={0x94a3b8} metalness={0.75} roughness={0.3} />
      </mesh>
      <mesh position={[bounds.cx - outerW / 2 + 0.0025, bounds.cy, -0.001]} receiveShadow>
        <boxGeometry args={[0.005, outerH - 0.008, 0.003]} />
        <meshStandardMaterial color={0x94a3b8} metalness={0.75} roughness={0.3} />
      </mesh>
      <mesh position={[bounds.cx + outerW / 2 - 0.0025, bounds.cy, -0.001]} receiveShadow>
        <boxGeometry args={[0.005, outerH - 0.008, 0.003]} />
        <meshStandardMaterial color={0x94a3b8} metalness={0.75} roughness={0.3} />
      </mesh>
      {/* Circular robot wrist mounting boss on the -Z rear face */}
      <mesh position={[bounds.cx, bounds.cy, -frameThick - 0.006]} rotation={[Math.PI / 2, 0, 0]} castShadow>
        <cylinderGeometry args={[0.028, 0.032, 0.011, 24]} />
        <meshStandardMaterial color={0x64748b} metalness={0.72} roughness={0.34} />
      </mesh>
      {/* Translucent protective cover glass sheet in front of the +Z print surface */}
      {cover && (
        <group position={[bounds.cx, bounds.cy, 0.0008 + glassThick / 2]}>
          <mesh>
            <boxGeometry args={[bounds.w + 0.004, bounds.h + 0.004, glassThick]} />
            <meshPhysicalMaterial
              color={antiGlare ? 0xe2e8f0 : 0xdbeafe}
              transparent
              opacity={antiGlare ? 0.28 : 0.17}
              roughness={antiGlare ? 0.34 : 0.06}
              metalness={0.08}
              clearcoat={1.0}
              clearcoatRoughness={0.06}
              depthWrite={false}
            />
          </mesh>
          {/* Subtle glass edge chamfer highlights so the cover sheet reads clearly at grazing angles */}
          <mesh position={[0, (bounds.h + 0.004) / 2, 0]}>
            <boxGeometry args={[bounds.w + 0.005, 0.0014, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[0, -(bounds.h + 0.004) / 2, 0]}>
            <boxGeometry args={[bounds.w + 0.005, 0.0014, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[-(bounds.w + 0.004) / 2, 0, 0]}>
            <boxGeometry args={[0.0014, bounds.h + 0.004, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[(bounds.w + 0.004) / 2, 0, 0]}>
            <boxGeometry args={[0.0014, bounds.h + 0.004, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
        </group>
      )}
    </group>
  );
}

/**
 * The surface of a target as the kernel draws it (`EtendueScene.targetMesh`): the pattern
 * calib-targets prints — chessboard, ChArUco markers, PuzzleBoard dots, the PuzzlePole's cylinder
 * — or plain paper. One mesh with a colour per triangle, unlit like `TargetBoard`, on the
 * physical layer, so camera images (`SensorImage`) show the true pattern.
 */
export function TargetSurface({
  session,
  target,
  studioStyle = true,
  onSelect,
}: {
  session: EtendueScene;
  /** The target (a new object when it is edited). */
  target: TargetSpec;
  studioStyle?: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const built = useMemo(() => {
    let mesh;
    try {
      mesh = session.targetMesh(target.id);
    } catch {
      return null;
    }
    // Unindexed, so each triangle carries its own colour.
    const n = mesh.indices.length;
    const positions = new Float32Array(n * 3);
    const normals = new Float32Array(n * 3);
    const colors = new Float32Array(n * 3);
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (let i = 0; i < n; i++) {
      const v = mesh.indices[i]!;
      const p = mesh.positions.subarray(3 * v, 3 * v + 3);
      positions.set(p, 3 * i);
      normals.set(mesh.normals.subarray(3 * v, 3 * v + 3), 3 * i);
      minX = Math.min(minX, p[0]!);
      maxX = Math.max(maxX, p[0]!);
      minY = Math.min(minY, p[1]!);
      maxY = Math.max(maxY, p[1]!);
      const c = mesh.dark[Math.floor(i / 3)] ? INK : PAPER;
      colors.set([c.r, c.g, c.b], 3 * i);
    }
    const g = new BufferGeometry();
    g.setAttribute("position", new BufferAttribute(positions, 3));
    g.setAttribute("normal", new BufferAttribute(normals, 3));
    g.setAttribute("color", new BufferAttribute(colors, 3));
    g.computeBoundingSphere();
    const bounds: PlanarBounds | null =
      Number.isFinite(minX) && maxX > minX && maxY > minY
        ? { cx: 0.5 * (minX + maxX), cy: 0.5 * (minY + maxY), w: maxX - minX, h: maxY - minY }
        : null;
    return { geometry: g, bounds };
    // `target` changes when the target is edited; the mesh is the kernel's for the session.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session, target]);
  const material = useMemo(() => new MeshBasicMaterial({ vertexColors: true, side: DoubleSide }), []);
  useEffect(() => () => built?.geometry.dispose(), [built]);
  useEffect(() => () => material.dispose(), [material]);
  if (!built) return null;
  const isPlanar = !(target.geometry.type === "printed" && target.geometry.target.kind === "puzzlepole");
  return (
    <group>
      <mesh
        geometry={built.geometry}
        material={material}
        {...(onSelect && {
          onClick: (e: ThreeEvent<MouseEvent>) => {
            e.stopPropagation();
            onSelect();
          },
        })}
      />
      {studioStyle && isPlanar && built.bounds && (
        <TargetHardware bounds={built.bounds} target={target} onSelect={onSelect} />
      )}
    </group>
  );
}
