import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import type { FileSource } from "../../io/source";
import {
  NO_OVERRIDES,
  documentFor,
  litScene,
  photometricDoc,
  photometricDocs,
  previewRequest,
  sameJoints,
} from "./preview";

const DOC = JSON.stringify({
  exposure: { type: "fixed", exposure_s: 0.02 },
  bits: 8,
  gain_dn_per_electron: 0.0078,
  laser_frame: { exposure_s: 9e-5, gain: 4 },
  blur: { a: {}, b: {} },
});

describe("photometric documents", () => {
  it("reads what the studio shows of one, and refuses what is not one", () => {
    expect(photometricDoc("p.json", "/x/p.json", DOC)).toEqual({
      name: "p.json",
      path: "/x/p.json",
      exposureS: 0.02,
      gainDnPerElectron: 0.0078,
      bits: 8,
      laserFrame: { exposureS: 9e-5, gain: 4 },
      cameras: ["a", "b"],
    });
    const auto = photometricDoc("q.json", "q.json", JSON.stringify({ exposure: { type: "auto", min_s: 0, max_s: 1 } }));
    expect(auto).toMatchObject({ exposureS: null, gainDnPerElectron: null, laserFrame: null, cameras: [] });
    expect(photometricDoc("r.json", "r.json", "{")).toBeNull();
    expect(photometricDoc("s.json", "s.json", "{}")).toBeNull();
  });

  it("lists a folder's documents by name, with absolute paths", async () => {
    const files: Record<string, string> = { "photometric_b.json": DOC, "photometric.json": DOC, "scene.json": "{}" };
    const source: FileSource = {
      name: "test",
      has: (p) => p in files,
      readText: (p) => (p in files ? Promise.resolve(files[p]!) : Promise.reject(new Error(p))),
      url: (p) => p,
      absolute: (p) => `/proj/${p}`,
      list: () => Promise.resolve(Object.keys(files).sort()),
    };
    const docs = await photometricDocs(source, "");
    expect(docs.map((d) => [d.name, d.path])).toEqual([
      ["photometric.json", "/proj/photometric.json"],
      ["photometric_b.json", "/proj/photometric_b.json"],
    ]);
  });

  it("chooses the document naming the cell's cameras", () => {
    const doc = (name: string, cameras: string[]) => ({ ...photometricDoc(name, name, DOC)!, cameras });
    const docs = [doc("none.json", []), doc("more.json", ["a", "b", "c"]), doc("exact.json", ["a", "b"])];
    expect(documentFor(docs, ["a", "b"])?.name).toBe("exact.json");
    expect(documentFor(docs, ["a", "c"])?.name).toBe("more.json");
    expect(documentFor(docs, ["z"])?.name).toBe("none.json");
    expect(documentFor(docs.slice(1), ["z"])).toBeNull();
  });
});

describe("the request", () => {
  const scene = {
    lights: [
      { id: "l1", power_w: 4 },
      { id: "l2", power_w: 2 },
    ],
  } as unknown as SceneSpec;

  it("applies the lights: off leaves the scene, a power replaces it", () => {
    expect(litScene(scene, {})).toBe(scene);
    expect(litScene(scene, { l1: "off", l2: 3 }).lights).toEqual([{ id: "l2", power_w: 3 }]);
  });

  it("is one capture at the joints, with only the overrides set", () => {
    const document = photometricDoc("p.json", "/proj/p.json", DOC)!;
    const request = previewRequest({
      scene,
      origin: "/proj/cell/scene.json",
      dt: 0.01,
      robots: ["r1"],
      joints: [[1, 2, 3]],
      output: "/proj/datasets/_preview/cell",
      document,
      overrides: { ...NO_OVERRIDES, laserGain: 2 },
      quality: "final",
    });
    expect(request.photometric).toEqual({ document: "/proj/p.json", laserGain: 2 });
    expect(request.samples).toBe(256);
    expect(request.scenario.steps).toEqual([
      { type: "ptp_joints", robot: "r1", q: [1, 2, 3], speed_scale: 1 },
      { type: "capture", id: "preview" },
    ]);
  });

  it("knows the pose by its joints", () => {
    expect(sameJoints([[1, 2]], [[1, 2 + 1e-12]])).toBe(true);
    expect(sameJoints([[1, 2]], [[1, 2.001]])).toBe(false);
    expect(sameJoints([[1, 2]], [])).toBe(false);
  });
});
