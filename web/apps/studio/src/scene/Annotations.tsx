/**
 * The 3-D view's annotations (`scene/viewAids.ts`): a label on a leader line for each named part,
 * light (with its power), rig, target and robot of the cell. The labels stand in two columns
 * beside the cell on screen, in their things' order of height and apart (`calloutLayout`), so
 * they neither cover the cell nor each other; the ids' shared prefix is left out. Labels keep their size on screen and
 * are drawn over everything; they follow what they name as the robot moves. On the gizmo layer:
 * the camera previews never see them.
 */

import type { SceneSpec } from "@etendue/wasm";
import { GIZMO_LAYER } from "@vitavision/three";
import { AtFrame } from "@vitavision/three-react";
import { useFrame } from "@react-three/fiber";
import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";

import type { LoadedRobot } from "../io/load";
import { lightCaption, prettify, rigCaption, calloutLayout, sharedPrefix } from "./annotationText";
import type { PartBox } from "./partBounds";

type V = [number, number, number];

interface Item {
  key: string;
  frame: string;
  local: V;
  title: string;
  caption: string;
}

/** A label's height on screen (a fraction of the view's height, about). */
export const LABEL_HEIGHT = 0.032;
const PX = 2;

/** A label's texture: a dark chip with its title and, smaller, its caption. */
export function labelTexture(title: string, caption: string): { texture: THREE.CanvasTexture; aspect: number } {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d")!;
  const titleFont = `600 ${15 * PX}px "IBM Plex Sans Variable", "IBM Plex Sans", system-ui, sans-serif`;
  const captionFont = `400 ${12 * PX}px "IBM Plex Sans Variable", "IBM Plex Sans", system-ui, sans-serif`;
  ctx.font = titleFont;
  const tw = ctx.measureText(title).width;
  ctx.font = captionFont;
  const cw = caption ? ctx.measureText(caption).width : 0;
  const pad = 8 * PX;
  canvas.width = Math.ceil(Math.max(tw, cw) + 2 * pad);
  canvas.height = (caption ? 42 : 26) * PX;
  // Opaque: the frame is blended before the tone mapping, where a bright wall behind would show through.
  ctx.fillStyle = "rgb(18 20 24)";
  ctx.beginPath();
  ctx.roundRect(0, 0, canvas.width, canvas.height, 5 * PX);
  ctx.fill();
  ctx.fillStyle = "rgb(242 244 245)";
  ctx.font = titleFont;
  ctx.textBaseline = "top";
  ctx.fillText(title, pad, 5 * PX);
  if (caption) {
    ctx.fillStyle = "rgb(185 192 198)";
    ctx.font = captionFont;
    ctx.fillText(caption, pad, 23 * PX);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return { texture, aspect: canvas.width / canvas.height };
}

const onView = (o: THREE.Object3D | null) => o?.layers.set(GIZMO_LAYER);

/** A captioned label's spacing in a column (normalised device units; the label is about 0.12). */
const SPACING = 0.15;

/** Where the labels' things are (world, written by each label) and where the labels go (the layout's). */
class Board {
  #anchors: THREE.Vector3[] = [];
  #ends: { at: THREE.Vector3; side: -1 | 1 }[] = [];
  /** Label `index`'s thing is at `at` (world); returns where its label goes, once laid out. */
  place(index: number, at: THREE.Vector3): { at: THREE.Vector3; side: -1 | 1 } | undefined {
    (this.#anchors[index] ??= new THREE.Vector3()).copy(at);
    return this.#ends[index];
  }
  /** Lay the `count` labels out on `camera`'s screen, once each has said where its thing is. */
  layout(count: number, camera: THREE.Camera): void {
    const anchors = this.#anchors.slice(0, count);
    if (anchors.length !== count || anchors.some((a) => !a)) return;
    const ndc = anchors.map((a) => a.clone().project(camera));
    const callouts = calloutLayout(
      ndc.map((p) => [p.x, p.y] as const),
      SPACING,
    );
    this.#ends = callouts.map((c, i) => ({
      at: new THREE.Vector3(c.x, c.y, ndc[i]!.z).unproject(camera),
      side: c.side,
    }));
  }
}

