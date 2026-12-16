import type { SurfaceSpec, TargetSpec } from "@etendue/wasm";
import { NumberInput, Section, Select, Switch } from "@vitavision/ui";
import type { ReactNode } from "react";

import { DEFAULT_COVER, DEFAULT_SPECULAR, DEFAULT_SURFACE, setReflectance } from "../scene/edit";
import { DEG } from "../units";

type Specular = NonNullable<SurfaceSpec["specular"]>;
type Cover = NonNullable<SurfaceSpec["cover"]>;

/** A cover's finish when it is turned anti-glare: a 20° lobe. */
const ANTI_GLARE: Cover["finish"] = { type: "anti_glare", lobe_fwhm_rad: 20 / DEG };

function Row({ label, title, children }: { label: string; title?: string | undefined; children: ReactNode }) {
  return (
    <>
      <span className="self-center truncate text-xs text-fg-muted" title={title ?? label}>
        {label}
      </span>
      <div className="min-w-0">{children}</div>
    </>
  );
}

/** A number field; `scale` turns the stored value into the shown one (metres → mm, radians → °). */
function Num({
  label,
  title,
  value,
  onChange,
  min,
  max,
  unit,
  scale = 1,
  precision = 2,
  disabled = false,
}: {
  label: string;
  title?: string | undefined;
  value: number;
  onChange: (v: number) => void;
  disabled?: boolean;
  min: number;
  max?: number | undefined;
  unit?: string | undefined;
  scale?: number;
  precision?: number;
}) {
  return (
    <Row label={label} title={title}>
      <NumberInput
        aria-label={title ?? label}
        value={value * scale}
        unit={unit}
        precision={precision}
        min={min}
        max={max}
        step="any"
        disabled={disabled}
        onValueChange={(v) => onChange(v / scale)}
      />
    </Row>
  );
}

/** A lobe's full width at half maximum, shown in degrees, stored in radians, in (0°, 180°). */
function Lobe({
  label,
  value,
  onChange,
  disabled,
}: {
  label: string;
  value: number;
  onChange: (rad: number) => void;
  disabled: boolean;
}) {
  return (
    <Num
      label="lobe"
      title={`${label}: full width at half maximum`}
      value={value}
      scale={DEG}
      unit="°"
      precision={1}
      min={0.1}
      max={179}
      disabled={disabled}
      onChange={onChange}
    />
  );
}

/**
 * A target's surface optics: off (fixed ink and paper), or its white and black reflectances, its
 * own specular interface and a protective cover, each optional. A change names the field it sets,
 * so a burst of edits of one field undoes together.
 */
export function SurfaceEditor({
  target,
  set,
}: {
  target: TargetSpec;
  /** Apply a change of `field`; `null` for a read-only view. */
  set: ((t: TargetSpec, field: string) => void) | null;
}) {
  const put = (next: SurfaceSpec | null, field: string) => {
    if (!set) return;
    if (next) set({ ...target, surface: next }, field);
    else {
      const { surface: _, ...rest } = target;
      set(rest, field);
    }
  };
  return (
    <Section title="Surface">
      <SurfaceFields surface={target.surface ?? null} put={set ? put : null} optional />
    </Section>
  );
}

/**
 * The fields of a surface (`SurfaceEditor`'s, and a replay cell's, P24e): its reflectances, its
 * specular interface and its cover. `optional`: the surface itself may be turned off (a target's;
 * a cell always has one).
 */
