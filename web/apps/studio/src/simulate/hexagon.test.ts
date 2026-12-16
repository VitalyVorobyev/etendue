import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import {
  type Assembly,
  type Iso3Schema,
  type LibraryItem,
  type SceneSpec,
  expandRigDesign,
  initSync,
  rigAssembly,
} from "@etendue/wasm";
import { beforeAll, describe, expect, it } from "vitest";

import { hexagonMetrics } from "../scene/laserGeometry";
import { type AssemblyCheck, hexagonAt, laserRig, rigUnits } from "./hexagon";

beforeAll(() => {
  initSync({ module: readFileSync(resolve(process.cwd(), "../../../crates/etendue-wasm/pkg/etendue_wasm_bg.wasm")) });
});

type Quat = [number, number, number, number];

/** The quaternion of rotation `angle` about unit `axis`. */
function quat(axis: [number, number, number], angle: number): Quat {
  const s = Math.sin(angle / 2);
  return [axis[0] * s, axis[1] * s, axis[2] * s, Math.cos(angle / 2)];
}

/** `a ∘ b`. */
function mul(a: Quat, b: Quat): Quat {
  const [ax, ay, az, aw] = a;
  const [bx, by, bz, bw] = b;
  return [
    aw * bx + ax * bw + ay * bz - az * by,
    aw * by - ax * bz + ay * bw + az * bx,
    aw * bz + ax * by - ay * bx + az * bw,
    aw * bw - ax * bx - ay * by - az * bz,
  ];
}

/**
 * A rig at the origin looking down −Z (its axis) with `n` lasers on a ring of radius 0.1 m,
 * each sheet tangent to the ring and tilted inward by `tilt`, and a 0.4 m target 0.5 m below.
 */
function ring(n: number, tilt = 0.15, wobble = 0): { scene: SceneSpec; poses: Map<string, Iso3Schema> } {
  const poses = new Map<string, Iso3Schema>();
  poses.set("rig", { rotation: [0, 0, 0, 1], translation: [0, 0, 0] });
  poses.set("board", { rotation: [0, 0, 0, 1], translation: [0, 0, -0.5] });
  const lasers = [];
  for (let i = 0; i < n; i++) {
    const a = (2 * Math.PI * i) / n;
    // Laser +Z (the sheet's centre ray) down, the sheet normal (+X) radial, then tilted about the tangent.
    const down = quat([1, 0, 0], Math.PI);
    const yaw = quat([0, 0, 1], a);
    const lean = quat([0, 1, 0], -(tilt + (i === 0 ? wobble : 0)));
    poses.set(`l${i}`, {
      rotation: mul(yaw, mul(down, lean)),
      translation: [0.1 * Math.cos(a), 0.1 * Math.sin(a), 0],
    });
    lasers.push({ id: `l${i}`, parent: "rig", wavelength_nm: 650, fan_half_angle: 0.5, fan_length: 2 });
  }
  const scene = {
    rigs: [{ id: "rig", parent: "world" }],
    lasers,
    targets: [{ id: "board", parent: "world", geometry: { type: "rectangle", width: 0.4, height: 0.4 } }],
  } as unknown as SceneSpec;
  return { scene, poses };
}

