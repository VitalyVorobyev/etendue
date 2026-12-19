import type { CameraSpec, OpticsSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import {
  type BlurDoc,
  NO_BLUR_DOC,
  OPTICS_FIELDS,
  effectiveOptics,
  isBlurred,
  isOverridden,
  previewSettings,
  resetOptics,
  seedOptics,
  setBlur,
  setFloor,
  setOptics,
} from "./model";

const pose = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };
const OWN: OpticsSpec = {
  focus_distance_m: 0.2,
  lens: { f_number: 4, focal_length_m: 0.025 },
  sensor: { pixel_pitch_m: 5.86e-6 },
  tilt_rad: [0.05, -0.01],
};
const base = {
  id: "c",
  parent: "rig",
  parent_se3_self: pose,
  resolution: [1280, 1024],
  params: {
    projection: { type: "pinhole" },
    distortion: { type: "none" },
    sensor: { type: "scheimpflug", tilt_x: 0.05, tilt_y: -0.01 },
    intrinsics: { fx: 4266, fy: 4266, cx: 640, cy: 512 },
  },
};
const plain = base as unknown as CameraSpec;
const stated = { ...base, optics: OWN } as unknown as CameraSpec;

describe("blur edits", () => {
  it("turns blur on with the camera's own optics, and off again", () => {
    const on = setBlur(NO_BLUR_DOC, stated, true);
    expect(on.blur).toEqual({ c: {} });
    expect(on.optics).toEqual({});
    expect(isBlurred(on, "c")).toBe(true);
    expect(effectiveOptics(on, stated)).toEqual(OWN);
    expect(setBlur(on, stated, false).blur).toEqual({});
  });

  it("seeds stated optics from the pinhole and its tilt where none exist", () => {
    const on = setBlur(NO_BLUR_DOC, plain, true);
    const seed = seedOptics(plain);
    expect(on.optics.c).toEqual(seed);
    expect(seed.tilt_rad).toEqual([0.05, -0.01]);
    expect(seed.lens.focal_length_m).toBeCloseTo(4266 * 5.86e-6, 12);
    expect(seedOptics(plain, 0.42).focus_distance_m).toBe(0.42);
    expect(setBlur(NO_BLUR_DOC, plain, true, 0.55).optics.c?.focus_distance_m).toBe(0.55);
    // A document that already states them keeps them.
    const doc: BlurDoc = { ...NO_BLUR_DOC, optics: { c: OWN } };
    expect(setBlur(doc, plain, true).optics.c).toBe(OWN);
  });

  it("sets the floor, clamped at 0, and drops it at 0", () => {
    const on = setBlur(NO_BLUR_DOC, stated, true);
    expect(setFloor(on, "c", 0.4).blur.c).toEqual({ floor_sigma_px: 0.4 });
    expect(setFloor(setFloor(on, "c", 0.4), "c", -1).blur.c).toEqual({});
    expect(setFloor(NO_BLUR_DOC, "c", 1)).toBe(NO_BLUR_DOC);
  });

  it("overrides a stated camera's optics in the blur, and resets to the camera", () => {
    const on = setBlur(NO_BLUR_DOC, stated, true);
    const f = OPTICS_FIELDS.find((x) => x.key === "f_number")!;
    const over = setOptics(on, stated, f.set(OWN, 8));
    expect(over.blur.c?.optics?.lens.f_number).toBe(8);
    expect(over.optics).toEqual({});
    expect(isOverridden(over, "c")).toBe(true);
    expect(effectiveOptics(over, stated)?.lens.f_number).toBe(8);
    const back = resetOptics(over, stated);
    expect(isOverridden(back, "c")).toBe(false);
    expect(effectiveOptics(back, stated)).toEqual(OWN);
  });

  it("states a camera without optics in the document's `optics`, never in the blur entry", () => {
    const on = setBlur(NO_BLUR_DOC, plain, true);
    const focus = OPTICS_FIELDS.find((x) => x.key === "focus")!;
    const edited = setOptics(on, plain, focus.set(on.optics.c!, 0.5));
    expect(edited.optics.c?.focus_distance_m).toBe(0.5);
    expect(edited.blur.c).toEqual({});
    expect(resetOptics(edited, plain).optics).toEqual({});
  });

  it("converts display units: tilt in degrees, the pupil in mm", () => {
    const tilt = OPTICS_FIELDS.find((x) => x.key === "tilt_x")!;
    expect(tilt.get(OWN) * tilt.scale).toBeCloseTo(2.8648, 3);
    expect(tilt.set(OWN, 0.1).tilt_rad).toEqual([0.1, -0.01]);
    const pupil = OPTICS_FIELDS.find((x) => x.key === "pupil")!;
    expect(pupil.set(OWN, 0.012).lens.entrance_pupil_m).toBe(0.012);
    expect(pupil.get(OWN)).toBe(0);
  });

  it("gives the kernel the entry, the wavelength and the stated optics", () => {
    const on = setFloor(setBlur({ ...NO_BLUR_DOC, wavelength_nm: 660 }, plain, true), "c", 0.3);
    expect(previewSettings(on, "c")).toEqual({
      wavelength_nm: 660,
      blur: { floor_sigma_px: 0.3 },
      optics: on.optics.c,
    });
    expect(previewSettings(on, "other")).toBeNull();
  });
});
