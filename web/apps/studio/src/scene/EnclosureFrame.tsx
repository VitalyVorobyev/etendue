/**
 * An enclosure built as one is: its panels held in a frame of slotted aluminium profiles along
 * the box's edges, outside the walls' planes (so nothing of it shows from inside, and from outside
 * the culled near walls still let the view in), and on a closed floor a catcher for the view's
 * key-light shadows (the floor is drawn unlit, at its solved radiance, `EnclosureWalls.tsx`). A
 * drawing for the 3-D view only, on the gizmo layer: the solve, the meter and the camera previews
 * know nothing of it. Not pickable.
 */

import type { EnclosureSpec } from "@etendue/wasm";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";

import { type FaceName, wallFaces } from "./enclosure";

/** The profile's side, m (a 30-series profile). */
export const PROFILE = 0.03;

/** One member of the frame: its centre and its length along `axis` (0, 1, 2: x, y, z), in the enclosure's frame. */
export interface Member {
  centre: [number, number, number];
  axis: 0 | 1 | 2;
  length: number;
}

/** The faces that meet at each edge of the box, by the edge's axis and its two other coordinates' ends. */
function edgeFaces(axis: 0 | 1 | 2, a: 0 | 1, b: 0 | 1): [FaceName, FaceName] {
  if (axis === 0) return [a ? "y_max" : "y_min", b ? "ceiling" : "floor"];
  if (axis === 1) return [a ? "x_max" : "x_min", b ? "ceiling" : "floor"];
  return [a ? "x_max" : "x_min", b ? "y_max" : "y_min"];
}

/**
 * The frame of `e`: a profile along each edge of its box where a wall meets it (an edge between
 * two open faces has none), outside the walls' planes, within the box's height (it stands on the
 * floor).
 */
export function frameMembers(e: EnclosureSpec, p = PROFILE): Member[] {
  const [sx, sy, sz] = e.size_m;
  const closed = new Set(wallFaces(e).map((f) => f.name));
  const out: Member[] = [];
  const side = (end: 0 | 1, half: number) => (end ? half + p / 2 : -half - p / 2);
  const height = (end: 0 | 1) => (end ? sz - p / 2 : p / 2);
  for (const axis of [0, 1, 2] as const) {
    for (const a of [0, 1] as const) {
      for (const b of [0, 1] as const) {
        const [f, g] = edgeFaces(axis, a, b);
        if (!closed.has(f) && !closed.has(g)) continue;
        if (axis === 0) out.push({ axis, length: sx + 2 * p, centre: [0, side(a, sy / 2), height(b)] });
        else if (axis === 1) out.push({ axis, length: sy, centre: [side(a, sx / 2), 0, height(b)] });
        else out.push({ axis, length: sz, centre: [side(a, sx / 2), side(b, sy / 2), sz / 2] });
      }
    }
  }
  return out;
}

/** A slotted profile's section, `p` a side: a square with a T-slot's opening in each face. */
function profileShape(p: number): THREE.Shape {
  const h = p / 2;
  const slot = p * 0.27;
  const depth = p * 0.18;
  const s = new THREE.Shape();
  s.moveTo(-h, -h);
  // Counter-clockwise round the square, a notch in the middle of each side.
  const corners: [number, number][] = [
    [h, -h],
    [h, h],
    [-h, h],
    [-h, -h],
  ];
  let [x, y] = [-h, -h];
  for (const [nx, ny] of corners) {
    const [dx, dy] = [Math.sign(nx - x), Math.sign(ny - y)];
    // The inward normal of this side.
    const [ix, iy] = [-dy, dx];
    const [mx, my] = [(x + nx) / 2, (y + ny) / 2];
    s.lineTo(mx - (dx * slot) / 2, my - (dy * slot) / 2);
    s.lineTo(mx - (dx * slot) / 2 + ix * depth, my - (dy * slot) / 2 + iy * depth);
    s.lineTo(mx + (dx * slot) / 2 + ix * depth, my + (dy * slot) / 2 + iy * depth);
    s.lineTo(mx + (dx * slot) / 2, my + (dy * slot) / 2);
    s.lineTo(nx, ny);
    [x, y] = [nx, ny];
  }
  return s;
}

/** A member's geometry: the profile extruded along its axis, centred on its centre. */
function memberGeometry(m: Member, section: THREE.Shape): THREE.BufferGeometry {
  const g = new THREE.ExtrudeGeometry(section, { depth: m.length, bevelEnabled: false, curveSegments: 1 });
  g.translate(0, 0, -m.length / 2);
  if (m.axis === 0) g.rotateY(Math.PI / 2);
  else if (m.axis === 1) g.rotateX(-Math.PI / 2);
  g.translate(...m.centre);
  return g;
}

const NO_RAYCAST = () => {};

/** The frame and the floor's shadow catcher of enclosure `e`, in its frame (mount inside its `AtFrame`). */
export function EnclosureFrame({ enclosure }: { enclosure: EnclosureSpec }) {
  const group = useRef<THREE.Group>(null);
  const geometry = useMemo(() => {
    const section = profileShape(PROFILE);
    const parts = frameMembers(enclosure).map((m) => memberGeometry(m, section));
    if (parts.length === 0) return null;
    // One draw for the whole frame.
    const merged = mergeGeometries(parts);
    parts.forEach((g) => g.dispose());
    return merged;
  }, [enclosure]);
  useEffect(() => () => geometry?.dispose(), [geometry]);
  const floor = useMemo(() => wallFaces(enclosure).some((f) => f.name === "floor"), [enclosure]);
  useEffect(() => {
    if (group.current) setLayer(group.current, GIZMO_LAYER);
  });
  const [sx, sy] = enclosure.size_m;
  return (
    <group ref={group}>
      {geometry && (
        <mesh geometry={geometry} raycast={NO_RAYCAST} receiveShadow>
          <meshStandardMaterial color={0xc3c9cf} metalness={0.8} roughness={0.36} />
        </mesh>
      )}
      {floor && (
        <mesh position={[0, 0, 0]} raycast={NO_RAYCAST} receiveShadow>
          <planeGeometry args={[sx, sy]} />
          <shadowMaterial
            opacity={0.32}
            depthWrite={false}
            polygonOffset
            polygonOffsetFactor={-1}
            polygonOffsetUnits={-1}
          />
        </mesh>
      )}
    </group>
  );
}
