import type { LightField } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { irradiance } from "../../units";
import { bestView, wallsShare } from "./lightField";

const spread = (x: number) => ({ min: x, median: x, max: x });

function field(camera: string, target: string, samples: number, direct: number, walls: number): LightField {
  return {
    camera,
    target,
    contrast_unveiled: 30,
    view: {
      samples,
      irradiance: {
        points: 25,
        direct: spread(direct),
        walls: spread(walls),
        ambient: 0,
        total: spread(direct + walls),
      },
      veil: { strips: spread(0), walls: spread(0.07), ambient: spread(0), total: spread(0.07) },
      white: spread(2),
      black: spread(0.07),
      contrast: spread(15),
    },
  };
}

describe("the light read-out", () => {
  it("takes the target a camera sees most of", () => {
    const views = [field("a", "small", 10, 1, 1), field("a", "big", 200, 3, 1), field("b", "big", 5, 1, 0)];
    expect(bestView(views, "a")?.target).toBe("big");
    expect(bestView(views, "c")).toBeNull();
    expect(bestView([{ ...views[0]!, view: null }], "a")).toBeNull();
  });

  it("splits the irradiance between the lights and the walls", () => {
    expect(wallsShare(field("a", "t", 1, 0, 11.3))).toBe(1);
    expect(wallsShare(field("a", "t", 1, 3, 1))).toBeCloseTo(0.25, 12);
    expect(wallsShare(field("a", "t", 1, 0, 0))).toBeNull();
  });

  it("writes an irradiance to three figures", () => {
    expect(irradiance(0)).toBe("0 W/m²");
    expect(irradiance(0.01234)).toBe("0.012 W/m²");
    expect(irradiance(1.234)).toBe("1.23 W/m²");
    expect(irradiance(11.27)).toBe("11.3 W/m²");
    expect(irradiance(234.5)).toBe("235 W/m²");
    expect(irradiance(Number.NaN)).toBe("—");
  });
});
