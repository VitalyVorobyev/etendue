import type { LightSpec } from "@etendue/wasm";
import { Select } from "@vitavision/ui";

import { RowLabel } from "./controls/Fold";
import { type FieldLive, SliderRow } from "./controls/SliderRow";
import { DEG } from "../units";

type Polariser = NonNullable<LightSpec["film"]>;

/** A common sheet: 80 % of the light along its axis, 1/500 of that across it. */
const SHEET: Polariser = { axis_rad: 0, transmittance: 0.8, extinction: 500 };

/** Put a polarising film on a light or a camera, and turn it. */
export function PolariserRows<T extends { film?: Polariser | null | undefined }>({
  entity,
  axis,
  field,
}: {
  entity: T;
  /** What the film's angle is measured from. */
  axis: string;
  field: FieldLive;
}) {
  const film = entity.film ?? null;
  const live = field<Polariser | null>((f) => {
    const { film: _, ...bare } = entity;
    return f ? { ...bare, film: f } : bare;
  });
  return (
    <>
      <RowLabel>polariser</RowLabel>
      <Select
        aria-label="Polarising film"
        value={film ? "film" : "none"}
        options={[
          { value: "none", label: "None" },
          { value: "film", label: "Linear film" },
        ]}
        disabled={live === null}
        onValueChange={(v) => {
          if ((v === "film") === (film !== null)) return;
          live?.preview(v === "film" ? SHEET : null);
          live?.commit();
        }}
      />
      {film && (
        <SliderRow
          label="film angle"
          title={`Angle of the film's axis from ${axis}. Turning it needs no new render.`}
          value={film.axis_rad}
          scale={DEG}
          unit="°"
          precision={1}
          range={[-90, 90]}
          limits={[-360, 360]}
          step={1}
          live={field<number>((axis_rad) => ({ ...entity, film: { ...film, axis_rad } }))}
        />
      )}
    </>
  );
}
