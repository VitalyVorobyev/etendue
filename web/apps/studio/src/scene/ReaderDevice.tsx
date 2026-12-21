/**
 * An e-paper reader drawn round its pattern for the 3-D view (`readerGeometry.ts`): a moulded body
 * with rounded corners and softened edges, its display recessed under a thin raised bezel, the
 * display's own white round the pattern, raised page-turn buttons, and on a robot the holder its
 * flange carries (a clamp bar whose jaws wrap the body's edges, a cam lever with a red knob
 * that releases the right-hand jaw, an adapter plate, a flange adapter). On the gizmo layer: the camera previews see the pattern alone, as before.
 */

import { GIZMO_LAYER, setLayer, setShadowFlags } from "@vitavision/three";
import type { ThreeEvent } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";

import type { EinkDeviceSpec } from "./einkDevices";
import { type Flange, type Rect, inset, readerLayout, roundedRect } from "./readerGeometry";

/** A slab of `shape` from z = `z0` to `z1`, its edges rounded by `bevel` (the shape is the slab's face outline). */
function slab(shape: THREE.Shape, z0: number, z1: number, bevel: number): THREE.ExtrudeGeometry {
  const b = Math.min(bevel, (z1 - z0) / 2.5);
  const g = new THREE.ExtrudeGeometry(shape, {
    depth: Math.max(1e-5, z1 - z0 - 2 * b),
    bevelEnabled: b > 0,
    bevelThickness: b,
    bevelSize: b,
    bevelSegments: 3,
    curveSegments: 10,
  });
  g.translate(0, 0, z0 + b);
  return g;
}

/** A rounded-rectangle slab whose outline, bevel included, is `rect`. */
function roundedSlab(rect: Rect, radius: number, z0: number, z1: number, bevel: number): THREE.ExtrudeGeometry {
  const b = Math.min(bevel, (z1 - z0) / 2.5);
  return slab(roundedRect(inset(rect, b), Math.max(0, radius - b)), z0, z1, b);
}

/** A flat band between two rounded rectangles. */
function band(outer: THREE.Shape, hole: THREE.Shape): THREE.ShapeGeometry {
  const s = outer.clone();
  s.holes.push(hole);
  return new THREE.ShapeGeometry(s, 10);
}

const ALUMINIUM = { color: 0xb3b9c0, metalness: 0.85, roughness: 0.32 } as const;
const ANODISED = { color: 0x24272c, metalness: 0.55, roughness: 0.42 } as const;

