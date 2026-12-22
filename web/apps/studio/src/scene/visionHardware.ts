/**
 * The shapes of a rig's hardware in the 3-D view (`RigHardware.tsx`), as machine-vision parts are
 * built: a camera as a 29 mm cube body with cooling fins round its rear, a C-mount with a
 * compact fixed-focal lens (aperture and focus rings, a knurled grip, a recessed front glass) and
 * a cable gland behind; a laser as a 16 mm finned module with a focus collar, a line window and a
 * gland. Sizes are a typical industrial camera's (a 29 × 29 mm body) and laser module's, since a
 * scene states only optics; each shape is in its device's frame (+Z forward, the optical origin
 * at `z = 0`, the hardware behind it). Display only: no kernel reads them.
 */

import * as THREE from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";

/** What a part of the hardware is made of (`RigHardware.tsx` holds the materials). */
export type Finish = "body" | "fins" | "mount" | "lens" | "knurl" | "glass" | "rubber" | "band" | "screw" | "glow";

/** One drawn part: a geometry in the device's frame and its finish. */
export interface HardwarePart {
  finish: Finish;
  geometry: THREE.BufferGeometry;
}

const mm = 1e-3;

/** The camera body's size, m: a 29 mm cube body with a 3 mm front plate, as industrial cameras are. */
export const CAMERA_BODY = { side: 29 * mm, length: 32 * mm, corner: 2.5 * mm } as const;

/** The camera's stack along its axis (z, m): lens front, lens back (the C-mount's face), body front and back. */
export const CAMERA_Z = { lensFront: 4.5 * mm, mount: -19 * mm, bodyFront: -22 * mm, bodyBack: -54 * mm } as const;

/** The laser module's size, m. */
export const LASER_BODY = { radius: 8 * mm, front: 2 * mm, back: -40 * mm } as const;

/** How far a gland and its cable stub reach behind a device's back, m. */
export const GLAND_DEPTH = 16 * mm;

/** A cylinder along +Z from `z0` to `z1`, of radius `r` (or `r0` at `z0`, `r1` at `z1`), centred at `(x, y)`. */
function tube(z0: number, z1: number, r0: number, r1 = r0, segments = 40, x = 0, y = 0): THREE.BufferGeometry {
  const g = new THREE.CylinderGeometry(r1, r0, z1 - z0, segments);
  g.rotateX(Math.PI / 2);
  g.translate(x, y, 0.5 * (z0 + z1));
  return g;
}

/** A rounded square of `side` and corner `corner`, centred at the origin. */
function roundedSquare(side: number, corner: number): THREE.Shape {
  const h = side / 2;
  const s = new THREE.Shape();
  s.moveTo(-h + corner, -h);
  s.lineTo(h - corner, -h);
  s.quadraticCurveTo(h, -h, h, -h + corner);
  s.lineTo(h, h - corner);
  s.quadraticCurveTo(h, h, h - corner, h);
  s.lineTo(-h + corner, h);
  s.quadraticCurveTo(-h, h, -h, h - corner);
  s.lineTo(-h, -h + corner);
  s.quadraticCurveTo(-h, -h, -h + corner, -h);
  return s;
}

/** A rounded square prism from `z0` to `z1` with softened edges (`bevel`). */
function roundedBlock(side: number, corner: number, z0: number, z1: number, bevel: number): THREE.BufferGeometry {
  const g = new THREE.ExtrudeGeometry(roundedSquare(side - 2 * bevel, Math.max(corner - bevel, 0.1 * mm)), {
    depth: z1 - z0 - 2 * bevel,
    bevelEnabled: bevel > 0,
    bevelThickness: bevel,
    bevelSize: bevel,
    bevelSegments: 2,
    curveSegments: 6,
  });
  g.translate(0, 0, z0 + bevel);
  return g;
}

/** A frame round a rounded square: `outer` wide, `inner` hole, `thickness` deep, its back at `z`. */
function squareRing(outer: number, inner: number, corner: number, z: number, thickness: number): THREE.BufferGeometry {
  const shape = roundedSquare(outer, corner);
  shape.holes.push(roundedSquare(inner, Math.max(corner - (outer - inner) / 2, 0.1 * mm)));
  const g = new THREE.ExtrudeGeometry(shape, { depth: thickness, bevelEnabled: false, curveSegments: 6 });
  g.translate(0, 0, z);
  return g;
}

