import type { LaserSpec } from "@etendue/wasm";
import type { ThreeEvent } from "@react-three/fiber";
import { useFrame } from "@react-three/fiber";
import { useFrameTree } from "@vitavision/three-react";
import { useCallback, useEffect, useMemo } from "react";
import { Color } from "three";

import { lighting } from "../lighting/store";
import { onBeforeDraw } from "../preview/beforeDraw";
import { DEFAULT_LASER_POWER_W, frameOf } from "./laserGeometry";
import { LaserSheetObject } from "./laserSheetObject";
import { wavelengthColor } from "./wavelength";

/** A planar target a laser can draw on: its frame's name, half extents and white reflectance. */
export interface SheetTarget {
  id: string;
  half: readonly [number, number];
  white: number;
}

/**
 * A line laser's light sheet (mount it in the laser's `AtFrame`): its fan cut where it meets a
 * target or the table (`tableZ`, world), and — in a laser frame (`stripe`) — the stripe it
 * draws on each target, on the physical layer so the camera previews see it. The stripe glows
 * at the radiance its power spread over the line gives a white surface (`ρ·P / (π·l·w)`), so
 * it is as bright against the station's light as the laser makes it. The sheet itself is a
 * gizmo, for the 3-D view only. It follows the poses in the 3-D view (`useFrame`) and in every
 * camera preview (`onBeforeDraw`). The lasers fire one at a time, each with its camera: a
 * camera's preview shows only its own laser's stripe (a laser with no camera shows in none),
 * unless the diagnostic `others` is on; the 3-D view shows every stripe (the design view).
 */
export function LaserSheet({
  laser,
  targets,
  tableZ,
  stripe,
  pixelAngle,
  active = false,
  onSelect,
}: {
  laser: LaserSpec;
  targets: readonly SheetTarget[];
  tableZ: number | null;
  stripe: boolean;
  /** The angle a pixel of the laser's camera subtends (`lighting/stripeMeter.ts`), rad. */
  pixelAngle: number;
  active?: boolean;
  onSelect?: (() => void) | undefined;
}) {
  const runtime = useFrameTree();
  const color = useMemo(() => new Color(...wavelengthColor(laser.wavelength_nm)), [laser.wavelength_nm]);
  const sheet = useMemo(() => new LaserSheetObject(targets.length), [targets.length]);
  useEffect(() => () => sheet.dispose(), [sheet]);
  useEffect(() => sheet.setStyle(color, active, stripe), [sheet, color, active, stripe]);

  const update = useCallback(
    (view: string | null) => {
      sheet.setCaptured(view === null || view === laser.camera || lighting.get().others);
      const object = runtime.frame(laser.id);
      if (!object) return;
      sheet.update({
        laser: object.matrixWorld.elements,
        halfAngle: laser.fan_half_angle,
        length: laser.fan_length,
        targets: targets.map((t) => {
          const o = runtime.frame(t.id);
          return o ? { frame: frameOf(o.matrixWorld.elements), halfWidth: t.half[0], halfHeight: t.half[1] } : null;
        }),
        whites: targets.map((t) => t.white),
        tableZ,
        stripe,
        power: laser.power_w ?? DEFAULT_LASER_POWER_W,
        width: 2 * laser.beam_waist_m,
        pixelAngle,
      });
    },
    [runtime, sheet, laser, targets, tableZ, stripe, pixelAngle],
  );

  useFrame(() => update(null));
  useEffect(() => onBeforeDraw(runtime, update), [runtime, update]);

  return (
    <primitive
      object={sheet}
      {...(onSelect && {
        onClick: (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          onSelect();
        },
      })}
    />
  );
}
