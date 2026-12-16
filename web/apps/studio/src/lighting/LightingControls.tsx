import { InfoHint, SegmentedControl, Slider, ToggleChip } from "@vitavision/ui";

import { EV_RANGE, type LightingMode, exposureOf, laserExposed, lighting, useLighting } from "./store";
import { LASER_FRAME_STATION } from "./stripeMeter";

const MODES: { value: LightingMode; label: string }[] = [
  { value: "physical", label: "Physical" },
  { value: "presentation", label: "Presentation" },
  { value: "schematic", label: "Schematic" },
];

const MODE_HINT: Record<LightingMode, string> = {
  physical:
    "Lit by the cell's own lights at their power, with one exposure for this view and every camera preview. " +
    "A real-time approximation (area lights, no shadows or interreflection): the Blender photometric render " +
    "is the reference. A faint fill in this view keeps unlit parts legible; the previews have none.",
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
export function ExposureControl({ hasLights }: { hasLights: boolean }) {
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
      {hasLights && state.metered === null && <span className="text-[11px] text-warn">No light reaches a target</span>}
      {laserExposed(state) && (
        <InfoHint label="About the laser frame">
          {`Laser frame: exposed for the stripes (the brightest at a fixed level over the captures), and the ` +
            `station light shown at 1/${Math.round(1 / LASER_FRAME_STATION)} of its target-frame level. Assumed: the ` +
            `scene sets no laser-frame exposure or station level.`}
        </InfoHint>
      )}
      {laserExposed(state) && (
        <span className="text-[11px] text-fg-muted" data-testid="laser-frame-exposure">
          laser frame · station ×1/{Math.round(1 / LASER_FRAME_STATION)} (assumed)
        </span>
      )}
    </div>
  );
}
