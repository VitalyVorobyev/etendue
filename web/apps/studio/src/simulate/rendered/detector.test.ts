import { describe, expect, it } from "vitest";

import type { DefaultDetector, DetectorSection } from "../../kernel/native";
import { detectorText, numberSettings, withCentres, withRefiner, withStrategy, withUnmatched } from "./detector";

const thresholds = { chess: 15, radon: 0.28 };
const board: DefaultDetector = {
  kind: "charuco",
  settings: { chess_corners: { refiner: { radon_locator: {} } } },
  cornersOnly: false,
  thresholds,
};
const rings: DefaultDetector = {
  kind: "ringgrid",
  settings: { ringgrid: { center_method: "ellipse" } },
  cornersOnly: false,
  thresholds,
};
const number = (target: DefaultDetector, section: DetectorSection, name: string) =>
  numberSettings(target, section).find((n) => n.name === name)!;

describe("detector settings", () => {
  it("a number is set and left to the default again", () => {
    const set = number(board, board.settings, "search distance").set(2);
    expect(set).toEqual({ chess_corners: { refiner: { radon_locator: { max_distance_px: 2 } } } });
    expect(number(board, set, "search distance").set(null)).toEqual(board.settings);
    expect(number(rings, rings.settings, "minimum confidence").set(0.17)).toEqual({
      ringgrid: { center_method: "ellipse", min_confidence: 0.17 },
    });
  });

  it("Radon keeps only what it takes, and its own threshold", () => {
    const chess = number(board, board.settings, "response threshold").set(20);
    const radon = withStrategy(chess, "radon");
    expect(radon).toEqual({ chess_corners: { strategy: "radon" } });
    expect(number(board, radon, "response threshold").fallback).toBe(0.28);
    const saddle = withRefiner(board.settings, "saddle_point");
    expect(withStrategy(saddle, "radon").chess_corners?.refiner).toEqual({ saddle_point: {} });
  });

  it("choices of a refiner go with it", () => {
    const kept = withUnmatched(board.settings, "keep_chess");
    expect(kept.chess_corners?.refiner).toEqual({ radon_locator: { on_unmatched: "keep_chess" } });
    const other = withRefiner(kept, "center_of_mass");
    expect(other.chess_corners?.refiner).toEqual({ center_of_mass: {} });
    expect(withUnmatched(other, "keep_chess")).toBe(other);
    expect(withRefiner(other, null)).toEqual({ chess_corners: {} });
  });

  it("a detector that takes only the corner settings has no numbers", () => {
    expect(numberSettings({ ...board, cornersOnly: true }, board.settings)).toEqual([]);
  });

  it("is said in a few words", () => {
    expect(detectorText(board, board.settings)).toBe("ChESS + Radon locator");
    expect(detectorText(rings, number(rings, withCentres({}, "photometric"), "minimum confidence").set(0.1))).toBe(
      "photometric centres, minimum confidence 0.1",
    );
  });
});
