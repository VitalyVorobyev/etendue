import type { LightSpec } from "@etendue/wasm";
import { Button, Select } from "@vitavision/ui";

import { PolariserRows } from "./PolariserRows";
import { Fold, RowLabel, Rows } from "./controls/Fold";
import { type FieldLive, SliderRow } from "./controls/SliderRow";
import { setRingRadius } from "../scene/edit";
import { SHAPES, type ShapeType, setAnnulusRadius, setEdges, shapeAs } from "../scene/lightShape";
import { DEG, mm, withUnit } from "../units";

const SHOT_A = [1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0];
const SHOT_B = [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1];

/** A light's power, colour, and station geometry / sector control. */
export function LightDetails({ light, field }: { light: LightSpec; field: FieldLive }) {
  const { shape } = light;
  const summary =
    shape.type === "annulus"
      ? `annulus ${(shape.inner_radius_m * 1000).toFixed(0)}–${mm(shape.outer_radius_m, 0)}`
      : shape.type === "indirect_annular"
        ? `PTFE bowl ${(shape.inner_radius_m * 1000).toFixed(0)}–${mm(shape.outer_radius_m, 0)}`
        : shape.type === "area"
          ? `panel ${shape.size_m.map((v) => (v * 1000).toFixed(0)).join(" × ")} mm`
          : shape.type;

  const setShape = (type: ShapeType) => {
    const live = field<LightSpec["shape"]>((s) => {
      // Only a flat light can wear a polarising film.
      const { film, ...bare } = light;
      return film && (s.type === "area" || s.type === "annulus") ? { ...light, shape: s } : { ...bare, shape: s };
    });
    live?.preview(shapeAs(type, shape));
    live?.commit();
  };
  const setPattern = (weights: number[] | undefined) => {
    if (shape.type !== "indirect_annular") return;
    const nextShape = { ...shape };
    if (weights) nextShape.sector_weights = weights;
    else delete nextShape.sector_weights;
    const live = field<LightSpec["shape"]>((s) => ({ ...light, shape: s }));
    live?.preview(nextShape);
    live?.commit();
  };

  return (
    <Fold title="Light" summary={`${summary} · ${withUnit(light.power_w, 0, "W")}`}>
      <Rows>
        <RowLabel>shape</RowLabel>
        <Select
          aria-label="Light shape"
          value={shape.type}
          options={SHAPES}
          disabled={field<LightSpec["shape"]>((s) => ({ ...light, shape: s })) === null}
          onValueChange={(v) => {
            const chosen = SHAPES.find((s) => s.value === v);
            if (chosen) setShape(chosen.value);
          }}
        />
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
        {(shape.type === "area" || shape.type === "annulus") && (
          <PolariserRows entity={light} axis="the light's x axis" field={field} />
        )}
        {shape.type === "point" && (
          <SliderRow
            label="radius"
            title="Radius of the bulb; 0 is an ideal point"
            value={shape.radius_m}
            scale={1000}
            unit="mm"
            precision={1}
            range={[0, 200]}
            limits={[0, 5000]}
            step={1}
            live={field<number>((v) => ({ ...light, shape: { ...shape, radius_m: v } }))}
          />
        )}
        {shape.type === "spot" && (
          <>
            <SliderRow
              label="cone"
              title="Full angle of the cone"
              value={shape.cone_angle}
              scale={DEG}
              unit="°"
              precision={1}
              range={[1, 170]}
              limits={[0.1, 179.9]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: { ...shape, cone_angle: v } }))}
            />
            <SliderRow
              label="soft edge"
              title="Share of the cone over which its edge fades"
              value={shape.blend}
              precision={2}
              range={[0, 1]}
              limits={[0, 1]}
              step={0.01}
              live={field<number>((v) => ({ ...light, shape: { ...shape, blend: v } }))}
            />
          </>
        )}
        {shape.type === "area" &&
          ([0, 1] as const).map((axis) => (
            <SliderRow
              key={axis}
              label={axis === 0 ? "width" : "length"}
              title={axis === 0 ? "Extent along the light's x axis" : "Extent along the light's y axis"}
              value={shape.size_m[axis]}
              scale={1000}
              unit="mm"
              precision={0}
              range={[1, 2000]}
              limits={[0.1, 20_000]}
              step={1}
              live={field<number>((v) => ({
                ...light,
                shape: { ...shape, size_m: axis === 0 ? [v, shape.size_m[1]] : [shape.size_m[0], v] },
              }))}
            />
          ))}
        {(shape.type === "annulus" || shape.type === "indirect_annular") && (
          <>
            <SliderRow
              label="inner"
              title="Inner radius of the ring"
              value={shape.inner_radius_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[shape.type === "indirect_annular" ? 10 : 0, 1000]}
              limits={[shape.type === "indirect_annular" ? 1 : 0, 10_000]}
              step={1}
              live={field<number>((v) => ({
                ...light,
                shape:
                  shape.type === "annulus"
                    ? setAnnulusRadius(shape, "inner", v)
                    : setRingRadius(shape, "inner", v, 0.001),
              }))}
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
              live={field<number>((v) => ({
                ...light,
                shape:
                  shape.type === "annulus" ? setAnnulusRadius(shape, "outer", v) : setRingRadius(shape, "outer", v),
              }))}
            />
          </>
        )}
        {shape.type === "annulus" &&
          (["inner", "outer"] as const).map((edge) => {
            const widths = { inner: shape.edge_taper?.inner_width_m ?? 0, outer: shape.edge_taper?.outer_width_m ?? 0 };
            return (
              <SliderRow
                key={edge}
                label={`soft ${edge === "inner" ? "in" : "out"}`}
                title={`Width over which the light fades at the ${edge} edge; 0 is a hard edge`}
                value={widths[edge]}
                scale={1000}
                unit="mm"
                precision={0}
                range={[0, 200]}
                limits={[0, 10_000]}
                step={1}
                live={field<number>((v) => {
                  const next = { ...widths, [edge]: v };
                  return { ...light, shape: setEdges(shape, next.inner, next.outer) };
                })}
              />
            );
          })}
        {shape.type === "indirect_annular" && (
          <>
            <SliderRow
              label="bowl rise"
              value={shape.bowl_rise_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[0, 300]}
              limits={[0, 2000]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: { ...shape, bowl_rise_m: v } }))}
            />
            <SliderRow
              label="side wall"
              value={shape.side_wall_height_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[0, 300]}
              limits={[0, 2000]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: { ...shape, side_wall_height_m: v } }))}
            />
            <SliderRow
              label="baffle"
              value={shape.baffle_height_m}
              scale={1000}
              unit="mm"
              precision={0}
              range={[0, 300]}
              limits={[0, 2000]}
              step={1}
              live={field<number>((v) => ({ ...light, shape: { ...shape, baffle_height_m: v } }))}
            />
            <SliderRow
              label="PTFE albedo"
              value={shape.reflector_albedo}
              precision={3}
              range={[0.05, 1]}
              limits={[0.01, 1]}
              step={0.005}
              live={field<number>((v) => ({ ...light, shape: { ...shape, reflector_albedo: v } }))}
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
      {shape.type === "indirect_annular" && (
        <div className="mt-2 flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] text-fg-muted">16-sector pattern:</span>
          <Button size="sm" variant={!shape.sector_weights ? "primary" : "ghost"} onClick={() => setPattern(undefined)}>
            Uniform
          </Button>
          <Button
            size="sm"
            variant={JSON.stringify(shape.sector_weights) === JSON.stringify(SHOT_A) ? "primary" : "ghost"}
            onClick={() => setPattern(SHOT_A)}
          >
            Shot A
          </Button>
          <Button
            size="sm"
            variant={JSON.stringify(shape.sector_weights) === JSON.stringify(SHOT_B) ? "primary" : "ghost"}
            onClick={() => setPattern(SHOT_B)}
          >
            Shot B
          </Button>
        </div>
      )}
    </Fold>
  );
}
