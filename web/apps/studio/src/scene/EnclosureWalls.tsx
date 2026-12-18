/**
 * The walls of the scene's enclosures: one quad per face that is not open, seen from inside only
 * (a wall is culled from outside, so an orbiting camera looks in through the near ones), and an
 * outline of the box so the cell reads with every near wall culled. Not pickable.
 */

import type { EnclosureSpec } from "@etendue/wasm";
import { AtFrame } from "@vitavision/three-react";
import { useEffect, useMemo } from "react";
import * as THREE from "three";

import { wallFaces } from "./enclosure";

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
        // Brightness follows reflectance (display-referred, so a white wall reads white).
        const grey = new THREE.Color().setScalar(0.25 + 0.7 * f.reflectance);
        return (
          <mesh key={f.name} position={f.centre} quaternion={q} raycast={NO_RAYCAST}>
            <planeGeometry args={f.size} />
            <meshBasicMaterial color={grey} side={THREE.FrontSide} transparent opacity={0.55} depthWrite={false} />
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
