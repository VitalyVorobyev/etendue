import type { CameraSpec, LaserSpec } from "@etendue/wasm";
import { Box3, type BufferGeometry, Mesh } from "three";
import { describe, expect, it } from "vitest";

import { glandEnd, mountLayout } from "./rigMount";
import { CAMERA_BODY, CAMERA_Z, GLAND_DEPTH, LASER_BODY, byFinish, cameraParts, laserParts } from "./visionHardware";

function bounds(parts: { geometry: BufferGeometry }[]): Box3 {
  const box = new Box3();
  for (const p of parts) box.expandByObject(new Mesh(p.geometry));
  return box;
}

describe("a rig's hardware", () => {
  it("a camera is a 29 mm body behind its lens, its glass behind the optical origin's front", () => {
    const box = bounds(cameraParts());
    // The fins stand 1.1 mm proud of the body on each side.
    expect(box.max.x - box.min.x).toBeCloseTo(CAMERA_BODY.side + 2.2e-3, 6);
    expect(box.max.z).toBeCloseTo(CAMERA_Z.lensFront, 6);
    expect(box.min.z).toBeCloseTo(CAMERA_Z.bodyBack - GLAND_DEPTH, 6);
  });

  it("a laser is a 16 mm module behind its window", () => {
    const box = bounds(laserParts());
    expect(box.max.z).toBeCloseTo(LASER_BODY.front + 0.05e-3, 6);
    expect(box.min.z).toBeCloseTo(LASER_BODY.back - GLAND_DEPTH, 6);
    expect(box.max.x).toBeCloseTo(LASER_BODY.radius + 1.6e-3, 4);
  });

  it("a laser's line window lies along its fan, which spreads in the plane x = 0", () => {
    const window = bounds(laserParts().filter((p) => p.finish === "glow"));
    expect(window.max.y - window.min.y).toBeCloseTo(7e-3, 6);
    expect(window.max.x - window.min.x).toBeCloseTo(0.7e-3, 6);
  });

  it("merges each finish into one geometry", () => {
    const merged = byFinish(cameraParts());
    const finishes = merged.map((p) => p.finish);
    expect(new Set(finishes).size).toBe(finishes.length);
    expect(finishes).toEqual(expect.arrayContaining(["body", "lens", "glass", "glow", "band"]));
  });

  it("the plate stands under every gland, a post reaching each", () => {
    const at = (translation: [number, number, number], rotation: [number, number, number, number]) => ({
      parent: "rig",
      parent_se3_self: { rotation, translation },
    });
    const up: [number, number, number, number] = [0, 0, 0, 1];
    const cams = [at([0.07, 0, 0], up), at([-0.07, 0, 0.01], up)].map(
      (c) => ({ ...c, params: {} }) as unknown as CameraSpec,
    );
    const laser = at([0, 0.03, 0], up) as unknown as LaserSpec;
    expect(glandEnd(cams[0]!)).toEqual([0.07, 0, CAMERA_Z.bodyBack - GLAND_DEPTH]);
    expect(glandEnd(laser)[2]).toBeCloseTo(LASER_BODY.back - GLAND_DEPTH, 12);
    const layout = mountLayout([...cams, laser]);
    expect(layout.top).toBeCloseTo(CAMERA_Z.bodyBack - GLAND_DEPTH - 0.002, 12);
    expect(layout.posts).toHaveLength(3);
    expect(layout.posts[1]!.length).toBeCloseTo(0.012, 12);
    expect(layout.inner).toBeCloseTo(0.018, 12);
    expect(layout.outer).toBeCloseTo(0.084, 12);
  });
});
