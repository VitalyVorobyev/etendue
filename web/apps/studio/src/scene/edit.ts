/**
 * Edits of a scene document: add, change, rename and remove placed entities. Pure functions on
 * `SceneSpec` that return a new scene (new objects for what changed, the rest shared), so the
 * studio's undo history can keep every version. Validation is the kernel's: an edit that breaks
 * the scene (a dangling parent, say) is refused when it is baked.
 */

import type {
  CameraSpec,
  EnclosureSpec,
  FrameSpec,
  Iso3Schema,
  LaserSpec,
  LibraryItem,
  LightSpec,
  PartSpec,
  RigLayout,
  RigSpec,
  ScenarioSpec,
  SceneSpec,
  SurfaceSpec,
  TargetSpec,
} from "@etendue/wasm";

/** The scene's lists of placed entities that the studio edits (robots have their own edits). */
export type EntityList = "frames" | "rigs" | "cameras" | "lasers" | "lights" | "targets" | "parts" | "enclosures";

/** The lists a new entity can be made for: a part is a mesh, which comes from a file. */
export type NewEntityList = Exclude<EntityList, "parts">;

/** An entity of one of those lists. */
export type Entity = FrameSpec | RigSpec | CameraSpec | LaserSpec | LightSpec | TargetSpec | PartSpec | EnclosureSpec;

/** Every list, in the scene's order. */
export const ENTITY_LISTS: readonly EntityList[] = [
  "frames",
  "rigs",
  "cameras",
  "lasers",
  "lights",
  "targets",
  "parts",
  "enclosures",
];

export const IDENTITY: Iso3Schema = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };

/** Every id in the scene's one namespace (frames, robots, rigs, cameras, lasers, lights, targets, parts). */
export function sceneIds(scene: SceneSpec): Set<string> {
  return new Set(
    [
      ...(scene.frames ?? []),
      ...(scene.robots ?? []),
      ...(scene.rigs ?? []),
      ...(scene.cameras ?? []),
      ...(scene.lasers ?? []),
      ...(scene.lights ?? []),
      ...(scene.targets ?? []),
      ...(scene.parts ?? []),
      ...(scene.enclosures ?? []),
    ].map((e) => e.id),
  );
}

/** `base` if unused, else `base_2`, `base_3`, … */
export function uniqueId(scene: SceneSpec, base: string): string {
  const ids = sceneIds(scene);
  if (!ids.has(base)) return base;
  for (let n = 2; ; n++) if (!ids.has(`${base}_${n}`)) return `${base}_${n}`;
}

/** Which list holds `id`, if any. */
export function listOf(scene: SceneSpec, id: string): EntityList | null {
  return ENTITY_LISTS.find((l) => scene[l]?.some((e) => e.id === id)) ?? null;
}

/** The entity `id`, if it is in one of the edited lists. */
export function entityOf(scene: SceneSpec, id: string): Entity | null {
  const list = listOf(scene, id);
  return list === null ? null : ((scene[list] as Entity[]).find((e) => e.id === id) ?? null);
}

function mapList(scene: SceneSpec, list: EntityList, f: (e: Entity) => Entity): SceneSpec {
  const items: Entity[] | undefined = scene[list];
  if (!items) return scene;
  let changed = false;
  const next = items.map((e) => {
    const n = f(e);
    if (n !== e) changed = true;
    return n;
  });
  return changed ? { ...scene, [list]: next } : scene;
}

/** Replace entity `id` with `change(entity)`. */
export function updateEntity<E extends Entity>(scene: SceneSpec, id: string, change: (e: E) => E): SceneSpec {
  const list = listOf(scene, id);
  if (list === null) return scene;
  return mapList(scene, list, (e) => (e.id === id ? change(e as E) : e));
}

/** Add `entity` to `list`. */
export function addEntity(scene: SceneSpec, list: EntityList, entity: Entity): SceneSpec {
  return { ...scene, [list]: [...(scene[list] ?? []), entity] };
}

/** What is attached to `id` (by `parent`), robots and parts included. */
export function childrenOf(scene: SceneSpec, id: string): string[] {
  return [
    ...(scene.frames ?? []),
    ...(scene.robots ?? []),
    ...(scene.rigs ?? []),
    ...(scene.cameras ?? []),
    ...(scene.lasers ?? []),
    ...(scene.lights ?? []),
    ...(scene.targets ?? []),
    ...(scene.parts ?? []),
    ...(scene.enclosures ?? []),
  ]
    .filter((e) => e.parent === id)
    .map((e) => e.id);
}

/** Robot `id` with `change` applied. */
export function setRobot(
  scene: SceneSpec,
  id: string,
  change: (r: NonNullable<SceneSpec["robots"]>[number]) => NonNullable<SceneSpec["robots"]>[number],
): SceneSpec {
  return { ...scene, robots: (scene.robots ?? []).map((r) => (r.id === id ? change(r) : r)) };
}

