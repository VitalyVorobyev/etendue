import { describe, expect, it } from "vitest";

import { recommendedRinggridForDevice, ringgridMarkerCount, targetFitsDevice } from "./einkDevices";
import { ringgridExtentM } from "./ringgrid";

describe("ring grids on a reader's display", () => {
  it("sizes every preset to fit every reader's display", () => {
    for (const id of [
      "pocketbook_inkpad_lite",
      "pocketbook_inkpad4",
      "pocketbook_era",
      "pocketbook_verse_pro",
    ] as const) {
      for (const profile of ["coarse", "standard", "dense", "fine"] as const) {
        const board = recommendedRinggridForDevice(id, profile);
        const extent = ringgridExtentM(board);
        const fit = targetFitsDevice(extent, id);
        expect(fit.fits, `${id} ${profile}`).toBe(true);
        expect(fit.marginMm![0]).toBeGreaterThanOrEqual(4);
        expect(fit.marginMm![1]).toBeGreaterThanOrEqual(4);
      }
    }
  });

  it("counts a hex grid's markers as ringgrid lays them out", () => {
    // Which rows are long depends on the row count and on the columns: 4 + 3 + 4, and 2 + 3 + 2.
    expect(ringgridMarkerCount({ rows: 3, long_row_cols: 4, lattice: "hex" })).toBe(11);
    expect(ringgridMarkerCount({ rows: 3, long_row_cols: 3, lattice: "hex" })).toBe(7);
    expect(ringgridMarkerCount({ rows: 3, long_row_cols: 4, lattice: "rect" })).toBe(12);
  });
});
