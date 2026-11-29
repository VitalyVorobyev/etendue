/**
 * The stripe's radiometry as the Optics workspace sets it up (P22b): the sensor's noise data from
 * its library part, the exposure, the surface's reflectance and the SNR the window must reach.
 * The kernel (`headStripeMap`, `headStripeSummary`) does the physics.
 */

import type { SensorPart, StripeExposure } from "@etendue/wasm";

import { type Project, itemsOf } from "../io/project";
import type { HeadParams } from "./design";

/** What the radiometry needs of a sensor, as its library part holds it. */
export type SensorNoise = Pick<
  SensorPart,
  "peak_qe" | "qe_curve" | "well_depth_e" | "read_noise_e" | "dark_current_e_per_s"
>;

/** A new head's exposure: 100 µs on a mid-grey surface, for an SNR of 20 at its dimmest point. */
export const STRIPE_DEFAULTS = { exposure_s: 1e-4, reflectance: 0.5, target_snr: 20 };

/** The noise data of a library sensor part. */
export function noiseOf(part: SensorPart): SensorNoise {
  const out: SensorNoise = {};
  for (const key of ["peak_qe", "qe_curve", "well_depth_e", "read_noise_e", "dark_current_e_per_s"] as const) {
    if (part[key] != null) Object.assign(out, { [key]: part[key] });
  }
  return out;
}

/**
 * The noise data of the project's sensor that a camera's optics name: the sensor whose name starts
 * with it, else the one of the same pixel pitch and resolution.
 */
export function noiseFor(
  project: Project | null,
  sensor: { name: string; pixel_pitch_m: number; resolution: [number, number] },
): SensorNoise | null {
  if (!project) return null;
  const parts = itemsOf(project, "sensor");
  const named = parts.find(([, s]) => s.name.startsWith(sensor.name));
  const same = parts.find(
    ([, s]) =>
      s.sensor!.pixel_pitch_m === sensor.pixel_pitch_m &&
      s.sensor!.resolution[0] === sensor.resolution[0] &&
      s.sensor!.resolution[1] === sensor.resolution[1],
  );
  const part = (named ?? same)?.[1].sensor;
  return part ? noiseOf(part) : null;
}

/** The kernel's exposure for `p`, or why there is none. */
export function stripeExposure(p: HeadParams): StripeExposure | string {
  const n = p.sensor.noise;
  if (p.laser.power_mw === null) return "The laser's power is unknown.";
  if (p.laser.beam_waist_m === null) return "The laser's beam waist is unknown.";
  if (!n || n.well_depth_e == null || n.read_noise_e == null || (n.peak_qe == null && n.qe_curve == null))
    return "The sensor's QE, full well or read noise is unknown: pick a library sensor that has them.";
  return {
    exposure_s: p.exposure_s,
    reflectance: p.reflectance,
    sensor: {
      ...(n.peak_qe != null ? { peak_qe: n.peak_qe } : {}),
      ...(n.qe_curve != null ? { qe_curve: n.qe_curve } : {}),
      well_depth_e: n.well_depth_e,
      read_noise_e: n.read_noise_e,
      ...(n.dark_current_e_per_s != null ? { dark_current_e_per_s: n.dark_current_e_per_s } : {}),
    },
  };
}
