import { describe, expect, it } from "vitest";

import { MATERIAL_LIBRARY, lookFor } from "./displayMaterials";

describe("the display material library", () => {
  it("finds a look by a material's name, whatever its case, copy suffix or spelling", () => {
    expect(lookFor("aluminium_extrusion")).toBe(MATERIAL_LIBRARY.aluminium_extrusion);
    expect(lookFor("Aluminum_Extrusion.001")).toBe(MATERIAL_LIBRARY.aluminium_extrusion);
    expect(lookFor(" opal_diffuser ")).toBe(MATERIAL_LIBRARY.opal_diffuser);
  });

  it("takes the longest library name a material's name starts with", () => {
    expect(lookFor("aluminium_anodised_black_ring")).toBe(MATERIAL_LIBRARY.aluminium_anodised_black);
    expect(lookFor("stainless_m6")).toBe(MATERIAL_LIBRARY.stainless);
  });

  it("leaves an unknown name to the file's own material", () => {
    expect(lookFor("urdf_material")).toBeNull();
    expect(lookFor("")).toBeNull();
  });

  it("names every material the parts section of the book lists", () => {
    for (const name of [
      "aluminium_extrusion",
      "aluminium_anodised_black",
      "steel_powder_coat_grey",
      "steel_powder_coat_white",
      "stainless",
      "ptfe_panel",
      "opal_diffuser",
      "rubber",
      "polycarbonate_clear",
      "pcb",
      "led",
      "cable",
      "plastic_dark",
    ]) {
      expect([name, lookFor(name) !== null]).toEqual([name, true]);
    }
  });
});
