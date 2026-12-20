import { Group, LightProbe, Mesh, MeshBasicMaterial, MeshStandardMaterial, PlaneGeometry, PointLight } from "three";
import { describe, expect, it } from "vitest";

import { onPreviewScale, scaleEmission, scaleForPreview } from "./previewScale";

describe("the station's light in a laser frame's previews", () => {
  it("scales what emits or carries light for one draw, and puts it back", () => {
    const root = new Group();
    const light = new PointLight(0xffffff, 8);
    const probe = new LightProbe(undefined, 1);
    const face = new Mesh(new PlaneGeometry(), new MeshBasicMaterial({ color: 0x808080 }));
    const glow = new Mesh(new PlaneGeometry(), new MeshStandardMaterial({ emissive: 0xffffff, emissiveIntensity: 2 }));
    const matte = new Mesh(new PlaneGeometry(), new MeshStandardMaterial({ color: 0x808080 }));
    root.add(light, probe, face, glow, matte);
    const before = face.material.color.r;
    const stop = onPreviewScale((s) => scaleEmission(root, s));
    const restore = scaleForPreview(0.01);
    expect(light.intensity).toBeCloseTo(0.08, 12);
    expect(probe.intensity).toBeCloseTo(0.01, 12);
    expect(face.material.color.r).toBeCloseTo(before * 0.01, 12);
    expect(glow.material.emissiveIntensity).toBeCloseTo(0.02, 12);
    // A lit surface is not a light: it is dimmed by what lights it.
    expect(matte.material.color.r).toBeCloseTo(before, 12);
    restore();
    expect(light.intensity).toBe(8);
    expect(probe.intensity).toBe(1);
    expect(face.material.color.r).toBeCloseTo(before, 12);
    expect(glow.material.emissiveIntensity).toBe(2);
    // At full scale (a target frame, or the 3-D view) nothing is touched.
    scaleForPreview(1)();
    expect(light.intensity).toBe(8);
    stop();
    scaleForPreview(0.5);
    expect(light.intensity).toBe(8);
  });
});
