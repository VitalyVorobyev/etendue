/** The light, the camera and the polarising films of the material view. */

import { NumberInput, Section, Slider, Switch } from "@vitavision/ui";

import { type FilmSetting, MAX_ANGLE, type MaterialSetting } from "./geometry";
import { percent, withUnit } from "../units";

function Row({
  label,
  name,
  value,
  text,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  name: string;
  value: number;
  text: string;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
}) {
  return (
    <div className="grid grid-cols-[5.5rem_1fr] items-center gap-x-2">
      <span className="text-xs text-fg-muted">{label}</span>
      <Slider
        aria-label={name}
        value={value}
        min={min}
        max={max}
        step={step}
        onValueChange={onChange}
        readout={<span className="w-12 text-right font-mono text-xs">{text}</span>}
      />
    </div>
  );
}

function Film({ label, film, onChange }: { label: string; film: FilmSetting; onChange: (f: FilmSetting) => void }) {
  return (
    <>
      <Switch checked={film.on} label={label} onCheckedChange={(on) => onChange({ ...film, on })} />
      {film.on && (
        <Row
          label="axis"
          name={`${label}: axis`}
          value={film.angle}
          text={withUnit(film.angle, 0, "°")}
          min={0}
          max={180}
          step={1}
          onChange={(angle) => onChange({ ...film, angle })}
        />
      )}
    </>
  );
}

export function MaterialControls({
  setting,
  onChange,
}: {
  setting: MaterialSetting;
  onChange: (s: MaterialSetting) => void;
}) {
  const put = (change: Partial<MaterialSetting>) => onChange({ ...setting, ...change });
  const degrees = (v: number) => withUnit(v, 0, "°");
  return (
    <>
      <Section title="Light and camera">
        <div className="space-y-2">
          <Row
            label="light"
            name="Light angle"
            value={setting.light}
            text={degrees(setting.light)}
            min={0}
            max={MAX_ANGLE}
            step={1}
            onChange={(light) => put({ light })}
          />
          <Row
            label="camera"
            name="Camera angle"
            value={setting.view}
            text={degrees(setting.view)}
            min={-MAX_ANGLE}
            max={MAX_ANGLE}
            step={1}
            onChange={(view) => put({ view })}
          />
          <Row
            label="light size"
            name="Light's apparent size"
            value={setting.size}
            text={degrees(setting.size)}
            min={1}
            max={60}
            step={1}
            onChange={(size) => put({ size })}
          />
          <p className="text-[11px] text-fg-muted">
            Angles are from the surface&apos;s normal. A negative camera angle is on the side the light is mirrored to.
          </p>
        </div>
      </Section>
      <Section title="Polarising films">
        <div className="space-y-2">
          <Film label="On the light" film={setting.lightFilm} onChange={(lightFilm) => put({ lightFilm })} />
          <Film label="On the camera" film={setting.cameraFilm} onChange={(cameraFilm) => put({ cameraFilm })} />
          <p className="text-[11px] text-fg-muted">
            0° is across the plane of the light and the camera, 90° in it. Films 90° apart are crossed.
          </p>
          <div className="grid grid-cols-[5.5rem_1fr] items-center gap-x-2 gap-y-1.5">
            <span className="text-xs text-fg-muted">transmittance</span>
            <NumberInput
              aria-label="Film transmittance along its axis"
              value={setting.transmittance}
              min={0.01}
              max={1}
              step={0.05}
              precision={2}
              onValueChange={(transmittance) => put({ transmittance })}
            />
            <span className="text-xs text-fg-muted">extinction</span>
            <NumberInput
              aria-label="Film extinction ratio"
              value={setting.extinction}
              min={1}
              max={1e6}
              step="any"
              precision={0}
              onValueChange={(extinction) => put({ extinction })}
            />
          </div>
          <Row
            label="scrambled"
            name="Share of the print's light that loses its polarisation"
            value={setting.depolarisation}
            text={percent(setting.depolarisation)}
            min={0}
            max={1}
            step={0.01}
            onChange={(depolarisation) => put({ depolarisation })}
          />
          <p className="text-[11px] text-fg-muted">
            Scrambled: the share of the print&apos;s own light that loses its polarisation. An assumption until
            measured; paper and e-paper scramble most of it.
          </p>
        </div>
      </Section>
    </>
  );
}
