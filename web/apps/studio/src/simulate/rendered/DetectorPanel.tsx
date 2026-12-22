/**
 * The Detector fold of the camera's image: how the target's points are found and placed, every
 * setting calibration-rs's detector takes for it that can change what it finds. A change detects
 * again in the image shown, without rendering, as a new attempt; the next render takes it too.
 */

import { Button, NumberInput, SegmentedControl, Select } from "@vitavision/ui";
import { RotateCcw } from "lucide-react";
import type { ReactNode } from "react";

import type { SceneSpec } from "@etendue/wasm";

import type { DefaultDetector, DetectorSection } from "../../kernel/native";
import { type DatasetRunner, attemptOf, useDatasetRun } from "../../state/datasetRun";
import {
  type NumberSetting,
  REFINERS,
  type RefinerName,
  detectorText,
  numberSettings,
  refinerName,
  withCentres,
  withRefiner,
  withStrategy,
  withUnmatched,
} from "./detector";
import { useDefaultDetector, useDetectorSection } from "./detectorStore";
import { SettingRows } from "./PoseSetting";

function Row({ label, title, children }: { label: string; title?: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 items-center justify-between gap-2">
      <span className="shrink-0" title={title}>
        {label}
      </span>
      <span className="min-w-0">{children}</span>
    </div>
  );
}

function NumberRow({ s, onChange }: { s: NumberSetting; onChange: (section: DetectorSection) => void }) {
  return (
    <div className="contents" data-testid={`detector-${s.name}`}>
      <span className="min-w-0 truncate" title={s.title}>
        {s.name}
      </span>
      <NumberInput
        aria-label={s.name}
        value={s.value ?? s.fallback}
        min={s.min}
        {...(s.max !== undefined && { max: s.max })}
        {...(s.unit !== "" && { unit: s.unit })}
        onValueChange={(v) => v !== (s.value ?? s.fallback) && onChange(s.set(v))}
        className="h-6 text-xs tabular-nums"
      />
      <span className="flex items-center justify-end">
        {s.value === null ? (
          <span className="text-fg-subtle">default</span>
        ) : (
          <Button
            size="sm"
            variant="ghost"
            className="size-6 px-0"
            icon={<RotateCcw className="size-3" />}
            aria-label={`${s.name}: the default`}
            title={`Back to the default, ${s.fallback}${s.unit && ` ${s.unit}`}`}
            onClick={() => onChange(s.set(null))}
          />
        )}
      </span>
    </div>
  );
}

