/**
 * Gate G23.4 (P23): one home for units. Every figure with a unit goes through `./units`; no file
 * formats a number and appends a unit by hand, or keeps its own degree constant or unit helper.
 */

import { describe, expect, it } from "vitest";

import { deg, metres, mm, mW, percent, px, seconds, um, us, withUnit } from "./units";

const sources = import.meta.glob(["./**/*.ts", "./**/*.tsx", "!./**/*.test.ts", "!./**/*.d.ts", "!./units.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

function offenders(pattern: RegExp): string[] {
  return Object.entries(sources).flatMap(([path, text]) => [...text.matchAll(pattern)].map((m) => `${path}: ${m[0]}`));
}

describe("units", () => {
  it("formats SI values in the studio's display units", () => {
    expect(mm(0.0254)).toBe("25.4 mm");
    expect(mm(0.5, 0)).toBe("500 mm");
    expect(um(3.45e-6)).toBe("3.5 µm");
    expect(metres(1.23456)).toBe("1.235 m");
    expect(deg(Math.PI / 4)).toBe("45.0°");
    expect(px(0.0505, 4)).toBe("0.0505 px");
    expect(seconds(12.5)).toBe("12.50 s");
    expect(us(250e-6)).toBe("250 µs");
    expect(mW(0.005)).toBe("5 mW");
    expect(percent(0.123, 1)).toBe("12.3 %");
  });

  it("shows no sign on a zero and a dash for what is not a number", () => {
    expect(mm(-1e-6)).toBe("0.0 mm");
    expect(px(Number.NaN)).toBe("—");
    expect(withUnit(Number.POSITIVE_INFINITY, 1, "mm")).toBe("—");
  });

  it("is the only place a unit is appended to a number", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    const unit = /toFixed\([0-9a-z]+\)\}[  ]?(mm|µm|px|°|s|ms|µs|m|nm|mW|W|%)(?![A-Za-z0-9_²³])/g;
    expect(offenders(unit)).toEqual([]);
    expect(offenders(/const DEG = /g)).toEqual([]);
    expect(offenders(/const (mm|um|us|px|deg) = \(/g)).toEqual([]);
  });
});
