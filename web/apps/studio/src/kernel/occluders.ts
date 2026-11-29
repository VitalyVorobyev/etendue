/**
 * Self-occlusion (P22a): the robot meshes the kernel tests target points against. Each robot
 * link's visual GLB is fetched once per URL (shared with the 3-D view) and handed to the session as bytes
 * (`setOccluder`), so the observations, the pose generator and the planner leave out what the
 * arm hides, as the CLI does. A mesh that does not fetch (robot assets not built) is skipped.
 */

import type { EtendueScene, Iso3 } from "@etendue/wasm";

import type { LoadedRobot } from "../io/load";
import { meshBytes } from "./meshCache";

/**
 * Attach every robot link mesh of `robots` that fetches to `session`; returns how many. A session
 * freed meanwhile, or a mesh the kernel does not read, is skipped.
 */
export async function attachOccluders(session: EtendueScene, robots: readonly LoadedRobot[]): Promise<number> {
  const meshes = robots.flatMap((r) =>
    (r.manifest.visuals ?? []).map((v) => ({ frame: `${r.id}/${v.link}`, url: r.meshUrl(v.mesh) })),
  );
  const loaded = await Promise.all(meshes.map((m) => meshBytes(m.url)));
  let attached = 0;
  meshes.forEach((m, i) => {
    const glb = loaded[i];
    if (!glb) return;
    try {
      session.setOccluder(m.frame, glb);
      attached++;
    } catch {
      // Freed, or not a GLB the kernel reads: that mesh hides nothing.
    }
  });
  return attached;
}

/**
 * Which of a target's points a mesh hides from a camera at sample `k`: one flag per point, or
 * `null` when the session has no mesh or a mesh's frame has no pose.
 */
export function blockedPoints(
  session: EtendueScene,
  pose: (name: string) => Iso3 | undefined,
  camera: string,
  worldSe3Camera: Iso3,
  target: string,
  worldSe3Target: Iso3,
): Uint8Array | null {
  const frames = session.occluderFrames();
  if (frames.length === 0) return null;
  const poses: Iso3[] = [];
  for (const f of frames) {
    const p = pose(f);
    if (!p) return null;
    poses.push(p);
  }
  try {
    return session.blockedTarget(camera, worldSe3Camera, target, worldSe3Target, poses);
  } catch {
    return null;
  }
}
