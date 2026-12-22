import { BoxGeometry, DoubleSide, Group, Mesh, MeshBasicMaterial } from "three";
import { describe, expect, it } from "vitest";

import { sceneSignature } from "./sharedPreviews";

describe("sceneSignature", () => {
  const sceneOf = (material: MeshBasicMaterial) => new Group().add(new Mesh(new BoxGeometry(), material));

  it("changes with a material's version", () => {
    const material = new MeshBasicMaterial();
    const scene = sceneOf(material);
    const before = sceneSignature(scene);
    material.needsUpdate = true;
    expect(sceneSignature(scene)).not.toBe(before);
  });

  it("does not change when three.js draws a transparent double-sided material (a camera's frustum)", () => {
    const material = new MeshBasicMaterial({ transparent: true, side: DoubleSide });
    const scene = sceneOf(material);
    const before = sceneSignature(scene);
    // What the renderer does on every draw of it.
    material.needsUpdate = true;
    material.needsUpdate = true;
    expect(sceneSignature(scene)).toBe(before);
    scene.children[0]!.visible = false;
    expect(sceneSignature(scene)).not.toBe(before);
  });
});
