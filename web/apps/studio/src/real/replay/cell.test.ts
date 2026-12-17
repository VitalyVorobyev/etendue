/**
 * The replay's cell document (P24e): the panel's default is `examples/cell_table.json`, the
 * example cells read and write back unchanged, every document the panel's edits make validates
 * against `schemas/photometric_cell.schema.json` (the Rust type's), and the panel refuses what the
 * document and the CLI refuse.
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { fromDeg, fromMm, fromMs, fromUm } from "../../units";
import {
  DEFAULT_CELL,
  type PhotometricCell,
  absoluteFile,
  cellProblems,
  cellText,
  coverModelRefusal,
  defaultCoverModel,
  libraryRef,
  moveCell,
  parseCell,
  replayRefusal,
} from "./cell";
import { clearOptics, exposureOf, setExposure, setOptics, setRender, setSensor, setSurface, setTable } from "./edit";
import { schemaErrors } from "./schemaCheck";

/** The checkout (the tests run in `web/apps/studio`). */
const ROOT = resolve(process.cwd(), "../../..");
const repo = (path: string) => readFileSync(join(ROOT, path), "utf8");
const SCHEMA = JSON.parse(repo("schemas/photometric_cell.schema.json")) as Record<string, unknown>;
const EXAMPLES = ["cell_table.json", "cell_table_cover.json", "cell_closure.json", "cell_table_blur.json"];

describe("the cell document", () => {
  it("defaults to the example cell", () => {
    expect(DEFAULT_CELL).toEqual(JSON.parse(repo("examples/cell_table.json")));
  });

  it.each(EXAMPLES)("reads %s and writes it back unchanged", (name) => {
    const text = repo(`examples/${name}`);
    const cell = parseCell(text);
    expect(schemaErrors(SCHEMA, cell)).toEqual([]);
    const written = cellText(cell);
    // The same document, key for key and double for double, in the same order.
    expect(written).toBe(`${JSON.stringify(JSON.parse(text), null, 2)}\n`);
    expect(JSON.parse(written)).toEqual(JSON.parse(text));
    expect(cellProblems(cell, null)).toEqual({});
  });

  it("refuses what is not a cell of this version", () => {
    expect(() => parseCell("[]")).toThrow("JSON object");
    expect(() => parseCell('{"version": 3}')).toThrow("unsupported cell version 3");
    expect(() => parseCell('{"version": 0}')).toThrow("unsupported cell version 0");
    expect(parseCell('{"version": 2, "blur": {"floor_sigma_px": 0.4}}').version).toBe(2);
    expect(() => parseCell("{")).toThrow(SyntaxError);
  });

  it("validates every document the panel's edits make", () => {
    let cell: PhotometricCell = DEFAULT_CELL;
    const check = () => expect({ cell, errors: schemaErrors(SCHEMA, cell) }).toEqual({ cell, errors: [] });
    cell = setTable(cell, { inner_radius_m: fromMm(100), outer_radius_m: fromMm(300), power_w: 3.5 });
    check();
    cell = { ...cell, wavelength_nm: 450, lens_transmission: 0.85, ambient_radiance: 0.5 };
    check();
    cell = setOptics(cell, { f_number: 5.6, focus_distance_m: 0.4, pixel_pitch_m: fromUm(3.45) });
    check();
    cell = clearOptics(clearOptics(cell, "focus_distance_m"), "pixel_pitch_m");
    expect(cell.optics).toEqual({ f_number: 5.6 });
    cell = exposureOf(cell, "fixed");
    check();
    cell = setExposure(cell, { type: "fixed", exposure_s: fromMs(12.5) });
    check();
    cell = exposureOf(cell, "auto");
    check();
    cell = setRender(cell, { samples: 64, noise: "off" });
    check();
    cell = setSensor(cell, { pixel_pitch_m: fromUm(5.86), resolution: [1936, 1216], well_depth_e: 32000 });
    check();
    cell = setSurface(cell, {
      white_reflectance: 0.72,
      black_reflectance: 0.05,
      specular: { refractive_index: 1.5, lobe_fwhm_rad: fromDeg(30) },
      cover: {
        thickness_m: fromMm(1.6),
        refractive_index: 1.5,
        finish: { type: "anti_glare", lobe_fwhm_rad: fromDeg(20) },
      },
    });
    check();
    expect(cellProblems(cell, typeof cell.surface === "object" ? cell.surface : null)).toEqual({});
    // An edit changes only what it names.
    expect(setTable(DEFAULT_CELL, { power_w: 2 })).toEqual(DEFAULT_CELL);
  });

  it("is checked against the schema it must meet", () => {
    expect(schemaErrors(SCHEMA, { ...DEFAULT_CELL, lights: [] })).toContain("/lights: not allowed");
    expect(schemaErrors(SCHEMA, setTable(DEFAULT_CELL, { placement: "automatic" as "auto" })).length).toBeGreaterThan(
      0,
    );
    const { optics: _, ...noOptics } = DEFAULT_CELL;
    expect(schemaErrors(SCHEMA, noOptics)).toContain("/optics: required");
  });
});

