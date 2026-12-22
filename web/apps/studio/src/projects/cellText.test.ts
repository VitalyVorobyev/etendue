import { describe, expect, it } from "vitest";

import { contentsText, resultText } from "./cellText";

describe("a cell's facts", () => {
  it("counts what the scene holds and leaves out what it has none of", () => {
    expect(contentsText({ cameras: 6, lasers: 6, lights: 1, target: "ringgrid" })).toBe(
      "6 cameras · 6 lasers · 1 light · ring grid",
    );
    expect(contentsText({ cameras: 1, lasers: 0, lights: 0, target: null })).toBe("1 camera");
  });

  it("says what the dataset has, as far as it goes", () => {
    const r = { cell: "c", image: null, images: 36, features: null, reprojectionPx: null };
    expect(resultText(r)).toBe("36 images");
    expect(resultText({ ...r, features: 3626, reprojectionPx: 0.0563 })).toBe(
      "36 images · 3,626 features found · reprojection 0.056 px",
    );
  });
});