/** A knurled ring from `z0` to `z1`: `ridges` ridges standing `depth` proud of radius `r`. */
function knurl(z0: number, z1: number, r: number, depth: number, ridges = 36): THREE.BufferGeometry {
  const g = new THREE.CylinderGeometry(r, r, z1 - z0, 2 * ridges, 1);
  const pos = g.getAttribute("position");
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const z = pos.getZ(i);
    const rho = Math.hypot(x, z);
    if (rho < 1e-9) continue;
    const k = Math.round((Math.atan2(z, x) / (2 * Math.PI)) * 2 * ridges);
    const scale = (k % 2 === 0 ? r + depth : r) / rho;
    pos.setX(i, x * scale);
    pos.setZ(i, z * scale);
  }
  g.computeVertexNormals();
  g.rotateX(Math.PI / 2);
  g.translate(0, 0, 0.5 * (z0 + z1));
  return g;
}

/** A cable gland on a device's back face at `z` (its hex nut, body and a cable stub), centred at `(x, y)`. */
function gland(z: number, x: number, y: number, nut = 5.5 * mm): HardwarePart[] {
  return [
    { finish: "mount", geometry: tube(z - 3 * mm, z, nut, nut, 6, x, y) },
    { finish: "mount", geometry: tube(z - 7 * mm, z - 3 * mm, 0.75 * nut, 0.7 * nut, 24, x, y) },
    { finish: "rubber", geometry: tube(z - GLAND_DEPTH, z - 7 * mm, 2.6 * mm, 2.6 * mm, 16, x, y) },
  ];
}

/** Merge the parts of each finish into one geometry (one draw per finish). */
export function byFinish(parts: HardwarePart[]): HardwarePart[] {
  const groups = new Map<Finish, THREE.BufferGeometry[]>();
  for (const p of parts) {
    const g = p.geometry.index ? p.geometry.toNonIndexed() : p.geometry;
    if (g !== p.geometry) p.geometry.dispose();
    g.deleteAttribute("uv");
    const list = groups.get(p.finish) ?? [];
    list.push(g);
    groups.set(p.finish, list);
  }
  return [...groups].map(([finish, list]) => {
    const geometry = mergeGeometries(list) ?? list[0]!;
    if (geometry !== list[0]) list.forEach((g) => g.dispose());
    return { finish, geometry };
  });
}

/**
 * A camera's hardware in its frame: body with fins, front plate screws, the C-mount (its ring in
 * the `band` finish: a tilt adapter or a plain mount, by `RigHardware.tsx`'s colour), the lens and
 * its glass, a gland and an I/O connector behind, a status light.
 */
