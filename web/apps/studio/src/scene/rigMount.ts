/**
 * How a rig's plate holds its cameras and lasers in the 3-D view (`RigHardware.tsx`): a ring under
 * the devices' backs, a post standing from it to each device's cable gland (`visionHardware.ts`),
 * a hub below the ring. In the rig's frame. Display only.
 */

import type { CameraSpec, LaserSpec } from "@etendue/wasm";
import { Quaternion, Vector3 } from "three";

import { CAMERA_Z, GLAND_DEPTH, LASER_BODY } from "./visionHardware";

type V3 = [number, number, number];

/** A post from the plate's top to a device: its foot on the plate, its length, its radius. */
export interface Post {
  foot: [number, number];
  length: number;
  radius: number;
}

/** The plate under a rig's devices. */
export interface MountLayout {
  /** The ring's inner and outer radius, m. */
  inner: number;
  outer: number;
  /** The ring's top face (z, m) and thickness. */
  top: number;
  thickness: number;
  posts: Post[];
  hub: { radius: number; length: number };
}

/** The ring's thickness, a post's radius and the gap under the lowest gland, m. */
const THICKNESS = 0.008;
const POST = 0.004;
const GAP = 0.002;

/** Where the end of `device`'s cable gland is, in its parent's frame. */
export function glandEnd(device: CameraSpec | LaserSpec): V3 {
  const back = "params" in device ? CAMERA_Z.bodyBack : LASER_BODY.back;
  const [qx, qy, qz, qw] = device.parent_se3_self.rotation;
  const p = new Vector3(0, 0, back - GLAND_DEPTH).applyQuaternion(new Quaternion(qx, qy, qz, qw));
  const [tx, ty, tz] = device.parent_se3_self.translation;
  return [p.x + tx, p.y + ty, p.z + tz];
}

/** The plate under `devices` (all on one rig, at least one). */
export function mountLayout(devices: readonly (CameraSpec | LaserSpec)[]): MountLayout {
  const ends = devices.map(glandEnd);
  const top = Math.min(...ends.map((e) => e[2])) - GAP;
  const radii = ends.map((e) => Math.hypot(e[0], e[1]));
  const inner = Math.max(0.008, Math.min(...radii) - 0.012);
  const outer = Math.max(...radii) + 0.014;
  return {
    inner,
    outer,
    top,
    thickness: THICKNESS,
    posts: ends.map((e) => ({ foot: [e[0], e[1]], length: e[2] - top, radius: POST })),
    hub: { radius: Math.min(0.025, Math.max(inner + 0.004, 0.012)), length: 0.03 },
  };
}