function Annotation({ item, index, board }: { item: Item; index: number; board: Board }) {
  const anchor = useRef<THREE.Group>(null);
  const sprite = useMemo(() => {
    const { texture, aspect } = labelTexture(item.title, item.caption);
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, depthTest: false, sizeAttenuation: false }));
    const h = item.caption ? LABEL_HEIGHT * 1.6 : LABEL_HEIGHT;
    s.scale.set(h * aspect, h, 1);
    s.center.set(0.5, 0);
    s.renderOrder = 999;
    s.raycast = () => {};
    return s;
  }, [item.title, item.caption]);
  const line = useMemo(() => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(new Float32Array(6), 3));
    const l = new THREE.Line(
      g,
      new THREE.LineBasicMaterial({ color: 0xe6e9eb, transparent: true, opacity: 0.85, depthTest: false }),
    );
    l.renderOrder = 998;
    l.frustumCulled = false;
    l.raycast = () => {};
    return l;
  }, []);
  useEffect(
    () => () => {
      sprite.material.map?.dispose();
      sprite.material.dispose();
      line.geometry.dispose();
      (line.material as THREE.Material).dispose();
    },
    [sprite, line],
  );
  const scratch = useRef({ at: new THREE.Vector3(), end: new THREE.Vector3() });
  useFrame(({ gl }) => {
    const world = scratch.current;
    // The view's exposure scales the whole frame (`lighting/viewTone.tsx`); a label keeps its brightness.
    const level = 1 / (gl.toneMappingExposure > 0 ? gl.toneMappingExposure : 1);
    sprite.material.color.setScalar(level);
    line.material.color.setHex(0xe6e9eb).multiplyScalar(level);
    const a = anchor.current;
    const parent = a?.parent;
    if (!a || !parent) return;
    a.getWorldPosition(world.at);
    const end = board.place(index, world.at);
    if (!end) return;
    world.end.copy(end.at);
    // The label beside the leader's end, away from the cell.
    sprite.center.set(end.side < 0 ? 1 : 0, 0.5);
    const startLocal = parent.worldToLocal(world.at.clone());
    const endLocal = parent.worldToLocal(world.end.clone());
    sprite.position.copy(endLocal);
    const p = line.geometry.getAttribute("position") as THREE.BufferAttribute;
    p.setXYZ(0, startLocal.x, startLocal.y, startLocal.z);
    p.setXYZ(1, endLocal.x, endLocal.y, endLocal.z);
    p.needsUpdate = true;
  });
  return (
    <>
      <group ref={anchor} position={item.local} />
      <primitive ref={onView} object={line} />
      <primitive ref={onView} object={sprite} />
    </>
  );
}

/** What the cell's annotations name, and where (frames that exist in `frames`). */
export function annotationItems(
  scene: SceneSpec,
  robots: readonly LoadedRobot[],
  parts: ReadonlyMap<string, PartBox>,
  frames: ReadonlySet<string>,
): Item[] {
  const items: Item[] = [];
  for (const r of robots) {
    const base = `${r.id}/${r.manifest.base_link}`;
    if (frames.has(base)) {
      items.push({
        key: `robot-${r.id}`,
        frame: base,
        local: [0, 0, 0.3],
        title: r.manifest.name ?? prettify(r.id),
        caption: "robot",
      });
    }
  }
  for (const rig of scene.rigs ?? []) {
    const cams = (scene.cameras ?? []).filter((c) => c.parent === rig.id).length;
    const lasers = (scene.lasers ?? []).filter((l) => l.parent === rig.id).length;
    items.push({
      key: `rig-${rig.id}`,
      frame: rig.id,
      local: [0, 0, 0],
      title: `${prettify(rig.id)} sensor head`,
      caption: rigCaption(cams, lasers),
    });
  }
  for (const t of scene.targets ?? []) {
    items.push({ key: `target-${t.id}`, frame: t.id, local: [0, 0, 0], title: prettify(t.id), caption: "target" });
  }
  for (const l of scene.lights ?? []) {
    items.push({
      key: `light-${l.id}`,
      frame: l.id,
      local: [0, 0, 0],
      title: `${prettify(l.id)} light`,
      caption: lightCaption(l),
    });
  }
  const prefix = sharedPrefix((scene.parts ?? []).map((p) => p.id));
  for (const p of scene.parts ?? []) {
    const box = parts.get(p.id);
    const local: V = box ? [(box.min[0] + box.max[0]) / 2, (box.min[1] + box.max[1]) / 2, box.max[2]] : [0, 0, 0];
    items.push({
      key: `part-${p.id}`,
      frame: p.id,
      local,
      title: prettify(p.id.slice(prefix.length)),
      caption: "part",
    });
  }
  return items.filter((i) => frames.has(i.frame));
}

export function Annotations({ items }: { items: readonly Item[] }) {
  const [board] = useState(() => new Board());
  useFrame(({ camera }) => board.layout(items.length, camera));
  return (
    <>
      {items.map((item, i) => (
        <AtFrame key={item.key} name={item.frame}>
          <Annotation item={item} index={i} board={board} />
        </AtFrame>
      ))}
    </>
  );
}
