import { InfoHint, SegmentedControl, Slider, ToggleChip } from "@vitavision/ui";

import { irradiance } from "../units";
import { WALLS_NOTE } from "./cellLight";
import { EV_RANGE, type LightingMode, exposureOf, laserExposed, lighting, useLighting } from "./store";
import { LASER_EXPOSURE_S, LASER_FRAME_STATION, TARGET_EXPOSURE_S } from "./stripeMeter";

const MODES: { value: LightingMode; label: string }[] = [
  { value: "physical", label: "Physical" },
  { value: "presentation", label: "Presentation" },
  { value: "schematic", label: "Schematic" },
];

const MODE_HINT: Record<LightingMode, string> = {
  physical:
    "Lit by the cell's own lights at their power, with one exposure for this view and every camera preview. " +
    "A real-time approximation (area lights, no shadows or interreflection): the Blender photometric render " +
    "is the reference. An enclosure's walls are drawn at the radiance its radiosity gives them, and their light " +
    "on the target as a uniform fill. A faint fill in this view keeps unlit parts legible; the previews have none.",
  presentation: "Decor lights of a lit workcell, for pictures: not the cell's light.",
  schematic: "Flat theme colours, no workcell.",
};

/** The viewport style: how the cell is lit (`store.ts`). */
export function LightingModeControl() {
  const { mode } = useLighting();
  return (
    <>
      <SegmentedControl
        aria-label="Lighting"
        value={mode}
        options={MODES}
        onValueChange={(v) =>
          (v === "physical" || v === "presentation" || v === "schematic") && lighting.set({ mode: v })
        }
      />
      <InfoHint label="About the lighting">{MODE_HINT[mode]}</InfoHint>
    </>
  );
}

/**
 * The shared exposure: metered (Auto: the pattern's white at a fixed display level over the
 * program's captures) or locked, so a change of a light's power or size shows. Physical mode only.
 */
export function ExposureControl({ hasLights, enclosed = false }: { hasLights: boolean; enclosed?: boolean }) {
  const state = useLighting();
  if (state.mode !== "physical") return null;
  const ev = Math.log2(exposureOf(state));
  return (
    <div className="flex items-center gap-1.5" data-testid="exposure">
      <ToggleChip
        checked={state.auto}
        onCheckedChange={(auto) => lighting.set({ auto })}
        title="Auto: metered on the target's white over the captures. Off: locked, so a light's power shows."
      >
        Auto exposure
      </ToggleChip>
      {state.auto ? (
        <span className="font-mono text-[11px] text-fg-muted">EV {ev.toFixed(1)}</span>
      ) : (
        <Slider
          aria-label="Exposure (EV)"
          className="w-36"
          min={EV_RANGE[0]}
          max={EV_RANGE[1]}
          step={0.1}
          value={state.ev}
          onValueChange={(v) => lighting.set({ ev: v })}
          readout={<span className="w-10 font-mono text-[11px] text-fg-muted">{state.ev.toFixed(1)}</span>}
        />
      )}
      {!hasLights && (
        <span className="text-[11px] text-warn" data-testid="no-lights">
          No lights in the cell: uniform light shown
        </span>
      )}
      {state.walls !== null && (
        <span
          className="font-mono text-[11px] text-fg-muted"
          title={`The meter counts the enclosure's walls (${irradiance(state.walls)} on the target): ${WALLS_NOTE}`}
          data-testid="walls-metered"
        >
          + walls
        </span>
      )}
      {hasLights && state.metered === null && (
        // In an enclosure the walls carry the light once the cell is solved.
        <span className="text-[11px] text-warn">
          {enclosed && state.walls === null
            ? "No direct light on a target (the walls' light is metered once the cell is solved)"
            : "No light reaches a target"}
        </span>
      )}
      {laserExposed(state) && (
        <InfoHint label="About the laser frame">
          {`Laser frame: a ${Math.round(LASER_EXPOSURE_S * 1e6)} µs snap, exposed for the stripes (the brightest ` +
            `at a fixed level over the captures). The station light is scaled by the exposures' ratio ` +
            `(${Math.round(LASER_EXPOSURE_S * 1e6)} µs against the target frame's ${Math.round(TARGET_EXPOSURE_S * 1e3)} ms, ` +
            `1/${Math.round(1 / LASER_FRAME_STATION)}), so each camera records its stripe on black. The lasers fire ` +
            `one at a time: a camera's image holds only its own laser's stripe. The 3-D view keeps a faint fill ` +
            `for orientation and shows every laser plane together (the design view).`}
        </InfoHint>
      )}
      {laserExposed(state) && (
        <span className="text-[11px] text-fg-muted" data-testid="laser-frame-exposure">
          laser frame · {Math.round(LASER_EXPOSURE_S * 1e6)} µs · 3-D view lit for orientation
        </span>
      )}
    </div>
  );
}
