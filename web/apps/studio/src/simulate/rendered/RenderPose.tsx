/**
 * "Render this pose", a fold of the Simulate controls panel: the playhead's pose rendered with Blender for
 * every camera (target frame, and each camera's laser frame with its own laser only), with the
 * cell's photometric document and the scene's lights, then detected; the wall shows it while the
 * playhead stays at that pose. Every value is the document's or the scene's until changed here,
 * and a changed one is marked as an override. The render is the pipeline's (`etendue_cli`).
 */

import { Badge, Button, Callout, NumberInput, ProgressBar, SegmentedControl, Select, Switch } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";
import { Camera, RotateCcw, Square } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";

import type { FileSource } from "../../io/source";
import { parentDir } from "../../io/tauri";
import type { Baked } from "../../kernel/etendue";
import { type BlenderStatus, blenderStatus } from "../../kernel/native";
import { exposureFor } from "../../lighting/exposure";
import { lighting } from "../../lighting/store";
import { STAGES } from "../../panels/DatasetPanel";
import { type DatasetRunner, useDatasetRun } from "../../state/datasetRun";
import {
  type Overrides,
  type PhotometricDoc,
  QUALITY_SAMPLES,
  documentFor,
  photometricDocs,
  previewRequest,
  sameJoints,
} from "./preview";
import { usePoseSettings } from "./renderPoseStore";

/** One value: the document's, or an override marked as such with a way back. */
function Setting({
  label,
  unit,
  scale,
  document,
  value,
  min,
  onValue,
  disabled,
  width = "w-24",
}: {
  label: string;
  unit: string;
  /** Display units per SI unit. */
  scale: number;
  document: number | null;
  value: number | null;
  min: number;
  onValue: (v: number | null) => void;
  disabled: boolean;
  /** The field's width class. */
  width?: string;
}) {
  const shown = value ?? document;
  return (
    <span className="flex items-center gap-1" data-testid={`setting-${label}`}>
      <span>{label}</span>
      <span className={width}>
        <NumberInput
          aria-label={label}
          value={shown === null ? null : Number((shown * scale).toPrecision(4))}
          min={min}
          unit={unit}
          onValueChange={(v) => onValue(v / scale)}
          disabled={disabled}
          className="h-6 text-[11px]"
        />
      </span>
      {value === null ? (
        <span className="text-fg-subtle">{document === null ? "not set" : "document"}</span>
      ) : (
        <>
          <Badge tone="info">override</Badge>
          <Button
            size="sm"
            variant="ghost"
            icon={<RotateCcw className="size-3" />}
            aria-label={`${label}: the document's`}
            onClick={() => onValue(null)}
            disabled={disabled}
          />
        </>
      )}
    </span>
  );
}

/**
 * The live preview's exposure, following the target frame's: its metered exposure (taken as the
 * document's) times the overrides' ratio to the document, locked; metered again without one.
 */
function followInPreview(ratio: number): void {
  if (ratio === 1) {
    lighting.set({ auto: true });
    return;
  }
  const { metered } = lighting.get();
  const base = metered !== null && metered > 0 ? exposureFor(metered) : 1;
  lighting.set({ auto: false, ev: Math.log2(base * ratio) });
}

function Row({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <span className="w-20 shrink-0 font-medium text-fg">{title}</span>
      {children}
    </div>
  );
}

