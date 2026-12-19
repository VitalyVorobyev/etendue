import { describe, expect, it } from "vitest";

import type { FileSource } from "../../io/source";
import {
  type CellDocs,
  cellDocs,
  docOptions,
  documentFor,
  photometricDoc,
  photometricDocs,
  resolveDocument,
} from "./documents";

const DOC = JSON.stringify({
  exposure: { type: "fixed", exposure_s: 0.02 },
  bits: 8,
  gain_dn_per_electron: 0.0078,
  laser_frame: { exposure_s: 9e-5, gain: 4 },
  blur: { a: {}, b: {} },
});

/** A source of `files` (by path) that lists folders and knows absolute paths under `/proj`. */
function sourceOf(files: Record<string, string>): FileSource {
  return {
    name: "test",
    has: (p) => p in files,
    readText: (p) => (p in files ? Promise.resolve(files[p]!) : Promise.reject(new Error(p))),
    url: (p) => p,
    absolute: (p) => `/proj/${p}`,
    list: (dir) => {
      const prefix = dir === "" ? "" : `${dir}/`;
      return Promise.resolve(
        Object.keys(files)
          .filter((p) => p.startsWith(prefix) && !p.slice(prefix.length).includes("/"))
          .map((p) => p.slice(prefix.length))
          .sort(),
      );
    },
  };
}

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
      wavelengthNm: null,
      blur: { a: {}, b: {} },
      optics: {},
    });
    const auto = photometricDoc("q.json", "q.json", JSON.stringify({ exposure: { type: "auto", min_s: 0, max_s: 1 } }));
    expect(auto).toMatchObject({ exposureS: null, gainDnPerElectron: null, laserFrame: null, cameras: [] });
    expect(photometricDoc("r.json", "r.json", "{")).toBeNull();
    expect(photometricDoc("s.json", "s.json", "{}")).toBeNull();
  });

  it("lists a folder's documents by name, with absolute paths", async () => {
    const source = sourceOf({ "photometric_b.json": DOC, "photometric.json": DOC, "scene.json": "{}" });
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

  it("takes the cell's own document over the project's, and a chosen one over both", async () => {
    const one = (cameras: string[]) =>
      JSON.stringify({ exposure: { type: "auto" }, blur: Object.fromEntries(cameras.map((c) => [c, {}])) });
    const source = sourceOf({
      "photometric_405nm.json": one(["a", "b"]),
      "photometric_525nm.json": one(["a", "b"]),
      "cells/green/photometric.json": one(["a", "b"]),
      "cells/green/scene.json": "{}",
      "cells/blue/scene.json": "{}",
    });
    const green = await cellDocs(source, "", "cells/green");
    expect(green.cell).toMatchObject({
      name: "cells/green/photometric.json",
      path: "/proj/cells/green/photometric.json",
    });
    expect(green.project.map((d) => d.name)).toEqual(["photometric_405nm.json", "photometric_525nm.json"]);
    // The cell's own wins: the project's two name the same cameras, and the first would be taken.
    expect(resolveDocument(green, ["a", "b"], null)).toMatchObject({
      doc: { name: "cells/green/photometric.json" },
      why: "cell",
    });
    expect(resolveDocument(green, ["a", "b"], "photometric_405nm.json")).toMatchObject({
      doc: { name: "photometric_405nm.json" },
      why: "chosen",
    });
    // A name no longer there falls back.
    expect(resolveDocument(green, ["a", "b"], "gone.json")?.why).toBe("cell");
    expect(docOptions(green).map((o) => o.label)).toEqual([
      "photometric.json (the cell's)",
      "photometric_405nm.json",
      "photometric_525nm.json",
    ]);

    // Without one, the project's by the cameras; with none that fits, none.
    const blue = await cellDocs(source, "", "cells/blue");
    expect(blue.cell).toBeNull();
    expect(resolveDocument(blue, ["a", "b"], null)).toMatchObject({
      doc: { name: "photometric_405nm.json" },
      why: "cameras",
    });
    const none: CellDocs = { cell: null, project: [] };
    expect(resolveDocument(none, ["a"], null)).toBeNull();
    // A scene that is not a cell of the project has only the project's.
    expect((await cellDocs(source, "", null)).cell).toBeNull();
  });
});
