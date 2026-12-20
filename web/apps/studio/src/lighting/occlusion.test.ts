import {
  BufferGeometry,
  Float32BufferAttribute,
  Group,
  Line,
  LineBasicMaterial,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  PerspectiveCamera,
  PlaneGeometry,
  Points,
} from "three";
import { describe, expect, it } from "vitest";

import { hideNonOccluders, isNonOccluder } from "./occluders";
import { sameKey, viewKey } from "./viewChange";

describe("what casts the 3-D view's ambient occlusion", () => {
  it("is opaque surfaces with normals, not drawings", () => {
    const opaque = new Mesh(new PlaneGeometry(), new MeshStandardMaterial());
    const fan = new Mesh(new PlaneGeometry(), new MeshBasicMaterial({ transparent: true, depthWrite: false }));
    const face = new Mesh(new PlaneGeometry(), new MeshBasicMaterial({ transparent: true, opacity: 0.12 }));
    const handle = new Mesh(new PlaneGeometry(), new MeshBasicMaterial({ depthTest: false }));
    const unlit = new BufferGeometry().setAttribute(
      "position",
      new Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0], 3),
    );
    const bare = new Mesh(unlit, new MeshBasicMaterial());
    expect(isNonOccluder(opaque)).toBe(false);
    expect(isNonOccluder(fan)).toBe(true);
    expect(isNonOccluder(face)).toBe(true);
    expect(isNonOccluder(handle)).toBe(true);
    // Without normals the occlusion would read a zero normal as fully occluded.
    expect(isNonOccluder(bare)).toBe(true);
    expect(isNonOccluder(new Line(new BufferGeometry(), new LineBasicMaterial()))).toBe(true);
    expect(isNonOccluder(new Points())).toBe(true);
    expect(isNonOccluder(new Group())).toBe(false);
  });

  it("hides the drawings for the depth pass and returns them to show again", () => {
    const root = new Group();
    const wall = new Mesh(new PlaneGeometry(), new MeshStandardMaterial());
    const outline = new Line(new BufferGeometry(), new LineBasicMaterial());
    const hiddenAlready = new Line(new BufferGeometry(), new LineBasicMaterial());
    hiddenAlready.visible = false;
    root.add(wall, outline, hiddenAlready);
    const hidden = hideNonOccluders(root);
    expect(hidden).toEqual([outline]);
    expect(outline.visible).toBe(false);
    expect(wall.visible).toBe(true);
  });
});

describe("whether the view's depth changed", () => {
  it("changes with the camera, a placement, a geometry or a material, and only then", () => {
    const root = new Group();
    const camera = new PerspectiveCamera();
    const mesh = new Mesh(new PlaneGeometry(), new MeshStandardMaterial());
    root.add(mesh);
    const key = () => {
      root.updateMatrixWorld(true);
      camera.updateMatrixWorld(true);
      return viewKey(root, camera);
    };
    let last = key();
    // A material recompiled covers the same pixels.
    mesh.material.needsUpdate = true;
    expect(sameKey(last, key())).toBe(true);
    expect(sameKey(null, last)).toBe(false);
    expect(sameKey(last, key())).toBe(true);
    const changes = [
      () => camera.position.set(0, 0, 1),
      () => mesh.position.set(0.001, 0, 0),
      () => (mesh.geometry = new PlaneGeometry()),
      () => (mesh.material = new MeshStandardMaterial()),
      () => (mesh.material.transparent = true),
      () => root.add(new Mesh(new PlaneGeometry(), new MeshStandardMaterial())),
      () => (mesh.visible = false),
    ];
    for (const change of changes) {
      change();
      const next = key();
      expect(sameKey(last, next)).toBe(false);
      last = next;
    }
  });
});
