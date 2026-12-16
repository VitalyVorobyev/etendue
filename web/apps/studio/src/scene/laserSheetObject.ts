/**
 * The three.js objects of a line laser's sheet (`LaserSheet.tsx`): the fan, its outline, and a
 * stripe per target, rebuilt from the world poses whenever they change.
 */

import { GIZMO_LAYER, PHYSICAL_LAYER } from "@vitavision/three";
import {
  BufferAttribute,
  BufferGeometry,
  type Color,
  DoubleSide,
  Group,
  Line,
  LineBasicMaterial,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  type Object3D,
  Vector3,
} from "three";

import {
  type PlanarTarget,
  cross,
  dot,
  fanReach,
  frameOf,
  stripeOnTarget,
  stripeRadiance,
  stripeWidth,
  sub,
} from "./laserGeometry";

/** Rays the fan is drawn with. */
const RAYS = 48;
/** A stripe sits this far in front of the target, toward the laser, so it never fights its depth. */
const LIFT_M = 3e-4;

const NO_RAYCAST: Object3D["raycast"] = () => undefined;

/** Where the sheet is and what it meets, in the world. */
export interface SheetPlacement {
  /** The laser's world matrix (column-major). */
  laser: ArrayLike<number>;
  halfAngle: number;
  length: number;
  /** Each target's frame and extent, `null` where it has no pose; one per stripe. */
  targets: readonly (PlanarTarget | null)[];
  /** Each target's white reflectance (for the stripe's radiance). */
  whites: readonly number[];
  tableZ: number | null;
  /** Whether stripes are drawn (a laser frame). */
  stripe: boolean;
  /** The laser's power, W, its beam width on the target, m, and the angle a pixel of its camera subtends, rad. */
  power: number;
  width: number;
  pixelAngle: number;
}

export class LaserSheetObject extends Group {
  readonly #fan: Mesh<BufferGeometry, MeshBasicMaterial>;
  readonly #edge: Line<BufferGeometry, LineBasicMaterial>;
  readonly #stripes: Mesh<BufferGeometry, MeshBasicMaterial>[];
  readonly #inverse = new Matrix4();
  readonly #v = new Vector3();
  #color: Color | null = null;
  #last = "";
  /** Which stripes are laid (they meet their target in a laser frame). */
  #laid: boolean[];
  /** Whether the stripes are lit in the image being drawn (`setCaptured`). */
  #captured = true;