/** Remove entity `id` and everything attached to it (recursively, within the edited lists). */
export function removeEntity(scene: SceneSpec, id: string): SceneSpec {
  const doomed = new Set<string>([id]);
  for (let grew = true; grew;) {
    grew = false;
    for (const list of ENTITY_LISTS) {
      for (const e of scene[list] ?? []) {
        if (!doomed.has(e.id) && doomed.has(e.parent)) {
          doomed.add(e.id);
          grew = true;
        }
      }
    }
  }
  let next = scene;
  for (const list of ENTITY_LISTS) {
    const items: Entity[] | undefined = next[list];
    if (items?.some((e) => doomed.has(e.id))) next = { ...next, [list]: items.filter((e) => !doomed.has(e.id)) };
  }
  // A laser linked to a removed camera keeps working, unlinked.
  return next;
}

/**
 * Rename entity `from` to `to`, and every `parent` that names it. Fails (returns `null`) if `to`
 * is taken or empty.
 */
export function renameEntity(scene: SceneSpec, from: string, to: string): SceneSpec | null {
  if (to === from) return scene;
  if (to.trim() === "" || sceneIds(scene).has(to)) return null;
  let next = updateEntity(scene, from, (e) => ({ ...e, id: to }));
  for (const list of ENTITY_LISTS) next = mapList(next, list, (e) => (e.parent === from ? { ...e, parent: to } : e));
  if (next.parts?.some((p) => p.parent === from)) {
    next = { ...next, parts: next.parts.map((p) => (p.parent === from ? { ...p, parent: to } : p)) };
  }
  if (next.robots?.some((r) => r.parent === from)) {
    next = { ...next, robots: next.robots.map((r) => (r.parent === from ? { ...r, parent: to } : r)) };
  }
  return next;
}

/**
 * What new cameras, lasers and targets are made from: the project's default library items
 * (ADR 0009). Without one, a minimal built-in value is used.
 */
export interface EntityDefaults {
  camera?: LibraryItem | undefined;
  laser?: LibraryItem | undefined;
  target?: LibraryItem | undefined;
}

/** A new entity of `list` with defaults, attached to `parent`, with a fresh id. */
export function newEntity(
  scene: SceneSpec,
  list: NewEntityList,
  parent: string,
  defaults: EntityDefaults = {},
): Entity {
  const base = { parent, parent_se3_self: IDENTITY };
  const camera = defaults.camera?.camera;
  const laser = defaults.laser?.laser;
  const target = defaults.target?.target;
  switch (list) {
    case "frames":
      return { id: uniqueId(scene, "frame"), ...base };
    case "rigs":
      return { id: uniqueId(scene, "rig"), ...base };
    case "cameras":
      if (camera) {
        return {
          id: uniqueId(scene, "cam"),
          ...base,
          params: camera.params,
          resolution: camera.resolution,
          ...(camera.optics ? { optics: camera.optics } : {}),
        };
      }
      return {
        id: uniqueId(scene, "cam"),
        ...base,
        params: {
          projection: { type: "pinhole" },
          distortion: { type: "none" },
          sensor: { type: "identity" },
          intrinsics: { fx: 2400, fy: 2400, cx: 640, cy: 512 },
        },
        resolution: [1280, 1024],
      };
    case "lasers":
      return {
        id: uniqueId(scene, "laser"),
        ...base,
        fan_half_angle: laser?.fan_half_angle ?? (20 * Math.PI) / 180,
        fan_length: 1,
        wavelength_nm: laser?.wavelength_nm ?? 660,
        beam_waist_m: laser?.beam_waist_m ?? 0.0005,
        ...(laser?.waist_distance_m != null ? { waist_distance_m: laser.waist_distance_m } : {}),
      };
    case "lights":
      return {
        id: uniqueId(scene, "light"),
        ...base,
        power_w: 50,
        color: [1, 1, 1],
        shape: { type: "point", radius_m: 0.05 },
      };
    case "targets":
      return {
        id: uniqueId(scene, "board"),
        ...base,
        geometry: target?.geometry ?? {
          type: "printed",
          target: { kind: "chessboard", inner_rows: 6, inner_cols: 9, square_size_mm: 25 },
        },
        ...(target?.surface ? { surface: target.surface } : {}),
        ...(target?.housing ? { housing: target.housing } : {}),
      };
    // A white box around the world origin, its floor on the mounting plane, whatever is selected.
    case "enclosures":
      return {
        id: uniqueId(scene, "enclosure"),
        parent: "world",
        parent_se3_self: IDENTITY,
        size_m: [2, 2, 2],
        reflectance: 0.9,
      };
  }
}

/** An annular light's shape. */
export type Annulus = Extract<LightSpec["shape"], { type: "annulus" }>;
export type IndirectAnnular = Extract<LightSpec["shape"], { type: "indirect_annular" }>;

/** The narrowest ring an edit leaves, metres: the inner radius stays this far below the outer. */
export const MIN_RING_WIDTH_M = 0.001;

/**
 * A new light table: an annular Lambertian emitter (inner radius 125 mm, outer 350 mm, 50 W) at
 * the world origin, in the `z = 0` plane, emitting along +Z.
 */
