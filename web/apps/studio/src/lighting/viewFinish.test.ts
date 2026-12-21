import {
  BoxGeometry,
  CylinderGeometry,
  Group,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
} from "three";
import { describe, expect, it } from "vitest";

import {
  PAINT_FINISH,
  dressForView,
  dressInPaint,
  onPhysicalForPreview,
  paintFinish,
  physicalForPreview,
  physicalGeometry,
  physicalMaterial,
  smoothNormals,
  undress,
} from "./viewFinish";

describe("view finishes", () => {
  it("a preview draw sees every dressed mesh in its physical material, and the view gets its own back", () => {
    const own = new MeshStandardMaterial({ color: 0x808080 });
    const view = new MeshBasicMaterial();
    const mesh = new Mesh(new BoxGeometry(), own);
    const plain = new Mesh(new BoxGeometry(), new MeshStandardMaterial());
    const root = new Group().add(mesh, plain);
    dressForView(mesh, view);
    expect(mesh.material).toBe(view);
    expect(physicalMaterial(mesh)).toBe(own);
    // Dressing again keeps the physical material, not the view's.
    dressForView(mesh, new MeshBasicMaterial());
    expect(physicalMaterial(mesh)).toBe(own);
    dressForView(mesh, view);

    let level = 0.4;
    const off = onPhysicalForPreview(() => {
      level = 1;
      return () => {
        level = 0.4;
      };
    });
    const plainMaterial = plain.material;
    const restore = physicalForPreview(root);
    expect(mesh.material).toBe(own);
    expect(plain.material).toBe(plainMaterial);
    expect(level).toBe(1);
    restore();
    expect(mesh.material).toBe(view);
    expect(level).toBe(0.4);
    off();
    physicalForPreview(root)();
    expect(level).toBe(0.4);

    undress(mesh);
    expect(mesh.material).toBe(own);
    expect(physicalMaterial(mesh)).toBe(own);
  });

  it("paint keeps its colour under a satin clear coat, made once; metal stays as it is", () => {
    const paint = new MeshStandardMaterial({ color: 0xe5eaed, metalness: 0, roughness: 0.6 });
    const finish = paintFinish(paint) as MeshPhysicalMaterial;
    expect(finish).toBeInstanceOf(MeshPhysicalMaterial);
    expect(finish.color.equals(paint.color)).toBe(true);
    expect(finish.roughness).toBe(PAINT_FINISH.roughness);
    expect(finish.clearcoat).toBe(PAINT_FINISH.clearcoat);
    expect(paintFinish(paint)).toBe(finish);
    const metal = new MeshStandardMaterial({ metalness: 1 });
    expect(paintFinish(metal)).toBe(metal);
    const basic = new MeshBasicMaterial();
    expect(paintFinish(basic)).toBe(basic);
  });

  it("a robot's link is dressed in paint for the view, its loaded material kept for the previews", () => {
    const loaded = new MeshStandardMaterial({ color: 0xffffff, metalness: 0 });
    const link = new Group().add(new Mesh(new BoxGeometry(), loaded));
    dressInPaint(link);
    const mesh = link.children[0] as Mesh;
    expect(mesh.material).toBeInstanceOf(MeshPhysicalMaterial);
    expect(physicalMaterial(mesh as Mesh & { material: MeshStandardMaterial })).toBe(loaded);
  });

  it("smooths a robot's normals in the view only: the previews draw the geometry as loaded", () => {
    const loaded = new CylinderGeometry(1, 1, 1, 12).toNonIndexed();
    loaded.computeVertexNormals();
    const flat = loaded.getAttribute("normal").array.slice();
    const link = new Group().add(new Mesh(loaded, new MeshStandardMaterial({ metalness: 0 })));
    dressInPaint(link);
    const mesh = link.children[0] as Mesh;
    expect(mesh.geometry).not.toBe(loaded);
    expect(mesh.geometry).toBe(smoothNormals(loaded));
    // The loaded geometry's normals are untouched (an unindexed one is copied first).
    expect(loaded.getAttribute("normal").array).toEqual(flat);
    expect(mesh.geometry.getAttribute("normal").array).not.toEqual(flat);
    expect(physicalGeometry(mesh)).toBe(loaded);
    const restore = physicalForPreview(link);
    expect(mesh.geometry).toBe(loaded);
    restore();
    expect(mesh.geometry).toBe(smoothNormals(loaded));
  });
});
