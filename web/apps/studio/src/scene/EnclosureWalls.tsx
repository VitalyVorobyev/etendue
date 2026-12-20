/**
 * The walls of the scene's enclosures: one quad per face that is not open, seen from inside only
 * (a wall is culled from outside, so an orbiting camera looks in through the near ones), and an
 * outline of the box so the cell reads with every near wall culled. Not pickable.
 *
 * Once the cell is solved (`lighting/cellLight.ts`), each face is drawn patch by patch at the
 * radiance the kernel's radiosity gives it (W/(m²·sr)), through the display's exposure and tone
 * mapping as everything the cell's light falls on is: the walls over a strip glow, a corner falls
 * off. That is the solve itself, not a lit stand-in: a lit wall would take the walls' light from
 * the one-point probe (`lighting/wallsProbe.ts`) and lose the falloff along each face. Until the
 * solve lands (or when it fails) a wall is a lit matte surface of its reflectance, so the strips
 * light it directly. The wall is pushed back in depth (polygon offset), so what stands on the floor
 * wins over it, and it wins over the viewer's floor.
 */

import type { CellPatches, EnclosureSpec } from "@etendue/wasm";
import { AtFrame } from "@vitavision/three-react";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

import { useCellState } from "../lighting/cellLight";
import { onPreviewScale, scaleEmission } from "../lighting/previewScale";
import { patchMeshes, wallFaces } from "./enclosure";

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

/**
 * The faces at their solved radiance, a vertex colour per patch (linear, tone-mapped). Their light
 * is the strips' bounced, so a laser frame's previews dim it as they dim the strips
 * (`lighting/previewScale.ts`).
 */
function LitFaces({ enclosure, patches }: { enclosure: EnclosureSpec; patches: CellPatches }) {
  const group = useRef<THREE.Group>(null);
  useEffect(() => onPreviewScale((scale) => (group.current ? scaleEmission(group.current, scale) : () => {})), []);
  const geometries = useMemo(
    () =>
      patchMeshes(enclosure, patches).map((m) => {
        const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.BufferAttribute(m.positions, 3));
        const colors = new Float32Array(3 * m.radiance.length);
        m.radiance.forEach((l, i) => colors.fill(l, 3 * i, 3 * i + 3));
        g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
        // Unlit, but the view's ambient occlusion reads each surface's normal (`lighting/occluders.ts`).
        g.computeVertexNormals();
        return { name: m.name, g };
      }),
    [enclosure, patches],
  );
  useEffect(() => () => geometries.forEach(({ g }) => g.dispose()), [geometries]);
  return (
    <group ref={group}>
      {geometries.map(({ name, g }) => (
        <mesh key={name} geometry={g} raycast={NO_RAYCAST} name={`walls-${name}`}>
          <meshBasicMaterial
            vertexColors
            side={THREE.FrontSide}
            polygonOffset
            polygonOffsetFactor={WALL_OFFSET}
            polygonOffsetUnits={WALL_OFFSET}
          />
        </mesh>
      ))}
    </group>
  );
}

function Enclosure({ enclosure, patches }: { enclosure: EnclosureSpec; patches: CellPatches | null }) {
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
      {patches && <LitFaces enclosure={enclosure} patches={patches} />}
      {!patches &&
        faces.map((f) => {
          // The plane's x, y and normal onto the face's u, v = n × u and inward normal.
          const [n, u] = [new THREE.Vector3(...f.normal), new THREE.Vector3(...f.u)];
          const basis = new THREE.Matrix4().makeBasis(u, n.clone().cross(u), n);
          const q = new THREE.Quaternion().setFromRotationMatrix(basis);
          return (
            <mesh key={f.name} position={f.centre} quaternion={q} raycast={NO_RAYCAST}>
              <planeGeometry args={f.size} />
              <meshStandardMaterial
                color={new THREE.Color().setScalar(f.reflectance)}
                roughness={1}
                metalness={0}
                side={THREE.FrontSide}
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

/** Every enclosure of the scene, at its frame: the solved one at its radiance. */
export function EnclosureWalls({ enclosures }: { enclosures: readonly EnclosureSpec[] }) {
  const { patches } = useCellState();
  return (
    <>
      {enclosures.map((e) => (
        <Enclosure key={e.id} enclosure={e} patches={patches?.enclosure === e.id ? patches : null} />
      ))}
    </>
  );
}