function CornerRows({
  target,
  section,
  onChange,
}: {
  target: DefaultDetector;
  section: DetectorSection;
  onChange: (section: DetectorSection) => void;
}) {
  const c = section.chess_corners ?? {};
  const strategy = c.strategy ?? "chess";
  const refiner = c.refiner ? refinerName(c.refiner) : null;
  const unmatched = c.refiner && "radon_locator" in c.refiner ? (c.refiner.radon_locator.on_unmatched ?? "drop") : null;
  // Radon places what it finds; it takes no refiner but the saddle point, and where the target's
  // detector is not calibration-rs's, none.
  const names = (Object.keys(REFINERS) as RefinerName[]).filter((n) => strategy === "chess" || n === "saddle_point");
  const own = strategy === "radon" || refiner === null;
  return (
    <>
      <Row label="Find corners" title="ChESS is fast; Radon searches the whole image, several times slower">
        <SegmentedControl
          aria-label="Find corners with"
          size="sm"
          value={strategy}
          options={[
            { value: "chess", label: "ChESS" },
            { value: "radon", label: "Radon" },
          ]}
          onValueChange={(v) => {
            if (v !== "chess" && v !== "radon") return;
            const next = withStrategy(section, v);
            // Only the four named settings are taken there: ChESS goes with a refiner, Radon without.
            onChange(
              !target.cornersOnly
                ? next
                : v === "radon"
                  ? { chess_corners: { strategy: "radon" } }
                  : { chess_corners: { refiner: { radon_locator: {} } } },
            );
          }}
        />
      </Row>
      {!(target.cornersOnly && strategy === "radon") && (
        <Row label="Place corners" title="How each corner is placed to a fraction of a pixel">
          <Select
            aria-label="Place corners with"
            value={refiner ?? "own"}
            options={[
              ...(own && !target.cornersOnly ? [{ value: "own", label: "its own localizer" }] : []),
              ...names.map((n) => ({ value: n, label: REFINERS[n] })),
            ]}
            onValueChange={(v) => {
              const name = v === "own" ? null : (v as RefinerName);
              const next = withRefiner(section, name);
              onChange(
                target.cornersOnly && name === "center_of_mass"
                  ? { chess_corners: { strategy: "chess", refiner: { center_of_mass: {} } } }
                  : target.cornersOnly && name !== null
                    ? { chess_corners: { refiner: next.chess_corners!.refiner! } }
                    : next,
              );
            }}
            className="h-6 text-xs"
          />
        </Row>
      )}
      {unmatched !== null && !target.cornersOnly && (
        <Row label="Without a Radon corner" title="What a ChESS corner with no Radon corner near it does">
          <Select
            aria-label="A corner without a Radon corner"
            value={unmatched}
            options={[
              { value: "drop", label: "is dropped" },
              { value: "keep_chess", label: "stays where ChESS put it" },
            ]}
            onValueChange={(v) => (v === "drop" || v === "keep_chess") && onChange(withUnmatched(section, v))}
            className="h-6 text-xs"
          />
        </Row>
      )}
    </>
  );
}

export function DetectorPanel({ scene, cell, runner }: { scene: SceneSpec; cell: string; runner: DatasetRunner }) {
  const target = useDefaultDetector(scene);
  const [chosen, setSection] = useDetectorSection(cell);
  const state = useDatasetRun(runner);
  const shown = attemptOf(state, state.shown);
  const image = shown !== null && shown.cell === cell;
  if (target === undefined) return null;
  if (target === null) return <p className="text-[11px] text-fg-muted">The scene has no target a detector reads.</p>;
  const section = chosen ?? target.settings;
  const change = (next: DetectorSection | null) => {
    setSection(next);
    const used = next ?? target.settings;
    if (image) runner.redetect(used, detectorText(target, used));
  };
  const numbers = numberSettings(target, section);
  return (
    <div className="flex min-w-0 flex-col gap-1.5 text-[11px] text-fg-muted" data-testid="detector-panel">
      {target.kind === "ringgrid" ? (
        <Row
          label="Ring centres"
          title="From the fitted ellipses (fast), or by fitting the blurred ring pattern: for blurred or faint images, about 2.5 times slower"
        >
          <SegmentedControl
            aria-label="Ring centres from"
            size="sm"
            value={section.ringgrid?.center_method ?? "ellipse"}
            options={[
              { value: "ellipse", label: "Ellipses" },
              { value: "photometric", label: "Photometric" },
            ]}
            onValueChange={(v) => (v === "ellipse" || v === "photometric") && change(withCentres(section, v))}
          />
        </Row>
      ) : (
        <CornerRows target={target} section={section} onChange={change} />
      )}
      {numbers.length > 0 && (
        <SettingRows>
          {numbers.map((s) => (
            <NumberRow key={s.name} s={s} onChange={change} />
          ))}
        </SettingRows>
      )}
      <div className="flex min-w-0 items-center gap-2">
        <span className="min-w-0 truncate" data-testid="detector-when">
          {image ? "A change detects again in the image shown." : "The next render is detected with these."}
        </span>
        {chosen !== null && (
          <Button size="sm" variant="ghost" className="ml-auto shrink-0" onClick={() => change(null)}>
            Defaults
          </Button>
        )}
      </div>
    </div>
  );
}
