/**
 * The studio's one door to the kernel: load `@etendue/wasm` once, then turn a loaded scene
 * into a session (validated scene + robot models) and a baked scenario.
 */

import init, {
  type BakedScenario,
  EtendueScene,
  type EtendueError,
  type RobotSource,
  type SceneSpec,
  isEtendueError,
} from "@etendue/wasm";

/**
 * A rig layout's cameras and lasers (the kernel's `RigLayout::expand`); a library rig design's,
 * its units as built when it has them (`RigDesign::expand`); how a rig's lasers are assembled
 * with its cameras (`assembly::check_units`). Need `initKernel()`.
 */
export { expandRig, expandRigDesign, rigAssembly } from "@etendue/wasm";

import type { LoadedScene } from "../io/load";
import { attachOccluders } from "./occluders";
import { sceneEffect } from "../scene/effect";

let ready: Promise<unknown> | undefined;

/** Load the wasm module (once). */
export function initKernel(): Promise<unknown> {
  ready ??= init();
  return ready;
}

/** A scene the kernel accepted, baked. */
export interface Baked {
  loaded: LoadedScene;
  session: EtendueScene;
  baked: BakedScenario;
}

/** What went wrong, for display. */
export interface KernelFailure {
  title: string;
  message: string;
  issues: { path: string; message: string }[];
}

/** Every bake records joint velocities and accelerations: the Motion workspace charts them. */
const BAKE = { derivatives: true };

/**
 * The name of the performance mark set at every bake: a slider drag must set none (gate G8.1),
 * which tests count with `performance.getEntriesByName(BAKE_MARK)`.
 */
export const BAKE_MARK = "etendue:bake";

function bake(session: EtendueScene, loaded: LoadedScene): BakedScenario {
  performance.mark(BAKE_MARK);
  return session.bake(loaded.scenario ?? REST, BAKE);
}

/** The rest pose: a scenario with no steps bakes to one sample at `initial_q`. */
export const REST: { version: number; dt: number; steps: [] } = { version: 1, dt: 0.01, steps: [] };

/**
 * Validate and bake. The caller owns the returned session and must `free()` it when it is
 * replaced.
 */
export async function bakeScene(loaded: LoadedScene): Promise<Baked> {
  await initKernel();
  const robots = loaded.robots.map(({ id, manifest, urdf }) => ({ id, manifest, urdf }));
  const session = new EtendueScene(loaded.scene, robots);
  try {
    const baked = bake(session, loaded);
    await attachOccluders(session, loaded.robots);
    return { loaded, session, baked };
  } catch (e) {
    session.free();
    throw e;
  }
}

/**
 * Bake an edit of `prev`'s scene or scenario. The session is reused when the scene names the
 * same robots (no URDF is parsed again): its scene is replaced in place, and `prev` must not be
 * used afterwards. Otherwise a new session is built and `prev`'s freed. On error nothing
 * changes and `prev` stays valid.
 *
 * An edit that changes no baked pose (intrinsics, a laser's fan, a target's print) keeps
 * `prev.baked`, the same object: the frame tree, and the robot meshes on it, stay as they are.
 */
export function rebake(prev: Baked, loaded: LoadedScene): Baked {
  const sameRobots = loaded.robots === prev.loaded.robots;
  if (!sameRobots) {
    const robots = loaded.robots.map(({ id, manifest, urdf }) => ({ id, manifest, urdf }));
    const session = new EtendueScene(loaded.scene, robots);
    try {
      const baked = bake(session, loaded);
      prev.session.free();
      // The meshes arrive after this bake (from the cache when the robots were seen before).
      void attachOccluders(session, loaded.robots);
      return { loaded, session, baked };
    } catch (e) {
      session.free();
      throw e;
    }
  }
  if (loaded.scene !== prev.loaded.scene) {
    // An invalid scene throws here and leaves the session as it was.
    prev.session.updateScene(loaded.scene);
    if (loaded.scenario === prev.loaded.scenario && sceneEffect(prev.loaded.scene, loaded.scene).kind === "params") {
      return { loaded, session: prev.session, baked: prev.baked };
    }
    try {
      return { loaded, session: prev.session, baked: bake(prev.session, loaded) };
    } catch (e) {
      // The scene is valid but the scenario does not run in it: put the old scene back.
      prev.session.updateScene(prev.loaded.scene);
      throw e;
    }
  }
  return { loaded, session: prev.session, baked: bake(prev.session, loaded) };
}

/**
 * Run `f` on a throwaway session of `scene` and its robots, baked at the rest pose, and free the
 * session. For questions about a document that is not the open one (a cell being built). Needs
 * `initKernel()`; throws what the kernel throws.
 */
export function withScene<T>(
  scene: SceneSpec,
  robots: readonly RobotSource[],
  f: (session: EtendueScene, baked: BakedScenario) => T,
): T {
  const session = new EtendueScene(
    scene,
    robots.map(({ id, manifest, urdf }) => ({ id, manifest, urdf })),
  );
  try {
    return f(session, session.bake(REST));
  } finally {
    session.free();
  }
}

/**
 * Describe any error thrown while loading or baking, or by the kernel. An error that is not the
 * kernel's (a file that does not read) is titled `fallback`.
 */
export function describeFailure(error: unknown, fallback = "Loading failed"): KernelFailure {
  if (isEtendueError(error)) {
    const e: EtendueError = error;
    const title =
      e.kind === "invalid"
        ? `The ${e.document ?? "document"} is invalid`
        : e.kind === "parse"
          ? "A document does not parse"
          : e.kind === "kinematics"
            ? "Kinematics failed"
            : "Bad input";
    return { title, message: e.message.split("\n")[0] ?? e.message, issues: e.issues ?? [] };
  }
  return { title: fallback, message: error instanceof Error ? error.message : String(error), issues: [] };
}

/** One line for `failure`: its message, and the first document path it names. */
export function failureLine(failure: KernelFailure): string {
  const issue = failure.issues[0];
  return issue ? `${failure.message} (${issue.path}: ${issue.message})` : failure.message;
}

/** Wrap a pre-baked scenario (e.g. from native `real_scene_preview`) in a `Baked` handle. */
export function bakedFromPreview(label: string, scene: Baked["loaded"]["scene"], baked: Baked["baked"]): Baked {
  return {
    loaded: { label, scene, scenario: null, robots: [], origin: null, scenarioOrigin: null },
    session: new EtendueScene(scene, []),
    baked,
  };
}
