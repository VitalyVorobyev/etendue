/**
 * The view's display plinth (`scene/plinth.ts`): a plain welded machine base under a cell that has
 * none of its own, its top plate at the mounting plane with an opening for each rig that reaches
 * through, square-tube legs and rails, levelling feet on the floor. On the gizmo layer: the
 * camera previews do not see it, and it is not in the scene document.
 */

import { GIZMO_LAYER } from "@vitavision/three";
import { useEffect, useMemo } from "react";
import * as THREE from "three";

import { displayMaterial } from "../lighting/displayMaterials";
import type { Plinth } from "./plinth";
import { isSoftwareWebGL } from "./softwareWebGL";

const PLATE = 0.015;
const LEG = 0.06;
const RAIL = 0.04;
const FOOT = { rod: 0.008, rodLength: 0.045, pad: 0.035, padHeight: 0.012 };

/** The plinth's materials, from the view's library by name. */
function materials() {
  const software = isSoftwareWebGL();
  const named = (name: string, color: number, metalness: number, roughness: number) =>
    displayMaterial(Object.assign(new THREE.MeshStandardMaterial({ color, metalness, roughness }), { name }), software);
  return {
    plate: named("aluminium_plate", 0xc9ccd0, 1, 0.32),
    frame: named("steel_powder_coat_grey", 0x80858b, 0, 0.55),
    rod: named("stainless", 0xbcc0c3, 1, 0.22),
    pad: named("rubber", 0x18191b, 0, 0.92),
  };
}

type Part = { geometry: THREE.BufferGeometry; material: THREE.Material; at: [number, number, number] };

/** A box `sx`·`sy`·`sz` centred at `at`. */
const box = (sx: number, sy: number, sz: number, material: THREE.Material, at: [number, number, number]): Part => ({
  geometry: new THREE.BoxGeometry(sx, sy, sz),
  material,
  at,
});

/** An upright cylinder of radius `r` and height `h`, centred at `at`. */
const post = (r: number, h: number, material: THREE.Material, at: [number, number, number]): Part => {
  const geometry = new THREE.CylinderGeometry(r, r, h, 24);
  geometry.rotateX(Math.PI / 2);
  return { geometry, material, at };
};

/** The top plate: the footprint, less its openings, `PLATE` thick, its top at `top`. */
function plateGeometry(plinth: Plinth): THREE.BufferGeometry {
  const [x0, y0] = plinth.min;
  const [x1, y1] = plinth.max;
  const shape = new THREE.Shape();
  shape.moveTo(x0, y0);
  shape.lineTo(x1, y0);
  shape.lineTo(x1, y1);
  shape.lineTo(x0, y1);
  shape.closePath();
  for (const h of plinth.holes) {
    const hole = new THREE.Path();
    hole.absarc(h.x, h.y, h.r, 0, 2 * Math.PI, true);
    shape.holes.push(hole);
  }
  const g = new THREE.ExtrudeGeometry(shape, { depth: PLATE, bevelEnabled: false, curveSegments: 48 });
  g.translate(0, 0, plinth.top - PLATE - 0.0005);
  return g;
}

function parts(plinth: Plinth): Part[] {
  const m = materials();
  const [x0, y0] = plinth.min;
  const [x1, y1] = plinth.max;
  const floor = plinth.top - plinth.height;
  const underPlate = plinth.top - PLATE - 0.0005;
  const footTop = floor + FOOT.padHeight + FOOT.rodLength;
  const inset = 0.04 + LEG / 2;
  const legs: [number, number][] = [
    [x0 + inset, y0 + inset],
    [x1 - inset, y0 + inset],
    [x1 - inset, y1 - inset],
    [x0 + inset, y1 - inset],
  ];
  const out: Part[] = [{ geometry: plateGeometry(plinth), material: m.plate, at: [0, 0, 0] }];
  const legHeight = underPlate - footTop;
  for (const [x, y] of legs) {
    out.push(box(LEG, LEG, legHeight, m.frame, [x, y, footTop + legHeight / 2]));
    out.push(post(FOOT.rod, FOOT.rodLength, m.rod, [x, y, floor + FOOT.padHeight + FOOT.rodLength / 2]));
    out.push(post(FOOT.pad, FOOT.padHeight, m.pad, [x, y, floor + FOOT.padHeight / 2]));
  }
  // The apron under the plate and the rails near the floor, between the legs.
  const xa = legs[0]![0];
  const xb = legs[1]![0];
  const ya = legs[0]![1];
  const yb = legs[3]![1];
  for (const [z, s] of [
    [underPlate - LEG / 2, LEG],
    [floor + 0.16, RAIL],
  ] as const) {
    out.push(box(xb - xa - LEG, s, s, m.frame, [(xa + xb) / 2, ya, z]));
    out.push(box(xb - xa - LEG, s, s, m.frame, [(xa + xb) / 2, yb, z]));
    out.push(box(s, yb - ya - LEG, s, m.frame, [xa, (ya + yb) / 2, z]));
    out.push(box(s, yb - ya - LEG, s, m.frame, [xb, (ya + yb) / 2, z]));
  }
  return out;
}

const onView = (o: THREE.Object3D | null) => o?.layers.set(GIZMO_LAYER);

export function MachinePlinth({ plinth }: { plinth: Plinth }) {
  const built = useMemo(() => parts(plinth), [plinth]);
  useEffect(() => () => built.forEach((p) => p.geometry.dispose()), [built]);
  return (
    <group>
      {built.map((p, i) => (
        <mesh
          // eslint-disable-next-line react/no-array-index-key
          key={i}
          ref={onView}
          geometry={p.geometry}
          material={p.material}
          position={p.at}
          castShadow
          receiveShadow
          raycast={() => undefined}
        />
      ))}
    </group>
  );
}
