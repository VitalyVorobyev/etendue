/**
 * The 3-D view bar's explanatory aids (`scene/viewAids.ts`): annotations, the section through the
 * rig's axis, and the service envelope with its radius.
 */

import { Cylinder, Scissors, Tags } from "lucide-react";

import { setViewAids, useViewAids } from "../scene/viewAids";
import { IconToggle } from "./IconToggle";

export function ViewAidsBar({ rig }: { rig: boolean }) {
  const aids = useViewAids();
  return (
    <>
      <IconToggle
        label="Annotations"
        hint={
          aids.annotations
            ? "Labels shown. Press to hide them"
            : "Label the cell's parts, lights, rig, target and robot"
        }
        pressed={aids.annotations}
        onPressedChange={(annotations) => setViewAids({ annotations })}
        icon={<Tags />}
      />
      <IconToggle
        label="Section"
        hint={
          aids.section
            ? "Section shown. Press to see the whole cell"
            : "Cut the cell through the rig's axis, the near half away, to see inside"
        }
        pressed={aids.section}
        onPressedChange={(section) => setViewAids({ section })}
        icon={<Scissors />}
      />
      {rig && (
        <IconToggle
          label="Service envelope"
          hint={
            aids.envelope
              ? "Service keep-out shown. Press to hide it"
              : "Show the keep-out about the rig's axis where its head is lifted out from above"
          }
          pressed={aids.envelope}
          onPressedChange={(envelope) => setViewAids({ envelope })}
          icon={<Cylinder />}
        />
      )}
      {rig && aids.envelope && (
        <label className="flex items-center gap-1 px-1 text-xs text-fg-muted">
          r
          <input
            type="number"
            aria-label="Service keep-out radius, mm"
            className="w-14 rounded-control border border-line bg-surface px-1 py-0.5 text-xs text-fg"
            min={20}
            max={1000}
            step={5}
            value={Math.round(aids.envelopeRadius * 1000)}
            onChange={(e) => setViewAids({ envelopeRadius: Number(e.target.value) / 1000 })}
          />
          mm
        </label>
      )}
    </>
  );
}
