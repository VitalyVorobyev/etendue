import type { EtendueScene, TargetSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import {
  BufferAttribute,
  BufferGeometry,
  DoubleSide,
  type Group,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
} from "three";

import { type FlatMesh, usePrintedMesh } from "../kernel/printMesh";
import { INK, PAPER, targetOptics } from "../lighting/material";
import { useLighting } from "../lighting/store";
import { deviceSpec } from "./einkDevices";

interface PlanarBounds {
  cx: number;
  cy: number;
  w: number;
  h: number;
}

/**
 * What the target is housed in (`TargetSpec.housing`: a machined plate, or an e-paper reader's
 * body with its display at the pattern) and its cover glass, if it has one. A drawing for the
 * 3-D view, on `GIZMO_LAYER`: camera previews show the pattern alone (and its cover's
 * reflection, which the pattern's material carries).
 */
function TargetHardware({
  bounds,
  target,
  onSelect,
  drawCover,
}: {
  bounds: PlanarBounds;
  target: TargetSpec;
  onSelect?: (() => void) | undefined;
  /** Draw the cover as a glass sheet; with physical light the target's material is its reflection. */
  drawCover: boolean;
}) {
  const hwRef = useRef<Group>(null);
  const cover = target.surface?.cover ?? null;
  const dev = deviceSpec(target.housing);
  const isDevice = dev.id !== "plate";

  useEffect(() => {
    if (hwRef.current) setLayer(hwRef.current, GIZMO_LAYER);
  });

  const frameThick = isDevice ? dev.bodyThicknessMm / 1000 : 0.008;
  const outerW = isDevice ? Math.max(bounds.w + 0.014, dev.bodyWidthMm / 1000) : bounds.w + 0.012;
  const outerH = isDevice ? Math.max(bounds.h + 0.014, dev.bodyHeightMm / 1000) : bounds.h + 0.012;
  const bodyX = isDevice ? bounds.cx - dev.activeOffsetMm[0] / 1000 : bounds.cx;
  const bodyY = isDevice ? bounds.cy - dev.activeOffsetMm[1] / 1000 : bounds.cy;
  const glassW = isDevice ? dev.activeWidthMm / 1000 : bounds.w + 0.004;
  const glassH = isDevice ? dev.activeHeightMm / 1000 : bounds.h + 0.004;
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
      {/* Main device or calibration plate body behind z = 0 print plane */}
      <mesh position={[bodyX, bodyY, -frameThick / 2 - 0.0005]} castShadow receiveShadow>
        <boxGeometry args={[outerW, outerH, frameThick]} />
        <meshStandardMaterial
          color={dev.bodyColor}
          metalness={isDevice ? 0.18 : 0.55}
          roughness={isDevice ? 0.55 : 0.42}
        />
      </mesh>

      {/* Active display / board surround bezel frame */}
      {isDevice ? (
        <mesh position={[bounds.cx, bounds.cy, -0.0008]} receiveShadow>
          <boxGeometry args={[glassW + 0.006, glassH + 0.006, 0.0012]} />
          <meshStandardMaterial color={0xd9dcdf} roughness={0.85} metalness={0.02} />
        </mesh>
      ) : null}

      {/* Top/Bottom/Left/Right outer bezel trim strips around active aperture */}
      <mesh position={[bodyX, bodyY + outerH / 2 - 0.003, -0.0006]} receiveShadow>
        <boxGeometry args={[outerW + 0.002, 0.006, 0.003]} />
        <meshStandardMaterial color={dev.bezelColor} metalness={isDevice ? 0.15 : 0.75} roughness={0.4} />
      </mesh>
      <mesh position={[bodyX, bodyY - outerH / 2 + 0.003, -0.0006]} receiveShadow>
        <boxGeometry args={[outerW + 0.002, 0.006, 0.003]} />
        <meshStandardMaterial color={dev.bezelColor} metalness={isDevice ? 0.15 : 0.75} roughness={0.4} />
      </mesh>
      <mesh position={[bodyX - outerW / 2 + 0.003, bodyY, -0.0006]} receiveShadow>
        <boxGeometry args={[0.006, outerH - 0.01, 0.003]} />
        <meshStandardMaterial color={dev.bezelColor} metalness={isDevice ? 0.15 : 0.75} roughness={0.4} />
      </mesh>
      <mesh position={[bodyX + outerW / 2 - 0.003, bodyY, -0.0006]} receiveShadow>
        <boxGeometry args={[0.006, outerH - 0.01, 0.003]} />
        <meshStandardMaterial color={dev.bezelColor} metalness={isDevice ? 0.15 : 0.75} roughness={0.4} />
      </mesh>

      {/* A reader's page-turn buttons, on its side or its chin */}
      {(dev.buttonLayout === "side_bar" || dev.buttonLayout === "ergo_grip") && (
        <group position={[bodyX + outerW / 2 - 0.009, bodyY, 0.001]}>
          {[-0.036, -0.012, 0.012, 0.036].map((dy) => (
            <mesh key={dy} position={[0, dy, 0]}>
              <boxGeometry args={[0.0055, 0.016, 0.0018]} />
              <meshStandardMaterial color={0x1b1e23} metalness={0.35} roughness={0.45} />
            </mesh>
          ))}
        </group>
      )}
      {dev.buttonLayout === "chin_bar" && (
        <group position={[bodyX, bodyY - outerH / 2 + 0.009, 0.001]}>
          {[-0.027, -0.009, 0.009, 0.027].map((dx) => (
            <mesh key={dx} position={[dx, 0, 0]}>
              <boxGeometry args={[0.013, 0.0045, 0.0018]} />
              <meshStandardMaterial color={0x1b1e23} metalness={0.35} roughness={0.45} />
            </mesh>
          ))}
        </group>
      )}

      {/* A mounting boss on the rear (−Z) face */}
      <mesh position={[bounds.cx, bounds.cy, -frameThick - 0.0065]} rotation={[Math.PI / 2, 0, 0]} castShadow>
        <cylinderGeometry args={[0.028, 0.033, 0.012, 24]} />
        <meshStandardMaterial color={0x64748b} metalness={0.74} roughness={0.32} />
      </mesh>

      {/* Translucent protective cover glass sheet in front of the +Z E-Ink surface */}
      {cover && drawCover && (
        <group position={[bounds.cx, bounds.cy, 0.0008 + glassThick / 2]}>
          <mesh>
            <boxGeometry args={[glassW, glassH, glassThick]} />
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
          <mesh position={[0, glassH / 2, 0]}>
            <boxGeometry args={[glassW + 0.001, 0.0014, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[0, -glassH / 2, 0]}>
            <boxGeometry args={[glassW + 0.001, 0.0014, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[-glassW / 2, 0, 0]}>
            <boxGeometry args={[0.0014, glassH, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
          <mesh position={[glassW / 2, 0, 0]}>
            <boxGeometry args={[0.0014, glassH, glassThick + 0.0004]} />
            <meshBasicMaterial color={0x93c5fd} transparent opacity={0.55} />
          </mesh>
        </group>
      )}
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
 * interface the cell's lights mirror in, sharp or spread by an anti-glare finish. In the
 * schematic style it stays unlit, as `TargetBoard` draws.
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
  const printed = usePrintedMesh(target);
  const { mode } = useLighting();
  const lit = mode !== "schematic";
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
    // Unlit, the paper and ink `TargetBoard` prints in.
    return lit ? buildGeometry(mesh, optics.white, optics.black) : buildGeometry(mesh, PAPER, INK);
    // `target` changes when the target is edited; the mesh is the kernel's for the session.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session, target, printed, lit, optics]);
  const material = useMemo(
    () =>
      lit
        ? new MeshPhysicalMaterial({
            vertexColors: true,
            side: DoubleSide,
            metalness: 0,
            roughness: optics.roughness,
            ior: optics.ior,
            specularIntensity: optics.specular ? 1 : 0,
          })
        : new MeshBasicMaterial({ vertexColors: true, side: DoubleSide }),
    [lit, optics],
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
        {...(onSelect && {
          onClick: (e: ThreeEvent<MouseEvent>) => {
            e.stopPropagation();
            onSelect();
          },
        })}
      />
      {studioStyle && isPlanar && built.bounds && (
        <TargetHardware bounds={built.bounds} target={target} onSelect={onSelect} drawCover={mode !== "physical"} />
      )}
    </group>
  );
}