describe("laser hexagon", () => {
  it("finds the rig the lasers hang from, through frames", () => {
    const scene = {
      rigs: [{ id: "a" }, { id: "b" }],
      frames: [{ id: "mount", parent: "b" }],
      lasers: [
        { id: "l0", parent: "mount" },
        { id: "l1", parent: "b" },
        { id: "l2", parent: "a" },
      ],
    } as unknown as SceneSpec;
    expect(laserRig(scene)).toBe("b");
    expect(laserRig({} as SceneSpec)).toBeNull();
  });

  it("a symmetric ring cuts a regular polygon about the axis", () => {
    const { scene, poses } = ring(6);
    const hex = hexagonAt(
      scene,
      (id) => poses.get(id),
      () => [0.4, 0.4],
    )!;
    expect(hex.rig).toBe("rig");
    expect(hex.target).toBe("board");
    expect(hex.lines).toHaveLength(6);
    expect(hex.height_m).toBeCloseTo(-0.5, 12);
    const metrics = hexagonMetrics(hex.lines.map((l) => l.line));
    expect(metrics.spread).toBeLessThan(1e-9);
    // A plane through the ring at radius 0.1, leaning 0.15 rad, is 0.1 − 0.5·tan 0.15 from the axis at the board.
    expect(metrics.mean).toBeCloseTo(0.1 - 0.5 * Math.tan(0.15), 9);
    // No kernel check asked for: no numbers.
    expect(hex.numbers).toBeNull();
    // A regular hexagon around the axis, each side labelled by its laser (no cameras here).
    expect(hex.polygon.ok && hex.polygon.vertices.length).toBe(6);
    expect(hex.lines.map((l) => l.label)).toEqual(["0", "1", "2", "3", "4", "5"]);
  });

  it("one leaning laser spreads the distances", () => {
    const { scene, poses } = ring(6, 0.15, 0.02);
    const hex = hexagonAt(
      scene,
      (id) => poses.get(id),
      () => [0.4, 0.4],
    )!;
    expect(hexagonMetrics(hex.lines.map((l) => l.line)).spread).toBeGreaterThan(0.1);
  });

  it("asks the kernel for its numbers at the target's height, the rig's units in a frame named rig", () => {
    const { scene, poses } = ring(3);
    const asked: { cameras: string[]; lasers: string[]; heights: number[] }[] = [];
    const check: AssemblyCheck = (cameras, lasers, heights) => {
      asked.push({ cameras: cameras.map((c) => c.parent), lasers: lasers.map((l) => l.parent), heights });
      return {
        pairs: [{ camera: "c", laser: "l0", stripes: [{ visible: true, angle_rad: -0.1 }] }],
        polygons: [{ height_m: heights[0]!, inradius_m: 0.02, side_spread: 0.01, centre_offset_m: 0.001 }],
      } as unknown as Assembly;
    };
    const withCamera = { ...scene, cameras: [{ id: "c", parent: "rig" }] } as unknown as SceneSpec;
    const hex = hexagonAt(
      withCamera,
      (id) => poses.get(id),
      () => [0.4, 0.4],
      check,
    )!;
    expect(asked).toEqual([{ cameras: ["rig"], lasers: ["rig", "rig", "rig"], heights: [hex.height_m] }]);
    expect(hex.numbers).toEqual({
      inradius_m: 0.02,
      side_spread: 0.01,
      centre_offset_m: 0.001,
      worst_angle_rad: 0.1,
      visible: 1,
      pairs: 1,
    });
  });

  it("measures the library's six-laser ring as G27.1 does", () => {
    const item = JSON.parse(
      readFileSync(resolve(process.cwd(), "../../../examples/library/rigs/ring6_laser.json"), "utf8"),
    ) as LibraryItem;
    const expanded = expandRigDesign(item.rig!, "ring");
    const scene = { ...expanded, rigs: [{ id: "ring", parent: "world" }] } as unknown as SceneSpec;
    const units = rigUnits(scene, "ring")!;
    // docs/measurements/g27_station_rigs.md: inradius 21.00 mm at 80 mm ahead of the pupils (7.8 mm
    // up the rig frame), 4.47 mm at 190 mm; no spread.
    const pupils = 0.0078;
    const a = rigAssembly(units.cameras, units.lasers, [0.08 + pupils, 0.19 + pupils]);
    expect(a.polygons[0]!.inradius_m).toBeCloseTo(0.021, 4);
    expect(a.polygons[1]!.inradius_m).toBeCloseTo(0.00447, 4);
    for (const p of a.polygons) expect(p.side_spread).toBeLessThan(1e-9);
  });

  it("is absent without poses", () => {
    const { scene } = ring(3);
    expect(
      hexagonAt(
        scene,
        () => null,
        () => [0.4, 0.4],
      ),
    ).toBeNull();
  });
});