describe("the panel's checks", () => {
  const surface = { white_reflectance: 0.2, black_reflectance: 0.025 };

  it("mirror the document's ranges", () => {
    expect(cellProblems(DEFAULT_CELL, surface)).toEqual({});
    const p = cellProblems(
      setRender(
        setOptics(setTable(DEFAULT_CELL, { inner_radius_m: 0.4, power_w: -1 }), { f_number: 0, focus_distance_m: 0 }),
        { bits: 17, samples: 0 },
      ),
      { white_reflectance: 0.2, black_reflectance: 0.3 },
    );
    expect(Object.keys(p).sort()).toEqual(["bits", "black", "fNumber", "focus", "outer", "power", "samples"]);
    expect(p.outer).toBe("The outer radius must be larger than the inner.");
    // A table that is off is allowed (`power_w: 0`), as the closure cell has it.
    expect(cellProblems(setTable(DEFAULT_CELL, { power_w: 0 }), surface)).toEqual({});
    // The radii's defaults count when they are left out.
    const { inner_radius_m: _, outer_radius_m: __, ...table } = DEFAULT_CELL.table;
    expect(cellProblems({ ...DEFAULT_CELL, table }, surface)).toEqual({});
    expect(cellProblems({ ...DEFAULT_CELL, table: { power_w: 2, inner_radius_m: 0.5 } }, surface).outer).toBeDefined();
    const exposure = cellProblems(
      setExposure(DEFAULT_CELL, { type: "auto", fill: 1.2, min_s: 0.1, max_s: 0.01 }),
      surface,
    );
    expect(Object.keys(exposure).sort()).toEqual(["exposureRange", "fill"]);
  });

  it("refuse the replays and cover models the CLI refuses", () => {
    expect(replayRefusal("rig_handeye")).toBeNull();
    expect(replayRefusal("rig_handeye_laserline")).toBeNull();
    expect(replayRefusal("planar_intrinsics")).toContain("cannot be replayed");
    expect(defaultCoverModel(true)).toBe("stated");
    expect(defaultCoverModel(false)).toBe("none");
    expect(coverModelRefusal("none", true, "single_cam_handeye")).toBeNull();
    expect(coverModelRefusal("stated", false, "rig_handeye")).toContain("needs a cover");
    expect(coverModelRefusal("estimate", true, "single_cam_handeye")).toContain("stated thickness only");
    expect(coverModelRefusal("stated", true, "single_cam_handeye")).toBeNull();
    expect(coverModelRefusal("estimate", true, "rig_handeye")).toBeNull();
    // A surface file not read here: the native side decides.
    expect(coverModelRefusal("stated", null, "single_cam_handeye")).toBeNull();
  });
});

describe("the cell's library files", () => {
  it("are the project's references when they are its library's", () => {
    expect(libraryRef("library/targets/eink_ed103tc2_antiglare.json")).toBe("targets/eink_ed103tc2_antiglare");
    expect(libraryRef("/data/examples/library/sensors/imx174.json")).toBe("sensors/imx174");
    expect(libraryRef("sensor.json")).toBeNull();
  });

  it("are named absolutely when the cell moves to another folder", () => {
    expect(absoluteFile("library/a.json", "/x/examples/")).toBe("/x/examples/library/a.json");
    expect(absoluteFile("/abs/a.json", "/x")).toBe("/abs/a.json");
    expect(absoluteFile("C:\\a.json", "/x")).toBe("C:\\a.json");
    const moved = moveCell(DEFAULT_CELL, "/x/examples", "/out");
    expect(moved.surface).toBe("/x/examples/library/targets/eink_ed103tc2_antiglare.json");
    expect(moved.sensor).toEqual(DEFAULT_CELL.sensor);
    expect(moveCell(DEFAULT_CELL, "/x/examples/", "/x/examples")).toBe(DEFAULT_CELL);
  });
});