export function ReaderDevice({
  dev,
  pattern,
  flange,
  white,
  onSelect,
}: {
  dev: EinkDeviceSpec;
  /** The pattern's bounds in the target's frame. */
  pattern: Rect;
  /** Where the robot's flange is in the target's frame; `null` for a reader standing free. */
  flange: Flange | null;
  /** The display's white (linear reflectance), shown round the pattern. */
  white: number;
  onSelect?: (() => void) | undefined;
}) {
  const group = useRef<THREE.Group>(null);
  const key = JSON.stringify([dev.id, pattern, flange]);
  const parts = useMemo(() => {
    const L = readerLayout(dev, pattern, flange);
    const bevel = 0.0009;
    // The body, with the display's window through it as a hole whose edge the bevel softens…
    const shape = roundedRect(inset(L.body, bevel), L.body.radius - bevel);
    shape.holes.push(roundedRect(L.window, L.window.radius));
    const frame = slab(shape, L.back, L.front, bevel);
    // …closed behind the display (a little wider than the window, inside the body's material).
    const grown = { ...L.window, w: L.window.w + 0.001, h: L.window.h + 0.001 };
    const body = slab(roundedRect(grown, L.window.radius + 0.0005), L.back + 0.0002, -0.0008, 0);
    const bezelOuter = { ...L.window, w: L.window.w + 2 * L.bezel, h: L.window.h + 2 * L.bezel };
    const bezel = band(roundedRect(bezelOuter, L.window.radius + L.bezel), roundedRect(L.window, L.window.radius));
    bezel.translate(0, 0, L.front + 0.00015);
    const display = new THREE.ShapeGeometry(roundedRect(L.window, L.window.radius), 10);
    display.translate(0, 0, -0.0004);
    const buttons = L.buttons.map((b) =>
      roundedSlab(b, Math.min(b.w, b.h) / 2.2, L.front - 0.0003, L.front + L.buttonRise, 0.0004),
    );
    const holder = L.holder;
    const metal: THREE.BufferGeometry[] = [];
    const dark: THREE.BufferGeometry[] = [];
    const release: THREE.BufferGeometry[] = [];
    if (holder) {
      const { clamp, plate, flange: f } = holder;
      const left = L.body.cx - L.body.w / 2;
      const right = L.body.cx + L.body.w / 2;
      // The clamp bar across the back, and at each end a jaw round the body's edge with a lip over its front.
      const bar = new THREE.BoxGeometry(right - left + 2 * clamp.jaw, clamp.width, clamp.thickness);
      bar.translate((left + right) / 2, clamp.y, L.back - clamp.thickness / 2);
      dark.push(bar);
      for (const [edge, out] of [
        [left, -1],
        [right, 1],
      ] as const) {
        const depth = L.front + 0.0012 - (L.back - clamp.thickness);
        const jaw = new THREE.BoxGeometry(clamp.jaw, clamp.width, depth);
        jaw.translate(edge + (out * clamp.jaw) / 2, clamp.y, L.back - clamp.thickness + depth / 2);
        const lip = new THREE.BoxGeometry(clamp.lip + clamp.jaw, clamp.width, 0.0012);
        lip.translate(edge + (out * (clamp.jaw - clamp.lip)) / 2, clamp.y, L.front + 0.0006);
        dark.push(jaw, lip);
      }
      metal.push(roundedSlab(plate, plate.radius, f.from, f.from + plate.thickness, 0.0006));
      if (f.to < f.from) {
        const cylinder = new THREE.CylinderGeometry(f.radius, f.radius, f.from - f.to, 48);
        cylinder.rotateX(Math.PI / 2);
        cylinder.translate(f.cx, f.cy, (f.from + f.to) / 2);
        metal.push(cylinder);
      }
      // The release: a cam lever pivoting on a boss by the right-hand jaw, lying along the bar, its red knob toward the middle.
      const behind = L.back - clamp.thickness;
      const pivotX = right - 0.012;
      const boss = new THREE.CylinderGeometry(0.0042, 0.0042, 0.006, 24);
      boss.rotateX(Math.PI / 2);
      boss.translate(pivotX, clamp.y, behind - 0.003);
      metal.push(boss);
      // Clear of the adapter plate: the arm ends short of it.
      const reach = Math.max(0.012, pivotX - (plate.cx + plate.w / 2) - 0.006);
      const arm = new THREE.BoxGeometry(reach, 0.0065, 0.0035);
      arm.translate(pivotX - reach / 2, clamp.y, behind - 0.0045);
      metal.push(arm);
      const knob = new THREE.CylinderGeometry(0.0052, 0.0052, 0.009, 24);
      knob.rotateX(Math.PI / 2);
      knob.translate(pivotX - reach, clamp.y, behind - 0.0065);
      release.push(knob);
      // Screws holding the bar to the plate, either side of the flange.
      for (const sx of [-1, 1]) {
        const screw = new THREE.CylinderGeometry(0.0024, 0.0024, 0.0016, 16);
        screw.rotateX(Math.PI / 2);
        screw.translate(f.cx + sx * 0.028, clamp.y, behind - 0.0008);
        metal.push(screw);
      }
      // Socket-head screws at the plate's corners.
      for (const sx of [-1, 1]) {
        for (const sy of [-1, 1]) {
          const screw = new THREE.CylinderGeometry(0.0028, 0.0028, 0.002, 16);
          screw.rotateX(Math.PI / 2);
          screw.translate(plate.cx + sx * (plate.w / 2 - 0.007), plate.cy + sy * (plate.h / 2 - 0.007), f.from - 0.001);
          metal.push(screw);
        }
      }
    }
    return { body, frame, bezel, display, buttons, metal, dark, release };
    // The layout depends on these values only (`key`).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  useEffect(
    () => () => {
      const { body, frame, bezel, display, buttons, metal, dark, release } = parts;
      [body, frame, bezel, display, ...buttons, ...metal, ...dark, ...release].forEach((g) => g.dispose());
    },
    [parts],
  );
  useEffect(() => {
    if (!group.current) return;
    setLayer(group.current, GIZMO_LAYER);
    setShadowFlags([group.current], { cast: true, receive: true });
  });
  const picking = onSelect
    ? {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      }
    : {};
  return (
    <group ref={group} {...picking}>
      <mesh geometry={parts.frame}>
        <meshPhysicalMaterial color={dev.bodyColor} roughness={0.55} metalness={0} clearcoat={0.15} />
      </mesh>
      <mesh geometry={parts.body}>
        <meshStandardMaterial color={dev.bodyColor} roughness={0.6} metalness={0} />
      </mesh>
      <mesh geometry={parts.bezel}>
        <meshPhysicalMaterial color={dev.bezelColor} roughness={0.3} metalness={0} clearcoat={0.5} />
      </mesh>
      <mesh geometry={parts.display}>
        <meshStandardMaterial color={new THREE.Color().setScalar(white)} roughness={0.8} metalness={0} />
      </mesh>
      {parts.buttons.map((g) => (
        <mesh key={g.uuid} geometry={g}>
          <meshPhysicalMaterial color={0x1b1e23} roughness={0.45} metalness={0.1} clearcoat={0.3} />
        </mesh>
      ))}
      {parts.metal.map((g) => (
        <mesh key={g.uuid} geometry={g}>
          <meshStandardMaterial {...ALUMINIUM} />
        </mesh>
      ))}
      {parts.release.map((g) => (
        <mesh key={g.uuid} geometry={g}>
          <meshPhysicalMaterial color={0xc4161c} roughness={0.35} metalness={0} clearcoat={0.6} />
        </mesh>
      ))}
      {parts.dark.map((g) => (
        <mesh key={g.uuid} geometry={g}>
          <meshStandardMaterial {...ANODISED} />
        </mesh>
      ))}
    </group>
  );
}
