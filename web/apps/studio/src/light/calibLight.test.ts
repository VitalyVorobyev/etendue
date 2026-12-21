/**
 * The Light workspace's pure logic: the frame's address, the browser's server, and the mapping of
 * calib-light's score. The fixture is a real answer of `calib-light-server` 0.3.1 to the shell's
 * station files for `examples/ringgrid_cover_ur5e` with physical optics (the shell's live test,
 * `src-tauri/src/calib_light/live_tests.rs`), trimmed to the fields the studio reads.
 */

import { describe, expect, it } from "vitest";

import answer from "./fixtures/score_ringgrid_cover.json";
import { browserServer, frameUrl, mapScore, weakest } from "./calibLight";

describe("frameUrl", () => {
  it("opens calib-light's pages on the Station tab", () => {
    expect(frameUrl("http://127.0.0.1:52071")).toBe("http://127.0.0.1:52071/?tab=station");
    expect(frameUrl("http://127.0.0.1:52071/")).toBe("http://127.0.0.1:52071/?tab=station");
    expect(frameUrl("http://localhost:3030", "studio")).toBe("http://localhost:3030/?tab=studio");
  });
});

describe("browserServer", () => {
  it("takes an http(s) address and nothing else", () => {
    expect(browserServer(undefined)).toBeNull();
    expect(browserServer("")).toBeNull();
    expect(browserServer("not a url")).toBeNull();
    expect(browserServer("file:///tmp/x")).toBeNull();
    expect(browserServer("http://127.0.0.1:3030/")).toBe("http://127.0.0.1:3030");
    expect(browserServer("https://lab.example:8443")).toBe("https://lab.example:8443");
  });
});

describe("mapScore", () => {
  it("reads a real answer: overall, by capture and by camera", () => {
    const p = mapScore(answer);
    expect(p.overall.whole).toBe(765);
    expect(p.overall.share).toBeCloseTo(0.96094, 5);
    expect(p.overall.found / p.overall.whole).toBeCloseTo(p.overall.share!, 9);
    expect(p.captures.map((c) => c.capture)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8]);
    expect(p.captures[0]!.whole).toBe(85);
    expect(p.captures[0]!.share).toBeCloseTo(82.8121 / 85, 4);
    expect(p.cameras).toHaveLength(1);
    expect(p.cameras[0]).toMatchObject({ camera: "cam", whole: 765 });
    expect(p.viewsLost).toBe(0);
    expect(p.outsideValidated).toEqual(["radiant power 4.0 W (validated: 6.9–40 W)"]);
    expect(p.notes).toEqual(["camera `cam`: no fitted lens, the scene's blurs it"]);
    expect(p.ms).toBeGreaterThan(0);
    expect(weakest(p)?.share).toBe(Math.min(...p.captures.map((c) => c.share!)));
  });

  it("pools the cameras of a capture and sorts the captures", () => {
    const p = mapScore({
      score: { whole: 30, expected_yield: 0.5, views_lost: 1 },
      views: [
        { pose: 2, prediction: { camera: "b", whole: 10, expected_found: 10 } },
        { pose: 0, prediction: { camera: "a", whole: 10, expected_found: 5 } },
        { pose: 0, prediction: { camera: "b", whole: 10, expected_found: 0 } },
      ],
    });
    expect(p.captures).toEqual([
      { capture: 0, found: 5, whole: 20, share: 0.25 },
      { capture: 2, found: 10, whole: 10, share: 1 },
    ]);
    expect(p.cameras.map((c) => [c.camera, c.share])).toEqual([
      ["a", 0.5],
      ["b", 0.5],
    ]);
    expect(p.viewsLost).toBe(1);
    expect(p.outsideValidated).toEqual([]);
    expect(weakest(p)?.capture).toBe(0);
  });

  it("has no share without a marker wholly in view", () => {
    const p = mapScore({ score: { whole: 0, expected_yield: 0 }, views: [] });
    expect(p.overall).toEqual({ found: 0, whole: 0, share: null });
    expect(weakest(p)).toBeNull();
  });

  it("refuses what is not an answer", () => {
    expect(() => mapScore(null)).toThrow(/not an object/);
    expect(() => mapScore({ score: {} })).toThrow(/no score or views/);
    expect(() => mapScore({ score: { whole: 1, expected_yield: 1 }, views: [{ pose: "x" }] })).toThrow(/pose/);
  });
});
