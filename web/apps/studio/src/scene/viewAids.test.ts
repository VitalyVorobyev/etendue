import { afterEach, describe, expect, it } from "vitest";

import { DEFAULT_AIDS, setViewAids, viewAids } from "./viewAids";

describe("the view aids", () => {
  afterEach(() => setViewAids(DEFAULT_AIDS));

  it("are all off at first, with the 150 mm keep-out", () => {
    expect(viewAids()).toEqual({ annotations: false, section: false, envelope: false, envelopeRadius: 0.15 });
  });

  it("change only what is asked", () => {
    setViewAids({ section: true });
    expect(viewAids()).toEqual({ ...DEFAULT_AIDS, section: true });
  });

  it("keep the envelope's radius within 20 mm and 1 m", () => {
    setViewAids({ envelopeRadius: 0.001 });
    expect(viewAids().envelopeRadius).toBe(0.02);
    setViewAids({ envelopeRadius: 5 });
    expect(viewAids().envelopeRadius).toBe(1);
    setViewAids({ envelopeRadius: Number.NaN });
    expect(viewAids().envelopeRadius).toBe(0.15);
  });
});
