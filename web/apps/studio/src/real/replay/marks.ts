/**
 * What a replay's image view draws (P24e): the true pixels of the points the camera sees, the
 * features calibration-rs detected, and, where the replay's calibration projects a feature, its
 * residual magnified and coloured by size as the Calibrate workspace draws residuals.
 */

import type { MeasurePrimitive } from "@vitavision/stage2d";

import { residualMarks, residualPrimitives } from "../../calibrate/residuals";
import type { FeatureResidual } from "../../kernel/native";
import type { ReplayImage } from "../../kernel/replay";

/** Which layers are drawn. */
export interface Layers {
  truth: boolean;
  detected: boolean;
}

/** The residuals of an image's features that the calibration projects. */
function residualsOf(image: ReplayImage): FeatureResidual[] {
  return image.detected.flatMap((f, point) =>
    f.projected
      ? [{ capture: image.capture, camera: image.camera, point, observed_px: f.pixel, projected_px: f.projected }]
      : [],
  );
}

/** The RMS length (px) of every residual over `images`; 0 without any. */
export function residualRms(images: readonly ReplayImage[]): number {
  let [sum, n] = [0, 0];
  for (const image of images) {
    for (const f of image.detected) {
      if (!f.projected) continue;
      sum += (f.projected[0] - f.pixel[0]) ** 2 + (f.projected[1] - f.pixel[1]) ** 2;
      n++;
    }
  }
  return n > 0 ? Math.sqrt(sum / n) : 0;
}

/** One image's counts: features expected (true points seen), detected, with a residual, and their RMS. */
export function imageStats(image: ReplayImage): {
  expected: number;
  detected: number;
  residuals: number;
  rms: number | null;
} {
  const residuals = image.detected.filter((f) => f.projected).length;
  return {
    expected: image.truth.length,
    detected: image.detected.length,
    residuals,
    rms: residuals > 0 ? residualRms([image]) : null,
  };
}

/**
 * The overlay of `image`: the true points as crosses, then each detected feature, as a residual
 * (times `scale`, sized against `rms`) where the calibration projects it, else as a plain dot.
 */
export function imageMarks(image: ReplayImage, layers: Layers, scale: number, rms: number): MeasurePrimitive[] {
  const out: MeasurePrimitive[] = [];
  if (layers.truth) {
    for (const [x, y] of image.truth) out.push({ kind: "point", x, y, cross: true, tone: "signal" });
  }
  if (layers.detected) {
    for (const f of image.detected) {
      if (!f.projected) out.push({ kind: "point", x: f.pixel[0], y: f.pixel[1], radius: 2.5, tone: "warn" });
    }
    out.push(...residualPrimitives(residualMarks(residualsOf(image), scale, rms)));
  }
  return out;
}