  constructor(targets: number) {
    super();
    const fanGeometry = new BufferGeometry();
    fanGeometry.setAttribute("position", new BufferAttribute(new Float32Array(RAYS * 9), 3));
    this.#fan = new Mesh(
      fanGeometry,
      new MeshBasicMaterial({ transparent: true, side: DoubleSide, depthWrite: false }),
    );
    this.#fan.layers.set(GIZMO_LAYER);
    const edgeGeometry = new BufferGeometry();
    edgeGeometry.setAttribute("position", new BufferAttribute(new Float32Array((RAYS + 3) * 3), 3));
    this.#edge = new Line(edgeGeometry, new LineBasicMaterial({ transparent: true }));
    this.#edge.layers.set(GIZMO_LAYER);
    this.#edge.raycast = NO_RAYCAST;
    this.add(this.#fan, this.#edge);
    this.#laid = Array.from({ length: targets }, () => false);
    this.#stripes = Array.from({ length: targets }, () => {
      const g = new BufferGeometry();
      g.setAttribute("position", new BufferAttribute(new Float32Array(12), 3));
      g.setIndex([0, 1, 2, 0, 2, 3]);
      const mesh = new Mesh(g, new MeshBasicMaterial({ side: DoubleSide }));
      mesh.layers.set(PHYSICAL_LAYER);
      mesh.raycast = NO_RAYCAST;
      mesh.frustumCulled = false;
      mesh.visible = false;
      this.add(mesh);
      return mesh;
    });
  }

  /**
   * The laser's colour, whether it is drawn emphasised (selected), and whether the frame is a
   * laser frame: there the sheet shows faintly; in a target frame (the lasers off) only a trace.
   */
  setStyle(color: Color, active: boolean, on: boolean): void {
    this.#color = color;
    this.#fan.material.color.copy(color);
    this.#fan.material.opacity = on ? (active ? 0.16 : 0.07) : active ? 0.06 : 0.02;
    this.#edge.material.color.copy(color);
    this.#edge.material.opacity = on ? (active ? 0.9 : 0.45) : active ? 0.4 : 0.12;
    this.#last = "";
  }

  /**
   * Whether the laser is on in the image about to be drawn: a camera records only its own
   * laser's stripe (the lasers fire one at a time); the 3-D view shows them all.
   */
  setCaptured(on: boolean): void {
    if (on === this.#captured) return;
    this.#captured = on;
    this.#stripes.forEach((mesh, j) => {
      mesh.visible = on && this.#laid[j]!;
    });
  }

  /** Cut the fan and lay the stripes for `p`; nothing to do when nothing moved. */
  update(p: SheetPlacement): void {
    const lf = frameOf(p.laser);
    const key = JSON.stringify([
      lf.origin,
      lf.x,
      lf.z,
      p.targets.map((t) => t && [t.frame.origin, t.frame.z, t.frame.x]),
      p.stripe,
      p.tableZ,
      p.halfAngle,
      p.length,
      p.power,
      p.width,
      p.pixelAngle,
      p.whites,
    ]);
    if (key === this.#last) return;
    this.#last = key;
    const sheet = { frame: lf, halfAngle: p.halfAngle, length: p.length };
    const rays = fanReach(
      sheet,
      p.targets.filter((t): t is PlanarTarget => t !== null),
      p.tableZ,
      RAYS,
    );
    // The fan in the laser frame: (0, sin φ, cos φ) along each ray.
    const fan = this.#fan.geometry.getAttribute("position") as BufferAttribute;
    const edge = this.#edge.geometry.getAttribute("position") as BufferAttribute;
    const tip = (i: number): [number, number, number] => {
      const r = rays[i]!;
      return [0, r.reach * Math.sin(r.phi), r.reach * Math.cos(r.phi)];
    };
    for (let i = 0; i < RAYS; i++) fan.array.set([0, 0, 0, ...tip(i), ...tip(i + 1)], 9 * i);
    edge.array.set([0, 0, 0], 0);
    for (let i = 0; i <= RAYS; i++) edge.array.set(tip(i), 3 * (i + 1));
    edge.array.set([0, 0, 0], 3 * (RAYS + 2));
    fan.needsUpdate = true;
    edge.needsUpdate = true;
    this.#fan.geometry.computeBoundingSphere();
    this.#edge.geometry.computeBoundingSphere();

    this.#inverse.fromArray(Array.from(p.laser)).invert();
    this.#stripes.forEach((mesh, j) => {
      const target = p.targets[j] ?? null;
      const seg = p.stripe && target ? stripeOnTarget(sheet, target) : null;
      this.#laid[j] = seg !== null;
      mesh.visible = this.#captured && seg !== null;
      if (!seg || !target) return;
      const along = sub(seg[1], seg[0]);
      const length = Math.hypot(...along);
      const mid: [number, number, number] = [
        (seg[0][0] + seg[1][0]) / 2,
        (seg[0][1] + seg[1][1]) / 2,
        (seg[0][2] + seg[1][2]) / 2,
      ];
      const width = stripeWidth(p.width, p.pixelAngle, Math.hypot(...sub(mid, lf.origin)));
      const n = target.frame.z;
      const toward = dot(n, sub(lf.origin, seg[0])) >= 0 ? 1 : -1;
      const across = cross(n, along).map((c) => (c / (length || 1)) * (width / 2));
      const lift = n.map((c) => c * LIFT_M * toward);
      const pos = mesh.geometry.getAttribute("position") as BufferAttribute;
      const corners = [
        [seg[0], -1],
        [seg[1], -1],
        [seg[1], 1],
        [seg[0], 1],
      ] as const;
      corners.forEach(([q, s], i) => {
        this.#v
          .set(q[0] + s * across[0]! + lift[0]!, q[1] + s * across[1]! + lift[1]!, q[2] + s * across[2]! + lift[2]!)
          .applyMatrix4(this.#inverse);
        pos.setXYZ(i, this.#v.x, this.#v.y, this.#v.z);
      });
      pos.needsUpdate = true;
      // The power spread over the line and its width: ρ·P / (π·l·w) off a white surface.
      const radiance = stripeRadiance(p.whites[j] ?? 1, p.power, length, width);
      if (this.#color) mesh.material.color.copy(this.#color).multiplyScalar(radiance);
    });
  }

  dispose(): void {
    for (const m of [this.#fan, this.#edge, ...this.#stripes]) {
      m.geometry.dispose();
      m.material.dispose();
    }
  }
}
