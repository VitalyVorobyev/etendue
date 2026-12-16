import { describe, expect, it } from "vitest";

import { parseFeatures } from "./detections";

describe("detections", () => {
  it("reads the pixels of every view by capture and camera", () => {
    const text = JSON.stringify({
      captures: [
        {
          id: "c0",
          views: [
            { camera: "cam0", points: [{ point: [0, 0], pixel: [10.5, 20] }, { point: [1, 0] }] },
            { camera: "cam1", points: [] },
          ],
        },
      ],
    });
    const d = parseFeatures(text);
    expect(d.get("c0/cam0")).toEqual([[10.5, 20]]);
    expect(d.get("c0/cam1")).toEqual([]);
    expect(d.get("c1/cam0")).toBeUndefined();
  });
});