export function RenderPose({
  current,
  playhead,
  runner,
  project,
  output,
}: {
  current: Baked;
  playhead: Playhead;
  runner: DatasetRunner;
  /** Where the photometric documents are: the open project's folder. */
  project: { source: FileSource; root: string } | null;
  /** The scratch dataset's folder, or null when nothing can be written. */
  output: string | null;
}) {
  const { scene, origin, scenario, label } = current.loaded;
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  const lights = scene.lights ?? [];
  const hasLasers = (scene.lasers ?? []).length > 0;
  const k = usePlayhead(playhead);
  const joints = current.baked.samples[k]?.joint_positions ?? [];
  const { run, purpose, previewFailure, preview } = useDatasetRun(runner);
  const [docs, setDocs] = useState<{ project: object; docs: PhotometricDoc[] } | null>(null);
  const [{ chosen, overrides, quality }, setSettings] = usePoseSettings(origin ?? `label:${label}`);
  const setChosen = (chosen: string | null) => setSettings({ chosen });
  const setOverrides = (o: Overrides | ((o: Overrides) => Overrides)) =>
    setSettings((s) => ({ overrides: typeof o === "function" ? o(s.overrides) : o }));
  const [blender, setBlender] = useState<BlenderStatus | null>(null);

  useEffect(() => {
    if (!project) return;
    let live = true;
    void photometricDocs(project.source, project.root).then((found) => {
      if (live) setDocs({ project, docs: found });
    });
    return () => {
      live = false;
    };
  }, [project]);
  useEffect(() => {
    let live = true;
    void blenderStatus(origin === null ? null : parentDir(origin))
      .catch(() => null)
      .then((s) => live && setBlender(s));
    return () => {
      live = false;
    };
  }, [origin]);

  const found = docs !== null && docs.project === project ? docs.docs : null;
  const doc = found?.find((d) => d.name === chosen) ?? (found ? documentFor(found, cameras) : null);
  const running = run !== null;
  const mine = purpose === "preview";
  const set = (patch: Partial<Overrides>) => setOverrides((o) => ({ ...o, ...patch }));
  // The target frame's exposure × gain against the document's, which the live preview follows.
  const ratioOf = (o: Overrides) =>
    doc === null
      ? 1
      : ((o.exposureS ?? doc.exposureS ?? 1) * (o.gainDnPerElectron ?? doc.gainDnPerElectron ?? 1)) /
        ((doc.exposureS ?? 1) * (doc.gainDnPerElectron ?? 1));
  const setTarget = (patch: Partial<Overrides>) => {
    const next = { ...overrides, ...patch };
    setOverrides(next);
    followInPreview(ratioOf(next));
  };
  const ratio = ratioOf(overrides);
  const setLight = (id: string, v: number | "off" | null) =>
    setOverrides((o) => {
      const next = { ...o.lights };
      if (v === null) delete next[id];
      else next[id] = v;
      return { ...o, lights: next };
    });
  const blocked =
    output === null
      ? "Rendering a pose needs a project opened for writing: it goes to the project's datasets/_preview."
      : found !== null && found.length === 0
        ? "The project has no photometric document (photometric*.json, which etendue station import writes)."
        : blender !== null && !blender.found
          ? `Blender was not found${blender.message ? `: ${blender.message}` : ""}.`
          : null;
  const shownAt = preview ? current.baked.samples.findIndex((s) => sameJoints(s.joint_positions, preview.joints)) : -1;
  const start = () => {
    if (!doc || output === null) return;
    runner.renderPose(
      previewRequest({
        scene,
        origin,
        dt: scenario?.dt ?? 0.01,
        robots: current.baked.robots.map((r) => r.id),
        joints,
        output,
        document: doc,
        overrides,
        quality,
      }),
      joints.map((q) => [...q]),
    );
  };
  const step = mine ? (run?.step ?? null) : null;

  return (
    <div className="flex min-w-0 flex-col gap-1.5 text-[11px] text-fg-muted" data-testid="render-pose">
      <Row title="Document">
        <span className="w-56 max-w-full">
          <Select
            aria-label="Photometric document"
            value={doc?.name ?? ""}
            onValueChange={(v) => setChosen(v === "" ? null : v)}
            options={(found ?? []).map((d) => ({ value: d.name, label: d.name }))}
            disabled={running || !found || found.length === 0}
            className="h-6 text-[11px]"
          />
        </span>
        {doc && (
          <span data-testid="render-pose-doc">
            {doc.cameras.length > 0 ? `blur of ${doc.cameras.length} cameras` : "no camera blur"}
            {doc.bits !== null ? ` · ${doc.bits} bit` : ""}
          </span>
        )}
        {blender?.found && (
          <span className={blender.message ? "text-warn" : undefined} title={blender.message ?? blender.exe}>
            Blender {blender.version}
            {blender.message ? ` (pinned ${blender.pin ?? "?"})` : ""}
          </span>
        )}
      </Row>
      {doc && (
        <>
          <Row title="Target frame">
            <Setting
              label="exposure"
              unit="ms"
              scale={1e3}
              document={doc.exposureS}
              value={overrides.exposureS}
              min={0.001}
              onValue={(exposureS) => setTarget({ exposureS })}
              disabled={running}
            />
            <Setting
              label="gain"
              unit="DN/e⁻"
              scale={1}
              document={doc.gainDnPerElectron}
              value={overrides.gainDnPerElectron}
              min={1e-6}
              onValue={(gainDnPerElectron) => setTarget({ gainDnPerElectron })}
              disabled={running}
              width="w-32"
            />
            {ratio !== 1 && (
              <span title="The live preview's exposure is locked at its metered one times this ratio to the document">
                live preview ×{ratio.toPrecision(3)}
              </span>
            )}
          </Row>
          {hasLasers && (
            <Row title="Laser frame">
              <Setting
                label="laser exposure"
                unit="µs"
                scale={1e6}
                document={doc.laserFrame?.exposureS ?? null}
                value={overrides.laserExposureS}
                min={0.1}
                onValue={(laserExposureS) => set({ laserExposureS })}
                disabled={running}
              />
              <Setting
                label="laser gain"
                unit="×"
                scale={1}
                document={doc.laserFrame?.gain ?? null}
                value={overrides.laserGain}
                min={0.01}
                onValue={(laserGain) => set({ laserGain })}
                disabled={running}
              />
              <span>each camera with its own laser only</span>
            </Row>
          )}
          <Row title="Lights">
            {lights.length === 0 && <span>the scene has none</span>}
            {lights.map((l) => {
              const over = overrides.lights[l.id];
              return (
                <span key={l.id} className="flex items-center gap-1" data-testid={`light-${l.id}`}>
                  <Switch
                    checked={over !== "off"}
                    onCheckedChange={(on) => setLight(l.id, on ? null : "off")}
                    label={l.id}
                    disabled={running}
                  />
                  {over !== "off" && (
                    <Setting
                      label={`${l.id} power`}
                      unit="W"
                      scale={1}
                      document={l.power_w}
                      value={typeof over === "number" ? over : null}
                      min={0}
                      onValue={(v) => setLight(l.id, v)}
                      disabled={running}
                    />
                  )}
                  {over === "off" && <Badge tone="info">override: off</Badge>}
                </span>
              );
            })}
          </Row>
        </>
      )}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <SegmentedControl
          aria-label="Render quality"
          value={quality}
          options={[
            { value: "quick", label: `Quick (${QUALITY_SAMPLES.quick} spp)` },
            { value: "final", label: `Final (${QUALITY_SAMPLES.final} spp)` },
          ]}
          onValueChange={(v) => (v === "quick" || v === "final") && setSettings({ quality: v })}
          disabled={running}
        />
        {mine ? (
          <Button size="sm" icon={<Square className="size-3.5" />} onClick={runner.cancel}>
            Cancel
          </Button>
        ) : (
          <Button
            size="sm"
            variant="primary"
            icon={<Camera className="size-3.5" />}
            onClick={start}
            disabled={running || blocked !== null || !doc}
            title={running ? "A dataset run is going" : (blocked ?? undefined)}
            data-testid="render-pose-start"
          >
            Render this pose
          </Button>
        )}
        {mine && (
          <span className="w-64 max-w-full">
            <ProgressBar
              fraction={step && step.total > 0 ? step.done / step.total : 0}
              label={step ? `${STAGES[step.stage]}: ${step.done} of ${step.total}` : "Starting…"}
              aria-label="Render this pose"
            />
          </span>
        )}
        {!running && preview && (
          <span data-testid="render-pose-status">
            {shownAt === k
              ? "The wall shows this pose's render."
              : shownAt >= 0
                ? "The render is of another sample."
                : "The render is of a pose the program no longer has."}
            {shownAt >= 0 && shownAt !== k && (
              <Button size="sm" variant="ghost" onClick={() => playhead.set(shownAt)}>
                Go to it
              </Button>
            )}
          </span>
        )}
        {blocked !== null && <span className="text-warn">{blocked}</span>}
      </div>
      {mine && run && run.log.length > 0 && (
        <pre className="max-h-16 overflow-hidden font-mono text-[10px] whitespace-pre-wrap text-fg-subtle">
          {run.log.slice(-3).join("\n")}
        </pre>
      )}
      {previewFailure !== null && !running && (
        <Callout tone="error" title="The render did not run">
          <span data-testid="render-pose-failure">{previewFailure}</span>
        </Callout>
      )}
    </div>
  );
}
