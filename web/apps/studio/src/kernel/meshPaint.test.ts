import { Mesh, MeshStandardMaterial } from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { describe, expect, it } from "vitest";

import { PAINT_ALBEDO, PAINT_ROUGHNESS, paintUnstated, statesMaterials, statesMetalness } from "./meshPaint";

/** A GLB of one triangle per entry of `materials`; `null` is a primitive without a material. */
function glb(materials: (Record<string, unknown> | null)[]): ArrayBuffer {
  const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]);
  const defs = materials.filter((m) => m !== null);
  let next = 0;
  const json = {
    asset: { version: "2.0" },
    scene: 0,
    scenes: [{ nodes: materials.map((_, i) => i) }],
    nodes: materials.map((_, i) => ({ mesh: i, name: `part${i}` })),
    meshes: materials.map((m) => ({
      primitives: [{ attributes: { POSITION: 0 }, ...(m === null ? {} : { material: next++ }) }],
    })),
    materials: defs,
    accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: "VEC3", min: [0, 0, 0], max: [1, 1, 0] }],
    bufferViews: [{ buffer: 0, byteLength: positions.byteLength }],
    buffers: [{ byteLength: positions.byteLength }],
  };
  const text = new TextEncoder().encode(JSON.stringify(json));
  const jsonLength = Math.ceil(text.length / 4) * 4;
  const out = new Uint8Array(12 + 8 + jsonLength + 8 + positions.byteLength);
  const view = new DataView(out.buffer);
  view.setUint32(0, 0x46546c67, true); // "glTF"
  view.setUint32(4, 2, true);
  view.setUint32(8, out.length, true);
  view.setUint32(12, jsonLength, true);
  view.setUint32(16, 0x4e4f534a, true); // "JSON"
  out.fill(0x20, 20, 20 + jsonLength);
  out.set(text, 20);
  view.setUint32(20 + jsonLength, positions.byteLength, true);
  view.setUint32(24 + jsonLength, 0x004e4942, true); // "BIN"
  out.set(new Uint8Array(positions.buffer), 28 + jsonLength);
  return out.buffer;
}

function materialOf(scene: { getObjectByName(name: string): unknown }, name: string): MeshStandardMaterial {
  const mesh = scene.getObjectByName(name);
  if (!(mesh instanceof Mesh) || !(mesh.material instanceof MeshStandardMaterial)) throw new Error(name);
  return mesh.material;
}

describe("a mesh's paint", () => {
  it("makes paint of what does not state its metalness, and keeps what does", async () => {
    const loaded = await new GLTFLoader().parseAsync(
      glb([
        // Stated, as the UR5e's and the ABB's meshes are: kept as the file has it.
        { pbrMetallicRoughness: { baseColorFactor: [0.2, 0.2, 0.2, 1], metallicFactor: 0, roughnessFactor: 1 } },
        // A URDF colour as the builder wrote it before: metalness unstated (glTF: 1).
        { pbrMetallicRoughness: { baseColorFactor: [0.9, 0.92, 0.93, 1] } },
        // Unstated metalness, stated roughness: the roughness is kept.
        { pbrMetallicRoughness: { roughnessFactor: 0.3 } },
        // Stated bare metal: kept.
        { pbrMetallicRoughness: { metallicFactor: 1, roughnessFactor: 0.2 } },
        // No material at all: three.js's default, metal too.
        null,
      ]),
      "",
    );
    expect(materialOf(loaded.scene, "part1").metalness).toBe(1);
    expect(materialOf(loaded.scene, "part4").metalness).toBe(1);

    paintUnstated(loaded);

    const stated = materialOf(loaded.scene, "part0");
    expect([stated.metalness, stated.roughness]).toEqual([0, 1]);
    const urdf = materialOf(loaded.scene, "part1");
    expect([urdf.metalness, urdf.roughness]).toEqual([0, PAINT_ROUGHNESS]);
    expect(urdf.color.r).toBeCloseTo(0.9, 6);
    const rough = materialOf(loaded.scene, "part2");
    expect([rough.metalness, rough.roughness]).toEqual([0, 0.3]);
    const metal = materialOf(loaded.scene, "part3");
    expect([metal.metalness, metal.roughness]).toEqual([1, 0.2]);
    const fallback = materialOf(loaded.scene, "part4");
    expect([fallback.metalness, fallback.roughness]).toEqual([0, PAINT_ROUGHNESS]);
    expect(fallback.color.toArray()).toEqual([PAINT_ALBEDO, PAINT_ALBEDO, PAINT_ALBEDO]);
  });

  it("counts a metallic-roughness texture as stating the metalness", () => {
    expect(statesMetalness({ pbrMetallicRoughness: { metallicRoughnessTexture: { index: 0 } } })).toBe(true);
    expect(statesMetalness({ pbrMetallicRoughness: { metallicFactor: 0 } })).toBe(true);
    expect(statesMetalness({})).toBe(false);
    expect(statesMetalness(undefined)).toBe(false);
  });

  it("a file states its materials with a base colour or a metalness; none, or empty ones, do not", () => {
    const of = (materials?: object[]) =>
      statesMaterials({ parser: { json: materials ? { materials } : {}, associations: new Map() } });
    expect(of([{ pbrMetallicRoughness: { baseColorFactor: [1, 0, 0, 1] } }])).toBe(true);
    expect(of([{ pbrMetallicRoughness: { baseColorTexture: { index: 0 } } }])).toBe(true);
    expect(of([{}, { pbrMetallicRoughness: { metallicFactor: 0.2 } }])).toBe(true);
    expect(of([{ name: "default" }])).toBe(false);
    expect(of(undefined)).toBe(false);
  });
});