export function newLightTable(scene: SceneSpec): LightSpec {
  return {
    id: uniqueId(scene, "light_table"),
    parent: "world",
    parent_se3_self: IDENTITY,
    power_w: 50,
    color: [1, 1, 1],
    shape: { type: "annulus", inner_radius_m: 0.125, outer_radius_m: 0.35 },
  };
}

/**
 * A new indirect annular illumination station (`calib-light` PTFE bowl + side wall + baffle).
 */
export function newIndirectStation(scene: SceneSpec): LightSpec {
  return {
    id: uniqueId(scene, "illumination_station"),
    parent: "world",
    parent_se3_self: IDENTITY,
    power_w: 15,
    color: [1, 1, 1],
    shape: {
      type: "indirect_annular",
      inner_radius_m: 0.157,
      outer_radius_m: 0.295,
      bowl_rise_m: 0.075,
      side_wall_height_m: 0.039,
      baffle_height_m: 0.071,
      reflector_albedo: 0.955,
    },
  };
}

/**
 * `ring` with a radius changed, the other kept: the inner radius stays in
 * `[minInner, outer − MIN_RING_WIDTH_M]`, the outer at least `inner + MIN_RING_WIDTH_M`.
 */
export function setRingRadius<T extends { inner_radius_m: number; outer_radius_m: number }>(
  ring: T,
  which: "inner" | "outer",
  radius: number,
  minInner = 0,
): T {
  return which === "inner"
    ? { ...ring, inner_radius_m: Math.max(minInner, Math.min(radius, ring.outer_radius_m - MIN_RING_WIDTH_M)) }
    : { ...ring, outer_radius_m: Math.max(radius, ring.inner_radius_m + MIN_RING_WIDTH_M) };
}

/** A target surface turned on: a matte print (white 0.72, black 0.05), purely diffuse. */
export const DEFAULT_SURFACE: SurfaceSpec = { white_reflectance: 0.72, black_reflectance: 0.05 };

/** A specular interface turned on: index 1.5, a 30° lobe. */
export const DEFAULT_SPECULAR: NonNullable<SurfaceSpec["specular"]> = {
  refractive_index: 1.5,
  lobe_fwhm_rad: Math.PI / 6,
};

/** A cover turned on: 2 mm of clear glass (index 1.5). */
export const DEFAULT_COVER: NonNullable<SurfaceSpec["cover"]> = {
  thickness_m: 0.002,
  refractive_index: 1.5,
  finish: { type: "clear" },
};

/**
 * `surface` with a reflectance changed, in `[0, 1]`, the dark state kept at most the light one:
 * a white below black brings black down with it; a black above white stops at white.
 */
export function setReflectance(surface: SurfaceSpec, which: "white" | "black", value: number): SurfaceSpec {
  const v = Math.min(1, Math.max(0, value));
  return which === "white"
    ? { ...surface, white_reflectance: v, black_reflectance: Math.min(surface.black_reflectance, v) }
    : { ...surface, black_reflectance: Math.min(v, surface.white_reflectance) };
}

/** A robot as placed in a scene. */
export type RobotSpec = NonNullable<SceneSpec["robots"]>[number];

/**
 * Remove robot `id`: its placement, everything attached to its links (recursively), and the
 * scenario steps that move it.
 */
export function removeRobot(
  scene: SceneSpec,
  scenario: ScenarioSpec | null,
  id: string,
): { scene: SceneSpec; scenario: ScenarioSpec | null } {
  let next: SceneSpec = { ...scene, robots: (scene.robots ?? []).filter((r) => r.id !== id) };
  for (const list of ENTITY_LISTS) {
    for (const e of next[list] ?? []) {
      if (e.parent.startsWith(`${id}/`)) next = removeEntity(next, e.id);
    }
  }
  const steps = scenario?.steps.filter((s) => !("robot" in s) || s.robot !== id);
  return {
    scene: next,
    scenario: scenario && steps && steps.length !== scenario.steps.length ? { ...scenario, steps } : scenario,
  };
}

/**
 * Lay out rig `rigId`: its cameras and lasers become `expanded` (from `expandRig` or
 * `expandRigDesign`), and the rig keeps `layout` (none for a rig as built). The cameras and lasers attached to the rig before are removed, with whatever
 * hangs on them.
 */
export function applyLayout(
  scene: SceneSpec,
  rigId: string,
  layout: RigLayout | null,
  expanded: { cameras: CameraSpec[]; lasers: LaserSpec[] },
): SceneSpec {
  let next = scene;
  for (const e of [...(scene.cameras ?? []), ...(scene.lasers ?? [])]) {
    if (e.parent === rigId) next = removeEntity(next, e.id);
  }
  // A rig as built keeps no layout: its units are not the layout's.
  next = updateEntity<RigSpec>(next, rigId, ({ layout: _old, ...r }) => (layout ? { ...r, layout } : r));
  return {
    ...next,
    cameras: [...(next.cameras ?? []), ...expanded.cameras],
    lasers: [...(next.lasers ?? []), ...expanded.lasers],
  };
}
