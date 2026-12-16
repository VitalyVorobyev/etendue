import { describe, expect, it } from "vitest";

import { DEFAULT_LAYOUT, defaultLayout, fitGrid, parseLayout, tileImage, toggleFocus } from "./wallLayout";

describe("simulate layout", () => {
  it("reads what was stored, the default for anything else", () => {
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout("not json")).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout('{"orientation":"vertical","left":false}')).toEqual({
      orientation: "vertical",
      left: false,
      right: true,
    });
    expect(parseLayout('{"orientation":"diagonal"}').orientation).toBe("horizontal");
  });

  it("a browser starts with the settings panel folded, a stored choice wins", () => {
    expect(defaultLayout(true).left).toBe(true);
    expect(defaultLayout(false).left).toBe(false);
    expect(parseLayout(null, defaultLayout(false)).left).toBe(false);
    expect(parseLayout('{"left":true}', defaultLayout(false)).left).toBe(true);
  });

  it("a tile's image is as large as its cell allows at its aspect", () => {
    // Two columns, one row in 1000 × 500: cells 488 wide, 449 tall after the chrome.
    const img = tileImage({ width: 1000, height: 500 }, 2, 1, 4 / 3)!;
    expect(img.height).toBeLessThanOrEqual(500 - 16 - 35);
    expect(Math.abs(img.width / img.height - 4 / 3)).toBeLessThan(0.01);
    expect(tileImage(null, 2, 1, 4 / 3)).toBeNull();
  });

  it("a click on a tile shows it alone, another shows them all", () => {
    expect(toggleFocus(null, "cam0")).toBe("cam0");
    expect(toggleFocus("cam0", "cam0")).toBeNull();
    expect(toggleFocus("cam0", "cam1")).toBe("cam1");
  });

  it("without a measured box: a row of up to three, then two rows", () => {
    expect(fitGrid(1, null)).toEqual({ cols: 1, rows: 1 });
    expect(fitGrid(3, null)).toEqual({ cols: 3, rows: 1 });
    expect(fitGrid(6, null)).toEqual({ cols: 3, rows: 2 });
    expect(fitGrid(0, null)).toEqual({ cols: 1, rows: 1 });
  });

  it("six cameras in a wide pane take 3 × 2, in a tall one 2 × 3", () => {
    expect(fitGrid(6, { width: 900, height: 520 })).toEqual({ cols: 3, rows: 2 });
    expect(fitGrid(6, { width: 520, height: 900 })).toEqual({ cols: 2, rows: 3 });
    expect(fitGrid(3, { width: 900, height: 300 })).toEqual({ cols: 3, rows: 1 });
    expect(fitGrid(3, { width: 300, height: 900 })).toEqual({ cols: 1, rows: 3 });
  });
});
