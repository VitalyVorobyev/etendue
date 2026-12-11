import type { ThreeEvent } from "@react-three/fiber";
import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import { useSceneColors } from "@vitavision/three-react";
import { useEffect, useMemo } from "react";
import { BufferGeometry, Float32BufferAttribute, LineBasicMaterial, LineSegments } from "three";

/** Segments per circle. */
const SEGMENTS = 64;
/** Emission ticks around the ring. */
const TICKS = 4;

/**
 * Line segments of an annular light in its frame: its inner and outer circles in `z = 0`, and
 * `TICKS` normals of length `size` along +Z from the ring's mid-radius, the side it emits on
 * (as `@vitavision/three`'s area-light symbol draws its normal).
 */
export function annulusSegments(inner: number, outer: number, size: number): number[] {
  const v: number[] = [];
  for (const r of inner > 0 ? [inner, outer] : [outer]) {
    for (let i = 0; i < SEGMENTS; i++) {
      const a0 = (2 * Math.PI * i) / SEGMENTS;
      const a1 = (2 * Math.PI * (i + 1)) / SEGMENTS;
      v.push(r * Math.cos(a0), r * Math.sin(a0), 0, r * Math.cos(a1), r * Math.sin(a1), 0);
    }
  }
  const mid = (inner + outer) / 2;
  for (let i = 0; i < TICKS; i++) {
    const a = (2 * Math.PI * i) / TICKS;
    v.push(mid * Math.cos(a), mid * Math.sin(a), 0, mid * Math.cos(a), mid * Math.sin(a), size);
  }
  return v;
}

/**
 * An annular light's wireframe symbol (the light table), in the light frame, drawn in the `warn`
 * token like the other light symbols. On the gizmo layer, so camera images do not show it.
 */
export function AnnulusGizmo({
  inner,
  outer,
  size = 0.05,
  onSelect,
}: {
  /** Inner radius, metres. */
  inner: number;
  /** Outer radius, metres. */
  outer: number;
  /** Length of the emission ticks, metres. */
  size?: number;
  onSelect?: (() => void) | undefined;
}) {
  const colors = useSceneColors();
  const object = useMemo(() => {
    const geometry = new BufferGeometry();
    geometry.setAttribute("position", new Float32BufferAttribute(annulusSegments(inner, outer, size), 3));
    const lines = new LineSegments(geometry, new LineBasicMaterial());
    setLayer(lines, GIZMO_LAYER);
    return lines;
  }, [inner, outer, size]);
  useEffect(() => {
    object.material.color.set(colors.warn);
  }, [object, colors.warn]);
  useEffect(
    () => () => {
      object.geometry.dispose();
      object.material.dispose();
    },
    [object],
  );
  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
        onPointerOver: (e: ThreeEvent<PointerEvent>) => {
          e.stopPropagation();
          document.body.style.cursor = "pointer";
        },
        onPointerOut: () => {
          document.body.style.cursor = "";
        },
      }
    : {};
  return <primitive object={object} {...picking} />;
}
