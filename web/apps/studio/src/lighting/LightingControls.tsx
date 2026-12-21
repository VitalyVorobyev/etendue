import { InfoHint, Slider, Tooltip } from "@vitavision/ui";
import { Aperture, Info, TriangleAlert } from "lucide-react";

import { IconToggle } from "../panels/IconToggle";
import { irradiance } from "../units";
import { WALLS_NOTE } from "./cellLight";
import { VIEW_WALLS_LIGHT } from "./PhysicalLights";
import { EV_RANGE, exposureOf, laserExposed, lighting, targetExposure, useLighting } from "./store";
import { LASER_EXPOSURE_S, LASER_FRAME_STATION, TARGET_EXPOSURE_S } from "./stripeMeter";

const µs = (s: number) => `${Math.round(s * 1e6)} µs`;

/**
 * The shared exposure, as an icon toggle: metered (auto: the pattern's white at a fixed display
 * level over the program's captures) or locked, when a slider appears beside it so a change of a
 * light's power or size shows. Its tooltip gives the exposure and what the meter counts; a warning
 * mark says when no light reaches a target.
 */
export function ExposureControl({ hasLights, enclosed = false }: { hasLights: boolean; enclosed?: boolean }) {
  const state = useLighting();
  const ev = Math.log2(targetExposure(state));
  const walls =
    state.walls !== null ? ` The meter counts the enclosure's walls (${irradiance(state.walls)} on the target).` : "";
  const laser = laserExposed(state)
    ? ` The cameras show a laser frame: ${µs(LASER_EXPOSURE_S)}, exposed for the stripes (EV ${Math.log2(exposureOf(state)).toFixed(1)}).`
    : "";
  const hint = state.auto
    ? `Auto exposure: metered on the target's white over the captures, EV ${ev.toFixed(1)}.${walls}${laser} Press to lock it, so a light's power shows.`
    : `Exposure locked at EV ${state.ev.toFixed(1)}.${walls}${laser} Press to meter it again.`;
  const warning = !hasLights
    ? { id: "no-lights", text: "No lights in the cell: a uniform light is shown." }
    : state.metered === null
      ? {
          id: "no-light",
          // In an enclosure the walls carry the light once the cell is solved.
          text:
            enclosed && state.walls === null
              ? "No direct light on a target (the walls' light is metered once the cell is solved)."
              : "No light reaches a target.",
        }
      : null;
  return (
    <div className="flex items-center gap-1" data-testid="exposure">
      <IconToggle
        label="Auto exposure"
        hint={hint}
        pressed={state.auto}
        onPressedChange={(auto) => lighting.set({ auto })}
        icon={<Aperture />}
        testId="auto-exposure"
        data={{ "data-ev": ev.toFixed(1), "data-walls": state.walls ?? undefined }}
      />
      {!state.auto && (
        <Slider
          aria-label="Exposure (EV)"
          className="w-28"
          min={EV_RANGE[0]}
          max={EV_RANGE[1]}
          step={0.1}
          value={state.ev}
          onValueChange={(v) => lighting.set({ ev: v })}
          readout={<span className="w-8 font-mono text-[11px] text-fg-muted">{state.ev.toFixed(1)}</span>}
        />
      )}
      {warning && (
        <Tooltip content={warning.text}>
          <span
            role="img"
            tabIndex={0}
            aria-label={warning.text}
            className="inline-flex size-7 items-center justify-center rounded-control text-warn"
            data-testid={warning.id}
          >
            <TriangleAlert className="size-3.5" aria-hidden />
          </span>
        </Tooltip>
      )}
    </div>
  );
}

/**
 * What the view is, in plain words: the one view style, its light, its approximations and its
 * display aids, behind an info mark rather than on screen. `aids`: shadows and reflections are
 * drawn (off on software WebGL).
 */
export function ViewInfo({
  enclosed,
  fill,
  occlusion,
  aids = occlusion,
}: {
  enclosed: boolean;
  fill: boolean;
  occlusion: boolean;
  aids?: boolean;
}) {
  const state = useLighting();
  return (
    <span className="inline-flex size-7 items-center justify-center">
      <InfoHint label="About this view" icon={Info}>
        <span className="flex max-w-80 flex-col gap-1.5" data-testid="view-info">
          <span>
            The cell lit by its own lights at their stated power. A real-time approximation: the Blender photometric
            render is the reference. The camera previews are exposed on the target's white; this view is exposed so the
            brightest wall or white paint stays below white.
          </span>
          {enclosed && (
            <span>
              The enclosure's walls are drawn at the radiance its radiosity solve gives each patch. Their light reaches
              everything else as a smooth light probe (low-order spherical harmonics) taken where the targets are, the
              same at every point of the cell; this view gives it at {Math.round(VIEW_WALLS_LIGHT * 100)} % so shapes
              read, the previews in full. Counted as an empty cell: {WALLS_NOTE}.
            </span>
          )}
          <span>
            The cell's lights cast no shadows: nothing blocks them. They are area lights without interreflection; a
            cover mirrors them. This view maps light to the screen with a filmic curve so bright walls do not clip; the
            camera previews keep a sensor's linear response.
          </span>
          <span>
            {aids
              ? "Display aids of this view, which change no number, meter or camera preview: a key light from above (where the cell's overhead lights are, else the front) casting soft shadows from the robot, the parts, the rig and the target; a faint studio environment that metal reflects; the robot in its maker's paint scheme (a FAIRINO's white with orange-ringed joint caps, grey sleeves and a bare flange; others in their own colours) with a fine orange-peel finish; the parts' materials drawn by name (brushed aluminium, powder coat, opal, polycarbonate…); the lights' faces glowing at their radiance; a studio floor and backdrop, and under a cell that stands on its mounting plane a machine base 0.8 m high (not in the scene); the enclosure's frame, the reader's body and its holder, the cameras' and lasers' housings. Annotations, a section through the rig's axis and the service keep-out are in the toolbar."
              : "Display aids of this view, which change no number, meter or camera preview: a key light from above; the robot in its maker's colours over smoothed normals; a studio floor and backdrop, and a machine base under a cell on its mounting plane; the enclosure's frame, the reader's body and its holder, the cameras' and lasers' housings. No shadows, reflections or surface finish on software WebGL."}
          </span>
          {occlusion && (
            <span>
              Ambient occlusion and a thin outline are a display aid of this view: they darken creases, contacts and
              corners to show depth, and change no number, meter or camera preview.
            </span>
          )}
          {fill && (
            <span>
              A faint fill, in this view only, keeps what the cell's lights leave dark legible; the previews have none.
            </span>
          )}
          {laserExposed(state) && (
            <span>
              {`Laser frame: each camera's preview is a ${µs(LASER_EXPOSURE_S)} snap exposed for the stripes, the ` +
                `station's light scaled by the exposures' ratio (${µs(LASER_EXPOSURE_S)} against the target frame's ` +
                `${Math.round(TARGET_EXPOSURE_S * 1e3)} ms, 1/${Math.round(1 / LASER_FRAME_STATION)}), so it records its ` +
                `stripe on black; the lasers fire one at a time. This view stays at the target frame's exposure and draws ` +
                `every laser plane together (the design view).`}
            </span>
          )}
        </span>
      </InfoHint>
    </span>
  );
}
