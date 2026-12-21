/**
 * A robot's finish in the 3-D view. Every robot's paint takes a sprayed surface: a fine orange
 * peel under its clear coat and a slow variation of its sheen (`lighting/surfaceShader.ts`). A
 * robot whose files draw it all in one paint (a URDF's single colour) also takes its maker's
 * livery, found on its meshes (`lighting/robotLivery.ts`): the FAIRINO cobots' white joint caps
 * framed in orange rings, grey sleeves where the arm tubes meet the joints and a bare aluminium
 * tool flange; any other robot a generic cobot's graphite caps and sleeves on its own paint. A
 * robot whose files state several materials (UR5e, ABB) keeps them. The camera previews draw
 * the meshes as loaded.
 */

import type { RobotSource } from "@etendue/wasm";
import { Matrix4, type Mesh, MeshPhysicalMaterial, MeshStandardMaterial, type Object3D } from "three";

import { liveryRegions, type LiveryLayout, triangles } from "./robotLivery";
import { type Detail, type LiveryLook, patchSurface, srgb } from "./surfaceShader";
import { linkAxes, parseJoints, toolAxis } from "./urdfAxes";
import { dressForView, dressInPaint, physicalMaterial } from "./viewFinish";

/** A robot's sprayed paint: about 2 mm peel under the clear coat. */
export const PAINT_DETAIL: Detail = { kind: "peel", tile: 0.03, bump: 4e-5, rough: 0.25 };

/** A livery: its regions' looks and their layout. */
export interface Livery {
  look: LiveryLook;
  layout: LiveryLayout;
}

const ALUMINIUM = { color: srgb(0xcfd2d5), roughness: 0.3 };

/**
 * The FAIRINO FR-series cobots, after the maker's product photographs: white body and caps, a
 * thin orange ring round every joint cap, light grey sleeves at the arm tubes' ends, a bare
 * aluminium flange. The tones are matched by eye.
 */
export const FAIRINO: Livery = {
  look: {
    cap: { color: srgb(0xeef0f0), roughness: 0.5 },
    ring: { color: srgb(0xec5a2c), roughness: 0.42 },
    band: { color: srgb(0xb4b8bc), roughness: 0.45 },
    flange: ALUMINIUM,
    ringWidth: 0.0035,
    ringDepth: 0.004,
  },
  layout: { bandWidth: 0.02, flangeLength: 0.018 },
};

/** A generic cobot's livery: graphite caps and sleeves, dark rings, a bare flange. */
export const GENERIC: Livery = {
  look: {
    cap: { color: srgb(0x3b3e43), roughness: 0.55 },
    ring: { color: srgb(0x232528), roughness: 0.5 },
    band: { color: srgb(0x3b3e43), roughness: 0.5 },
    flange: ALUMINIUM,
    ringWidth: 0.003,
    ringDepth: 0.003,
  },
  layout: { bandWidth: 0.016, flangeLength: 0.015 },
};

/** The livery for `robot`: FAIRINO's for a FAIRINO, else {@link GENERIC}. */
export function liveryFor(robot: Pick<RobotSource, "id" | "manifest">): Livery {
  return /fairino/i.test(`${robot.id} ${robot.manifest.name ?? ""} ${robot.manifest.id ?? ""}`) ? FAIRINO : GENERIC;
}

/** The meshes of `object` (a link's loaded visual). */
function meshesOf(object: Object3D): Mesh[] {
  const found: Mesh[] = [];
  object.traverse((o) => {
    if ((o as Mesh).isMesh) found.push(o as Mesh);
  });
  return found;
}

/**
 * Whether `links` are drawn in one paint: each link one mesh in one non-metal standard material,
 * all of one colour, placed at its link's frame.
 */
export function onePaint(links: ReadonlyMap<string, Object3D>): boolean {
  let colour: string | null = null;
  for (const object of links.values()) {
    const meshes = meshesOf(object);
    if (meshes.length !== 1) return false;
    const m = physicalMaterial(meshes[0]!);
    if (Array.isArray(m) || !(m instanceof MeshStandardMaterial) || m.metalness > 0.5 || m.map) return false;
    const hex = m.color.getHexString();
    if (colour !== null && hex !== colour) return false;
    colour = hex;
    // The livery is found in the link's frame: the mesh must be drawn there as it is.
    if (!new Matrix4().copy(meshes[0]!.matrix).equals(new Matrix4())) return false;
  }
  return colour !== null;
}

/** The view's livery paint of `mesh`, in `livery`, its regions found on its geometry. */
function liveryPaint(
  mesh: Mesh,
  source: MeshStandardMaterial,
  link: string,
  robot: RobotSource,
  livery: Livery,
): MeshPhysicalMaterial {
  const joints = parseJoints(robot.urdf);
  const geometry = mesh.geometry;
  const regions = liveryRegions(
    triangles(geometry.getAttribute("position").array, geometry.index?.array ?? null),
    linkAxes(joints, link),
    toolAxis(joints, link, robot.manifest.tcp_link),
    livery.layout,
    link === robot.manifest.base_link,
  );
  const paint = new MeshPhysicalMaterial({
    color: source.color,
    roughness: 0.3,
    metalness: 0,
    clearcoat: 0.8,
    clearcoatRoughness: 0.12,
  });
  paint.name = `${source.name || "paint"} (livery)`;
  patchSurface(paint, { detail: PAINT_DETAIL, livery: { regions, look: livery.look } });
  return paint;
}

const textured = new WeakSet<object>();

/**
 * Dress every link of `robot` (`links`, as loaded) in the view's finish; `software`: plain
 * satin paint only (no shader patches on software WebGL).
 */
export function dressRobot(robot: RobotSource, links: ReadonlyMap<string, Object3D>, software: boolean): void {
  for (const object of links.values()) {
    dressInPaint(object);
    // A section of the cell (`scene/SectionView.tsx`) leaves the robot whole.
    object.traverse((o) => (o.userData.noSection = true));
  }
  if (software) return;
  const livery = onePaint(links) ? liveryFor(robot) : null;
  for (const [link, object] of links) {
    for (const mesh of meshesOf(object)) {
      const source = physicalMaterial(mesh);
      if (livery && source instanceof MeshStandardMaterial) {
        dressForView(mesh, liveryPaint(mesh, source, link, robot, livery));
        continue;
      }
      // The paint `dressInPaint` gave it, textured once (shared by the links in one paint).
      for (const m of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
        if (m instanceof MeshPhysicalMaterial && !textured.has(m)) {
          textured.add(m);
          patchSurface(m, { detail: PAINT_DETAIL });
        }
      }
    }
  }
}

/**
 * A `Robot` `decorate` for `robot`: collects its links as they are attached (one load calls it
 * for every link at once) and dresses them together, so a livery sees the whole robot.
 */
export function robotDecorator(robot: RobotSource, software: boolean): (link: string, object: Object3D) => void {
  let pending: Map<string, Object3D> | null = null;
  return (link, object) => {
    if (!pending) {
      const batch = new Map<string, Object3D>();
      pending = batch;
      queueMicrotask(() => {
        pending = null;
        dressRobot(robot, batch, software);
      });
    }
    pending.set(link, object);
  };
}
