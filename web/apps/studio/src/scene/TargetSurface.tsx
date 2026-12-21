import type { EtendueScene, TargetSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer, setShadowFlags } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import {
  BufferAttribute,
  BufferGeometry,
  DoubleSide,
  type Group,
  MeshPhysicalMaterial,
  Quaternion,
  Vector3,
} from "three";

import { type FlatMesh, usePrintedMesh } from "../kernel/printMesh";
import { targetOptics } from "../lighting/material";
import { type EinkDeviceSpec, deviceSpec } from "./einkDevices";
import { type Flange } from "./readerGeometry";
import { ReaderDevice } from "./ReaderDevice";

interface PlanarBounds {
  cx: number;
  cy: number;
  w: number;
  h: number;
}

/**
 * Where the link a target hangs on (a robot's flange: a parent `robot/link`) is in the target's
 * frame; `null` for a target that is not on a robot.
 */
export function flangeInTarget(target: TargetSpec): Flange | null {
  if (!target.parent.includes("/")) return null;
  const { rotation, translation } = target.parent_se3_self;
  // −Rᵀ·t: the parent's origin seen from the target.
  const p = new Vector3(...translation).applyQuaternion(new Quaternion(...rotation).invert()).negate();
  return [p.x, p.y, p.z];
}

/**
 * What the target is housed in (`TargetSpec.housing`): an e-paper reader's body round its display
 * at the pattern (`ReaderDevice.tsx`), or a machined plate. A drawing for the 3-D view, on
 * `GIZMO_LAYER`: camera previews show the pattern alone. A cover is not drawn as a sheet: the
 * pattern's material carries its reflection (`lighting/material.ts`).
 */
function TargetHardware({
  bounds,
  target,
  white,
  onSelect,
}: {
  bounds: PlanarBounds;
  target: TargetSpec;
  white: number;
  onSelect?: (() => void) | undefined;
}) {
  const dev = deviceSpec(target.housing);
  const flange = useMemo(() => flangeInTarget(target), [target]);
  if (dev.id !== "plate") {
    return <ReaderDevice dev={dev} pattern={bounds} flange={flange} white={white} onSelect={onSelect} />;
  }
  return <PlateHousing bounds={bounds} dev={dev} onSelect={onSelect} />;
}

/** A machined calibration plate round the pattern, with a mounting boss behind it. */
function PlateHousing({
  bounds,
  dev,
  onSelect,
}: {
  bounds: PlanarBounds;
  dev: EinkDeviceSpec;
  onSelect?: (() => void) | undefined;
}) {
  const hwRef = useRef<Group>(null);
  useEffect(() => {
    if (!hwRef.current) return;
    setLayer(hwRef.current, GIZMO_LAYER);
    setShadowFlags([hwRef.current], { cast: true, receive: true });
  });
  const frameThick = dev.bodyThicknessMm / 1000;
  const outerW = bounds.w + 0.012;
  const outerH = bounds.h + 0.012;
  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};
  const trim = <meshStandardMaterial color={dev.bezelColor} metalness={0.75} roughness={0.4} />;
  return (
    <group ref={hwRef} {...picking}>
      {/* The plate behind the z = 0 print plane */}
      <mesh position={[bounds.cx, bounds.cy, -frameThick / 2 - 0.0005]}>
        <boxGeometry args={[outerW, outerH, frameThick]} />
        <meshStandardMaterial color={dev.bodyColor} metalness={0.55} roughness={0.42} />
      </mesh>
      {/* Trim strips round the pattern */}
      <mesh position={[bounds.cx, bounds.cy + outerH / 2 - 0.003, -0.0006]}>
        <boxGeometry args={[outerW + 0.002, 0.006, 0.003]} />
        {trim}
      </mesh>
      <mesh position={[bounds.cx, bounds.cy - outerH / 2 + 0.003, -0.0006]}>
        <boxGeometry args={[outerW + 0.002, 0.006, 0.003]} />
        {trim}
      </mesh>
      <mesh position={[bounds.cx - outerW / 2 + 0.003, bounds.cy, -0.0006]}>
        <boxGeometry args={[0.006, outerH - 0.01, 0.003]} />
        {trim}
      </mesh>
      <mesh position={[bounds.cx + outerW / 2 - 0.003, bounds.cy, -0.0006]}>
        <boxGeometry args={[0.006, outerH - 0.01, 0.003]} />
        {trim}
      </mesh>
      {/* A mounting boss on the rear (−Z) face */}
      <mesh position={[bounds.cx, bounds.cy, -frameThick - 0.0065]} rotation={[Math.PI / 2, 0, 0]}>
        <cylinderGeometry args={[0.028, 0.033, 0.012, 24]} />
        <meshStandardMaterial color={0x64748b} metalness={0.74} roughness={0.32} />
      </mesh>
    </group>
  );
}

/** The mesh's triangles, unindexed so each carries its own colour: `white` or `black` reflectance. */
function buildGeometry(mesh: FlatMesh, white: number, black: number) {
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
    // Vertex colours are linear: the reflectances as they are.
    const c = mesh.dark[Math.floor(i / 3)] ? black : white;
    colors.set([c, c, c], 3 * i);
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
}

/**
 * The surface of a target as the kernel draws it (`EtendueScene.targetMesh`): the pattern
 * calib-targets prints — chessboard, ChArUco markers, PuzzleBoard dots, the PuzzlePole's cylinder
 * — or plain paper; a ring grid as `ringgrid` prints it, codewords included, in the desktop app
 * (`kernel/printMesh.ts`). On the physical layer, so camera previews show it.
 *
 * Lit (`lighting/material.ts`): each triangle diffuses the white or black reflectance of the
 * target's `SurfaceSpec` (paper and ink without one), and a cover or film is a specular
 * interface the cell's lights mirror in, sharp or spread by an anti-glare finish.
 */
export function TargetSurface({
  session,
  target,
  onSelect,
}: {
  session: EtendueScene;
  /** The target (a new object when it is edited). */
  target: TargetSpec;
  onSelect?: (() => void) | undefined;
}) {
  const printed = usePrintedMesh(target);
  const optics = useMemo(() => targetOptics(target.surface), [target.surface]);
  const built = useMemo(() => {
    let mesh: FlatMesh | null = printed;
    if (!mesh) {
      try {
        const kernel: unknown = session.targetMesh(target.id);
        mesh = kernel as FlatMesh;
      } catch {
        return null;
      }
    }
    return buildGeometry(mesh, optics.white, optics.black);
    // `target` changes when the target is edited; the mesh is the kernel's for the session.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session, target, printed, optics]);
  const material = useMemo(
    () =>
      new MeshPhysicalMaterial({
        vertexColors: true,
        side: DoubleSide,
        metalness: 0,
        roughness: optics.roughness,
        ior: optics.ior,
        specularIntensity: optics.specular ? 1 : 0,
      }),
    [optics],
  );
  useEffect(() => () => built?.geometry.dispose(), [built]);
  useEffect(() => () => material.dispose(), [material]);
  if (!built) return null;
  const isPlanar = !(target.geometry.type === "printed" && target.geometry.target.kind === "puzzlepole");
  return (
    <group>
      <mesh
        geometry={built.geometry}
        material={material}
        castShadow
        receiveShadow
        {...(onSelect && {
          onClick: (e: ThreeEvent<MouseEvent>) => {
            e.stopPropagation();
            onSelect();
          },
        })}
      />
      {isPlanar && built.bounds && (
        <TargetHardware bounds={built.bounds} target={target} white={optics.white} onSelect={onSelect} />
      )}
    </group>
  );
}