export function cameraParts(): HardwarePart[] {
  const { side, corner } = CAMERA_BODY;
  const { lensFront, mount, bodyFront, bodyBack } = CAMERA_Z;
  const parts: HardwarePart[] = [
    { finish: "body", geometry: roundedBlock(side, corner, bodyBack, bodyFront, 0.8 * mm) },
    // The front plate, a little wider, as a machined face plate is.
    { finish: "fins", geometry: roundedBlock(side + 0.6 * mm, corner, bodyFront - 3 * mm, bodyFront, 0.4 * mm) },
  ];
  // Cooling fins round the rear half of the body.
  for (let i = 0; i < 5; i++) {
    const z = bodyBack + 2 * mm + i * 3.2 * mm;
    parts.push({ finish: "fins", geometry: squareRing(side + 2.2 * mm, side - 1 * mm, corner + 1 * mm, z, 1.3 * mm) });
  }
  // The front plate's four screws.
  const s = side / 2 - 3 * mm;
  for (const [x, y] of [
    [s, s],
    [-s, s],
    [s, -s],
    [-s, -s],
  ] as const) {
    parts.push({ finish: "screw", geometry: tube(bodyFront, bodyFront + 0.6 * mm, 1.1 * mm, 1.1 * mm, 12, x, y) });
  }
  parts.push(
    // C-mount ring and the tilt adapter's band.
    { finish: "mount", geometry: tube(bodyFront, bodyFront + 1.2 * mm, 12.8 * mm, 12.8 * mm) },
    { finish: "band", geometry: tube(bodyFront + 1.2 * mm, mount, 12.2 * mm, 12.2 * mm) },
    // Lens: back barrel, aperture ring, knurled focus grip, front barrel, front rim.
    { finish: "lens", geometry: tube(mount, mount + 4 * mm, 11.2 * mm, 11.6 * mm) },
    { finish: "lens", geometry: tube(mount + 4 * mm, mount + 9 * mm, 12.2 * mm, 12.2 * mm) },
    { finish: "knurl", geometry: knurl(mount + 10 * mm, mount + 18 * mm, 12.4 * mm, 0.5 * mm) },
    { finish: "lens", geometry: tube(mount + 18 * mm, lensFront - 1 * mm, 12.2 * mm, 12 * mm) },
    { finish: "lens", geometry: tube(lensFront - 1 * mm, lensFront, 12 * mm, 11.4 * mm) },
    // The aperture ring's and the focus ring's locking screws.
    { finish: "screw", geometry: radialScrew(mount + 6.5 * mm, 12.2 * mm, Math.PI / 2) },
    { finish: "screw", geometry: radialScrew(mount + 14 * mm, 12.9 * mm, Math.PI / 2 + 0.5) },
    // Recessed front glass, under a dark retaining ring.
    { finish: "knurl", geometry: tube(lensFront - 1.6 * mm, lensFront - 1.5 * mm, 10.8 * mm, 10.8 * mm) },
    { finish: "glass", geometry: disc(lensFront - 1.4 * mm, 9.4 * mm) },
    ...gland(bodyBack, 0, 4 * mm),
    // I/O connector.
    { finish: "mount", geometry: tube(bodyBack - 5 * mm, bodyBack, 3.2 * mm, 3.2 * mm, 20, 0, -8 * mm) },
    { finish: "glow", geometry: discAt(bodyBack - 0.05 * mm, 0.8 * mm, 9 * mm, -9 * mm, true) },
  );
  return parts;
}

/** A small screw head standing out of a ring of radius `r`, at angle `theta` round the axis, at `z`. */
function radialScrew(z: number, r: number, theta: number): THREE.BufferGeometry {
  const g = new THREE.CylinderGeometry(1.2 * mm, 1.2 * mm, 3 * mm, 12);
  g.rotateZ(theta - Math.PI / 2);
  g.translate((r + 1.2 * mm) * Math.cos(theta), (r + 1.2 * mm) * Math.sin(theta), z);
  return g;
}

/** A disc of radius `r` facing +Z at `z`. */
function disc(z: number, r: number): THREE.BufferGeometry {
  return discAt(z, r, 0, 0, false);
}

/** A disc of radius `r` at `z`, centred at `(x, y)`, facing +Z (or −Z with `back`). */
function discAt(z: number, r: number, x: number, y: number, back: boolean): THREE.BufferGeometry {
  const g = new THREE.CircleGeometry(r, 32);
  if (back) g.rotateY(Math.PI);
  g.translate(x, y, z);
  return g;
}

/**
 * A laser module's hardware in its frame: a finned body, a knurled focus collar, a front cap with
 * its line window (the `glow` slit along the fan, which spreads in the laser's plane `x = 0`: along
 * its local y), a gland behind.
 */
export function laserParts(): HardwarePart[] {
  const { radius, front, back } = LASER_BODY;
  const parts: HardwarePart[] = [{ finish: "body", geometry: tube(back, front - 9 * mm, radius, radius) }];
  for (let i = 0; i < 6; i++) {
    const z = back + 2 * mm + i * 2.6 * mm;
    parts.push({ finish: "fins", geometry: tube(z, z + 1.2 * mm, radius + 1.6 * mm, radius + 1.6 * mm) });
  }
  const slit = new THREE.PlaneGeometry(0.7 * mm, 7 * mm);
  slit.translate(0, 0, front + 0.05 * mm);
  parts.push(
    { finish: "knurl", geometry: knurl(front - 9 * mm, front - 3 * mm, radius + 0.3 * mm, 0.4 * mm, 24) },
    { finish: "mount", geometry: tube(front - 3 * mm, front, radius - 0.6 * mm, radius - 1.2 * mm) },
    { finish: "glass", geometry: disc(front + 0.02 * mm, radius - 2.2 * mm) },
    { finish: "glow", geometry: slit },
    ...gland(back, 0, 0, 4.5 * mm),
  );
  return parts;
}
