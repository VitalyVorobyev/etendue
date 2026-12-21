import { BoxGeometry, Group, type Material, Mesh, MeshStandardMaterial, type Object3D } from "three";
import { describe, expect, it } from "vitest";

import { STATED_MATERIALS } from "../kernel/meshPaint";
import { physicalForPreview } from "../lighting/viewFinish";
import { DEFAULT_PART_GREY, applyPartMaterial, partMaterial } from "./PartMeshes";

function part(stated: boolean) {
  const own = new MeshStandardMaterial({ color: 0xff0000, metalness: 0.9 });
  const mesh = new Mesh(new BoxGeometry(), own);
  const root = new Group().add(mesh);
  root.userData[STATED_MATERIALS] = stated;
  return { root, mesh, own };
}

describe("a part's material", () => {
  it("is a matte grey of its reflectance, the renderer's grey without one", () => {
    const m = partMaterial(0.5);
    expect([m.color.r, m.color.g, m.color.b]).toEqual([0.5, 0.5, 0.5]);
    expect([m.roughness, m.metalness]).toEqual([1, 0]);
    expect(partMaterial(undefined).color.r).toBe(DEFAULT_PART_GREY);
    expect(partMaterial(null).color.g).toBe(DEFAULT_PART_GREY);
  });
});

describe("a part's materials in the view", () => {
  it("a file that states its materials keeps them in the view; the previews see the reflectance grey", () => {
    const { root, mesh, own } = part(true);
    const grey = partMaterial(0.3);
    applyPartMaterial(root, grey, new WeakMap<Object3D, Material | Material[]>());
    expect(mesh.material).toBe(own);
    expect(mesh.castShadow && mesh.receiveShadow).toBe(true);
    const restore = physicalForPreview(root);
    expect(mesh.material).toBe(grey);
    restore();
    expect(mesh.material).toBe(own);
  });

  it("a file without materials is the reflectance grey everywhere, and a new grey replaces the old", () => {
    const { root, mesh } = part(false);
    const kept = new WeakMap<Object3D, Material | Material[]>();
    applyPartMaterial(root, partMaterial(0.3), kept);
    const grey = partMaterial(0.5);
    applyPartMaterial(root, grey, kept);
    expect(mesh.material).toBe(grey);
    physicalForPreview(root)();
    expect(mesh.material).toBe(grey);
  });
});
