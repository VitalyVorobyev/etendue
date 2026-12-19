/**
 * The walls of the scene's enclosures: one quad per face that is not open, seen from inside only
 * (a wall is culled from outside, so an orbiting camera looks in through the near ones), and an
 * outline of the box so the cell reads with every near wall culled. Not pickable.
 *
 * A wall is opaque and unlit, of the grey its reflectance is (linear, so the grey is the albedo,
 * as `PartMeshes` draws a part): a white floor reads white and a dark one dark in every lighting
 * mode and whatever the exposure, which the cell's own light would otherwise decide. A fixed
 * shade per face (`FACE_SHADE`) keeps the corners legible. The wall is pushed back in depth
 * (polygon offset), so what stands on the floor wins over it, and it wins over the viewer's floor.
 */

import type { EnclosureSpec } from "@etendue/wasm";
import { AtFrame } from "@vitavision/three-react";
import { useEffect, useMemo } from "react";
import * as THREE from "three";

import { type FaceName, wallFaces } from "./enclosure";

/** A CSS design token as a three.js colour (any CSS colour syntax, via a canvas), or `fallback`. */
function tokenColor(name: string, fallback: number): THREE.Color {
  try {
    const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    const ctx = document.createElement("canvas").getContext("2d");
    if (value && ctx) {
      ctx.fillStyle = value;
      ctx.fillRect(0, 0, 1, 1);
      const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
      return new THREE.Color().setRGB(r! / 255, g! / 255, b! / 255, THREE.SRGBColorSpace);
    }
  } catch {
    // no DOM or canvas: the fallback
  }
  return new THREE.Color(fallback);
}

const NO_RAYCAST = () => {};

/** How far a wall is pushed back in depth, in polygon-offset steps (the viewer's floor is pushed further). */
export const WALL_OFFSET = 2;

/** A fixed shade per face (1 = the face's grey), so the box reads as a box without a light. */
const FACE_SHADE: Record<FaceName, number> = {
  floor: 1,
  ceiling: 0.9,
  x_min: 0.95,
  x_max: 0.9,
  y_min: 0.95,
  y_max: 0.85,
};

function Enclosure({ enclosure }: { enclosure: EnclosureSpec }) {
  const faces = useMemo(() => wallFaces(enclosure), [enclosure]);
  const [sx, sy, sz] = enclosure.size_m;
  const edges = useMemo(() => {
    const box = new THREE.BoxGeometry(sx, sy, sz).translate(0, 0, sz / 2);
    const e = new THREE.EdgesGeometry(box);
    box.dispose();
    return e;
  }, [sx, sy, sz]);
  const line = useMemo(() => tokenColor("--color-line-strong", 0x888888), []);
  useEffect(() => () => edges.dispose(), [edges]);
  return (
    <AtFrame name={enclosure.id}>
      {faces.map((f) => {
        // The plane's x, y and normal onto the face's u, v = n × u and inward normal.
        const [n, u] = [new THREE.Vector3(...f.normal), new THREE.Vector3(...f.u)];
        const basis = new THREE.Matrix4().makeBasis(u, n.clone().cross(u), n);
        const q = new THREE.Quaternion().setFromRotationMatrix(basis);
        const grey = new THREE.Color().setScalar(f.reflectance * FACE_SHADE[f.name]);
        return (
          <mesh key={f.name} position={f.centre} quaternion={q} raycast={NO_RAYCAST}>
            <planeGeometry args={f.size} />
            <meshBasicMaterial
              color={grey}
              side={THREE.FrontSide}
              toneMapped={false}
              polygonOffset
              polygonOffsetFactor={WALL_OFFSET}
              polygonOffsetUnits={WALL_OFFSET}
            />
          </mesh>
        );
      })}
      <lineSegments geometry={edges} raycast={NO_RAYCAST}>
        <lineBasicMaterial color={line} />
      </lineSegments>
    </AtFrame>
  );
}

/** Every enclosure of the scene, at its frame. */
export function EnclosureWalls({ enclosures }: { enclosures: readonly EnclosureSpec[] }) {
  return (
    <>
      {enclosures.map((e) => (
        <Enclosure key={e.id} enclosure={e} />
      ))}
    </>
  );
}
