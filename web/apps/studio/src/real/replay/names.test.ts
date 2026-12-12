import { describe, expect, it } from "vitest";

import { keptName, nameProblem } from "./names";

describe("a replay's name", () => {
  it("is a folder name the shell takes", () => {
    for (const ok of ["table", "table-125_350.b", "A1", "x".repeat(64), "CONSOLE", "COM0", "COM10", "nul_2"]) {
      expect(nameProblem(ok)).toBeNull();
    }
    for (const bad of ["", ".x", "..", "trailing.", "a/b", "a\\b", "a b", "x".repeat(65)]) {
      expect(nameProblem(bad)).toContain("neither starting nor ending with a dot");
    }
    for (const device of ["CON", "con", "Nul.json", "aux.x.y", "COM1", "lpt9.txt", "prn"]) {
      expect(nameProblem(device)).toContain("device name on Windows");
    }
  });

  it("is a kept replay's in any case", () => {
    const kept = ["Table", "closure"];
    for (const name of ["table", "TABLE", "Table"]) expect(keptName(name, kept)).toBe("Table");
    expect(keptName("table2", kept)).toBeNull();
  });
});