export function SurfaceFields({
  surface,
  put,
  optional = false,
}: {
  surface: SurfaceSpec | null;
  /** Apply a change of `field` (`null`: no surface); `null` for a read-only view. */
  put: ((next: SurfaceSpec | null, field: string) => void) | null;
  optional?: boolean;
}) {
  const specular = surface?.specular ?? null;
  const cover = surface?.cover ?? null;
  const set = (next: SurfaceSpec | null, field: string) => put?.(next, field);
  const setSpecular = (s: Specular | null, field: string) => {
    if (!surface) return;
    const { specular: _, ...rest } = surface;
    set(s ? { ...rest, specular: s } : rest, field);
  };
  const setCover = (c: Cover | null, field: string) => {
    if (!surface) return;
    const { cover: _, ...rest } = surface;
    set(c ? { ...rest, cover: c } : rest, field);
  };
  const disabled = put === null;
  return (
    <div className="space-y-2">
      {optional && (
        <Switch
          checked={surface !== null}
          disabled={disabled}
          onCheckedChange={(on) => set(on ? DEFAULT_SURFACE : null, "surface")}
          label="Surface optics"
          description="Reflectances at the cell's wavelength; off, renders use fixed ink and paper."
        />
      )}
      {surface && (
        <div className="grid grid-cols-[minmax(4.5rem,auto)_1fr] gap-x-3 gap-y-1.5">
          <Num
            disabled={disabled}
            label="white"
            title="White reflectance (diffuse)"
            value={surface.white_reflectance}
            min={0}
            max={1}
            precision={3}
            onChange={(v) => set(setReflectance(surface, "white", v), "white reflectance")}
          />
          <Num
            disabled={disabled}
            label="black"
            title="Black reflectance (diffuse), at most the white"
            value={surface.black_reflectance}
            min={0}
            max={1}
            precision={3}
            onChange={(v) => set(setReflectance(surface, "black", v), "black reflectance")}
          />
        </div>
      )}
      {surface && (
        <Switch
          checked={specular !== null}
          disabled={disabled}
          onCheckedChange={(on) => setSpecular(on ? DEFAULT_SPECULAR : null, "specular")}
          label="Specular interface"
          description="The surface's own glossy front (a film, a laminate)."
        />
      )}
      {specular && (
        <div className="grid grid-cols-[minmax(4.5rem,auto)_1fr] gap-x-3 gap-y-1.5">
          <Num
            disabled={disabled}
            label="index"
            title="Specular refractive index"
            value={specular.refractive_index}
            min={1.001}
            max={4}
            precision={3}
            onChange={(refractive_index) => setSpecular({ ...specular, refractive_index }, "specular index")}
          />
          <Lobe
            disabled={disabled}
            label="Specular lobe"
            value={specular.lobe_fwhm_rad}
            onChange={(lobe_fwhm_rad) => setSpecular({ ...specular, lobe_fwhm_rad }, "specular lobe")}
          />
        </div>
      )}
      {surface && (
        <Switch
          checked={cover !== null}
          disabled={disabled}
          onCheckedChange={(on) => setCover(on ? DEFAULT_COVER : null, "cover")}
          label="Cover"
          description="A transparent protective layer over the pattern."
        />
      )}
      {cover && (
        <div className="grid grid-cols-[minmax(4.5rem,auto)_1fr] gap-x-3 gap-y-1.5">
          <Num
            disabled={disabled}
            label="thickness"
            title="Cover thickness"
            value={cover.thickness_m}
            scale={1000}
            unit="mm"
            min={0.01}
            precision={2}
            onChange={(thickness_m) => setCover({ ...cover, thickness_m }, "cover thickness")}
          />
          <Num
            disabled={disabled}
            label="index"
            title="Cover refractive index"
            value={cover.refractive_index ?? 1.5}
            min={1.001}
            max={4}
            precision={3}
            onChange={(refractive_index) => setCover({ ...cover, refractive_index }, "cover index")}
          />
          <Row label="finish">
            <Select
              aria-label="Cover finish"
              value={cover.finish.type}
              disabled={disabled}
              options={[
                { value: "clear", label: "Clear" },
                { value: "anti_glare", label: "Anti-glare" },
              ]}
              onValueChange={(type) =>
                type !== "" &&
                type !== cover.finish.type &&
                setCover({ ...cover, finish: type === "clear" ? { type: "clear" } : ANTI_GLARE }, "cover finish")
              }
            />
          </Row>
          {cover.finish.type === "anti_glare" && (
            <Lobe
              disabled={disabled}
              label="Anti-glare lobe"
              value={cover.finish.lobe_fwhm_rad}
              onChange={(lobe_fwhm_rad) =>
                setCover({ ...cover, finish: { type: "anti_glare", lobe_fwhm_rad } }, "cover lobe")
              }
            />
          )}
          <Row
            label="laser line"
            title="Where a laser line scatters: on the pattern under a clear cover, on the top of an anti-glare one, unless stated"
          >
            <Select
              aria-label="Laser line scatters on"
              value={cover.laser_scatter ?? "auto"}
              disabled={disabled}
              options={[
                {
                  value: "auto",
                  label: cover.finish.type === "clear" ? "By finish (pattern)" : "By finish (cover top)",
                },
                { value: "pattern", label: "On the pattern" },
                { value: "cover_top", label: "On the cover's top" },
              ]}
              onValueChange={(scatter) => {
                const next = { ...cover };
                if (scatter === "pattern" || scatter === "cover_top") next.laser_scatter = scatter;
                else if (scatter === "auto") delete next.laser_scatter;
                else return;
                setCover(next, "laser line scatter");
              }}
            />
          </Row>
        </div>
      )}
    </div>
  );
}
