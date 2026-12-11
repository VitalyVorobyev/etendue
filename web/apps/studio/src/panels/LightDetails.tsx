import type { LightSpec } from "@etendue/wasm";

import { Fold, Rows } from "./controls/Fold";
import { type FieldLive, SliderRow } from "./controls/SliderRow";
import { setRingRadius } from "../scene/edit";
import { mm, withUnit } from "../units";

/** A light's power and colour, and an annular light's radii (millimetres shown, metres stored). */
export function LightDetails({ light, field }: { light: LightSpec; field: FieldLive }) {
  const { shape } = light;
  const summary =
    shape.type === "annulus"
      ? `annulus ${(shape.inner_radius_m * 1000).toFixed(0)}–${mm(shape.outer_radius_m, 0)}`
      : shape.type;
  return (
    <Fold title="Light" summary={`${summary} · ${withUnit(light.power_w, 0, "W")}`}>
      <Rows>
        <SliderRow
          label="power"
          value={light.power_w}
          unit="W"
          precision={1}
          range={[0, 500]}
          limits={[0, 1e6]}
          step={1}
          live={field<number>((power_w) => ({ ...light, power_w }))}
        />
        {shape.type === "annulus" && (
          <>
            <SliderRow
              label="inner"
              title="Inner radius of the ring"
              value={shape.inner_radius_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[0, 1000]}
              limits={[0, 10_000]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: setRingRadius(shape, "inner", v) }))}
            />
            <SliderRow
              label="outer"
              title="Outer radius of the ring"
              value={shape.outer_radius_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[1, 2000]}
              limits={[1, 10_000]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: setRingRadius(shape, "outer", v) }))}
            />
          </>
        )}
        {(["r", "g", "b"] as const).map((c, i) => (
          <SliderRow
            key={c}
            label={c}
            value={light.color[i]!}
            precision={2}
            range={[0, 1]}
            limits={[0, 1]}
            step={0.01}
            live={field<number>((v) => ({
              ...light,
              color: light.color.map((x, j) => (j === i ? v : x)) as LightSpec["color"],
            }))}
          />
        ))}
      </Rows>
    </Fold>
  );
}
