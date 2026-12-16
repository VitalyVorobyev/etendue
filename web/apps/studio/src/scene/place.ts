/**
 * Edits the workspaces make to the open scene from outside the Scene workspace: a library
 * component or a light station added to it, and a scenario imported from tool poses.
 */

import type { LibraryItem, SceneSpec } from "@etendue/wasm";
import { toast } from "@vitavision/workbench";

import type { Project } from "../io/project";
import { expandRigDesign } from "../kernel/etendue";
import { scenarioFromPoses } from "../kernel/native";
import { fromItem as headFromItem, placement as headPlacement } from "../optics/design";
import type { Studio } from "../state/studio";
import { IDENTITY, addEntity, applyLayout, newEntity, newIndirectStation, newLightTable, uniqueId } from "./edit";

/**
 * Add a library component (a camera, a target, a head or a rig) to the scene under `parent`.
 * Returns the id to select, or `""` when nothing was added.
 */
export function addComponentToScene(
  studio: Studio,
  project: Project | null,
  parent: string,
  item: LibraryItem,
): string {
  let addedId = "";
  const ok = studio.edit(`add ${item.name}`, (d) => {
    if (item.camera) {
      const entity = newEntity(d.scene, "cameras", parent, { camera: item });
      addedId = entity.id;
      return { ...d, scene: addEntity(d.scene, "cameras", entity) };
    }
    if (item.target) {
      const entity = newEntity(d.scene, "targets", parent, { target: item });
      addedId = entity.id;
      return { ...d, scene: addEntity(d.scene, "targets", entity) };
    }
    if (item.head) {
      const params = headFromItem(item, project);
      if (!params) return d;
      const camId = uniqueId(d.scene, item.id || "cam");
      const laserId = uniqueId(d.scene, "laser");
      const placed = headPlacement(params, parent, IDENTITY, camId, laserId);
      addedId = camId;
      let next = addEntity(d.scene, "cameras", placed.camera);
      next = addEntity(next, "lasers", placed.laser);
      return { ...d, scene: next };
    }
    if (item.rig) {
      const rigId = uniqueId(d.scene, item.id || "rig");
      addedId = rigId;
      // Its units as built when it has them, else its layout's.
      const expanded = expandRigDesign(item.rig, rigId);
      const withRig = addEntity(d.scene, "rigs", { id: rigId, parent, parent_se3_self: IDENTITY });
      return { ...d, scene: applyLayout(withRig, rigId, item.rig.as_built ? null : item.rig.layout, expanded) };
    }
    return d;
  });
  return ok ? addedId : "";
}

/** Add a light station to the scene. Returns the id to select, or `""` when nothing was added. */
export function addStationToScene(studio: Studio, kind: "indirect_station" | "light_table"): string {
  let addedId = "";
  const ok = studio.edit(`add ${kind}`, (d) => {
    const entity = kind === "indirect_station" ? newIndirectStation(d.scene) : newLightTable(d.scene);
    addedId = entity.id;
    return { ...d, scene: addEntity(d.scene, "lights", entity) };
  });
  return ok ? addedId : "";
}

/**
 * Replace the scenario by one through the tool poses in `path`, moving the scene's only robot,
 * or `selectedRobot` when it has several.
 */
export function importPoses(
  studio: Studio,
  scene: SceneSpec | undefined,
  selectedRobot: string | undefined,
  path: string,
): void {
  const ids = scene?.robots?.map((r) => r.id) ?? [];
  const robot = ids.length === 1 ? ids[0] : selectedRobot;
  if (!robot) {
    toast({
      title: ids.length === 0 ? "The scene has no robot to move" : "Select the robot that moves",
      tone: "error",
    });
    return;
  }
  void scenarioFromPoses(path, robot)
    .then((scenario) => studio.setScenario(scenario, `import poses ${path.split(/[\\/]/).at(-1) ?? path}`))
    .catch((e: unknown) =>
      toast({
        title: "Could not import the poses",
        description: e instanceof Error ? e.message : String(e),
        tone: "error",
      }),
    );
}
