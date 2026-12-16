/**
 * The Reflections overlay in the 3-D view: each camera's mirror footprint on the light's plane
 * (where the pattern it sees mirrors to), outlined in the camera's colour, and the part on the
 * emitting area filled in the warning colour. The camera under the pointer on the wall is drawn
 * stronger, the others fainter. World points; on the gizmo layer, so camera images do not show it.
 */

import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import { useSceneColors } from "@vitavision/three-react";
import { useEffect, useMemo } from "react";
import {
  BufferGeometry,
  Color,
  DoubleSide,
  Float32BufferAttribute,
  Group,
  LineBasicMaterial,
  LineLoop,
  Mesh,
  MeshBasicMaterial,
} from "three";

import { useWallHover } from "../wallHover";
import { cameraHue } from "./glare";
import { useGlareState } from "./store";

type P3 = readonly [number, number, number];

/** A fan of triangles over a convex polygon, flat `[x, y, z, …]`. */
export function fan(poly: readonly P3[]): number[] {
  const out: number[] = [];
  for (let i = 1; i + 1 < poly.length; i++) out.push(...poly[0]!, ...poly[i]!, ...poly[i + 1]!);
  return out;
}

function outline(poly: readonly P3[], color: Color, opacity: number): LineLoop {
  const line = new LineLoop(
    new BufferGeometry().setAttribute("position", new Float32BufferAttribute(poly.flat(), 3)),
    new LineBasicMaterial({ color, transparent: true, opacity, depthTest: false }),
  );
  line.renderOrder = 10;
  return line;
}

function fill(triangles: number[], color: Color, opacity: number): Mesh {
  const mesh = new Mesh(
    new BufferGeometry().setAttribute("position", new Float32BufferAttribute(triangles, 3)),
    new MeshBasicMaterial({ color, transparent: true, opacity, side: DoubleSide, depthWrite: false, depthTest: false }),
  );
  mesh.renderOrder = 9;
  return mesh;
}

export function Footprints() {
  const { on, views, cameras } = useGlareState();
  const hover = useWallHover();
  const scene = useSceneColors();
  const group = useMemo(() => {
    const g = new Group();
    if (!on) return g;
    const warn = new Color(scene.warn);
    for (const { camera, glare } of views) {
      if (glare.footprint.length < 3) continue;
      const strong = hover === null || hover === camera;
      const color = new Color(cameraHue(cameras.indexOf(camera), cameras.length));
      g.add(outline(glare.footprint, color, strong ? 1 : 0.3));
      g.add(fill(fan(glare.footprint), color, strong ? 0.12 : 0.04));
      const pieces = glare.overlap.flatMap(fan);
      if (pieces.length > 0) g.add(fill(pieces, warn, strong ? 0.55 : 0.15));
    }
    setLayer(g, GIZMO_LAYER);
    return g;
  }, [on, views, cameras, hover, scene.warn]);
  useEffect(
    () => () => {
      group.traverse((o) => {
        if (o instanceof Mesh || o instanceof LineLoop) {
          const { geometry, material } = o as Mesh<BufferGeometry, MeshBasicMaterial | LineBasicMaterial>;
          geometry.dispose();
          material.dispose();
        }
      });
    },
    [group],
  );
  return <primitive object={group} />;
}
