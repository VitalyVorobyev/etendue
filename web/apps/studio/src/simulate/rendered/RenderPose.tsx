/**
 * "Render this pose", a fold of the camera wall's controls panel: the playhead's pose rendered with Blender for
 * one camera, or every one (target frame, and each camera's laser frame with its own laser only), with the
 * cell's photometric document and the scene's lights, then detected; the wall shows it while the
 * playhead stays at that pose. Every value is the document's or the scene's until changed here,
 * and a changed one is marked as an override. Without a document the shell takes a typical camera.
 * Each render is an attempt, kept with its settings (`state/attempts.ts`). The render is the pipeline's (`etendue_cli`).
 */

import { Button, Callout, InfoHint, ProgressBar, SegmentedControl, Select, StatusDot, Switch } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";
import { Camera, Square } from "lucide-react";

import type { Baked } from "../../kernel/etendue";
import { exposureFor } from "../../lighting/exposure";
import { lighting } from "../../lighting/store";
import { STAGES } from "../../panels/DatasetPanel";
import { freeSlot } from "../../state/attempts";
import { type DatasetRunner, attemptOf, useDatasetRun } from "../../state/datasetRun";
import { blurKey, blurRequest } from "../blur/store";
import { DOC_WHY, type DocPlace, docOptions, resolveDocument, useCellDocs } from "./documents";
import { wallStore, useWall } from "../wallStore";
import { detectorText } from "./detector";
import { useDefaultDetector, useDetectorSection } from "./detectorStore";
import { type Overrides, QUALITY_SAMPLES, previewRequest, sameJoints } from "./preview";
import { useBlenderStatus } from "../panel/useBlenderStatus";
import { OverrideMark, Setting, SettingRows } from "./PoseSetting";
import { ALL_CAMERAS, usePoseSettings } from "./renderPoseStore";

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

export function RenderPose({
  current,
  playhead,
  runner,
  project,
  output,
  lastEdit,
}: {
  current: Baked;
  playhead: Playhead;
  runner: DatasetRunner;
  /** Where the photometric documents are: the open project's folder, and the cell's in it. */
  project: DocPlace | null;
  /** The folder of the cell's scratch datasets, or null when nothing can be written. */
  output: string | null;
  /** The cell's last edit, by its undo label. */
  lastEdit: string | null;
}) {
  const { scene, origin, scenario, label } = current.loaded;
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  const lights = scene.lights ?? [];
  const hasLasers = (scene.lasers ?? []).length > 0;
  const k = usePlayhead(playhead);
  const joints = current.baked.samples[k]?.joint_positions ?? [];
  const state = useDatasetRun(runner);
  const { run, purpose, attemptFailure, attempts } = state;
  const cell = origin ?? `label:${label}`;
  const shown = attemptOf(state, state.shown);
  const preview = shown?.cell === cell ? shown : null;
  const [{ chosen, overrides, quality, camera: asked }, setSettings] = usePoseSettings(cell);
  const { focus } = useWall();
  const camera =
    asked === ALL_CAMERAS
      ? null
      : ([asked, focus].find((c) => c !== null && cameras.includes(c)) ?? cameras[0] ?? null);
  const target = useDefaultDetector(scene);
  const [section] = useDetectorSection(cell);
  const setChosen = (chosen: string | null) => setSettings({ chosen });
  const setOverrides = (o: Overrides | ((o: Overrides) => Overrides)) =>
    setSettings((s) => ({ overrides: typeof o === "function" ? o(s.overrides) : o }));
  const blender = useBlenderStatus(origin);

  const found = useCellDocs(project);
  const choice = found ? resolveDocument(found, cameras, chosen) : null;
  const doc = choice?.doc ?? null;
  const options = found ? docOptions(found) : [];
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
      ? "There is no folder to render into: open a project for writing."
      : cameras.length === 0
        ? "The scene has no camera."
        : blender !== null && !blender.found
          ? `Blender was not found${blender.message ? `: ${blender.message}` : ""}.`
          : null;
  const shownAt = preview ? current.baked.samples.findIndex((s) => sameJoints(s.joint_positions, preview.joints)) : -1;
  const start = () => {
    if (output === null) return;
    const slot = freeSlot(attempts, cell);
    const detector = section ?? target?.settings ?? null;
    const power = (l: (typeof lights)[number]) => {
      const over = overrides.lights[l.id];
      return over === "off" ? "off" : `${Number((over ?? l.power_w).toPrecision(4))} W`;
    };
    const exposure = overrides.exposureS ?? doc?.exposureS ?? null;
    const gain = overrides.gainDnPerElectron ?? doc?.gainDnPerElectron ?? null;
    // Seen alone, the camera rendered fills the wall.
    wallStore.set({ focus: camera, preferRendered: true });
    runner.renderPose({
      cell,
      slot,
      joints: joints.map((q) => [...q]),
      settings: {
        camera: camera ?? "all",
        quality,
        exposure: exposure === null ? "automatic" : `${Number((exposure * 1e3).toPrecision(4))} ms`,
        ...(gain !== null && { gain: `${Number(gain.toPrecision(4))} DN/e⁻` }),
        ...Object.fromEntries(lights.map((l) => [l.id, power(l)])),
        ...(lastEdit !== null && { "last edit": lastEdit }),
        ...(target && detector && { detector: detectorText(target, detector) }),
      },
      request: previewRequest({
        scene,
        origin,
        dt: scenario?.dt ?? 0.01,
        robots: current.baked.robots.map((r) => r.id),
        joints,
        output: `${output}/${slot}`,
        document: doc,
        cameras: camera === null ? [] : [camera],
        detector,
        overrides,
        quality,
        ...(doc && { blur: blurRequest(blurKey(cell, doc.name)) }),
      }),
    });
  };
  const step = mine ? (run?.step ?? null) : null;

  return (
    <div className="flex min-w-0 flex-col gap-1.5 text-[11px] text-fg-muted" data-testid="render-pose">
      {cameras.length > 1 && (
        <Select
          aria-label="Camera to render"
          value={camera ?? "all cameras"}
          onValueChange={(v) => {
            const one = cameras.includes(v) ? v : ALL_CAMERAS;
            setSettings({ camera: one });
            wallStore.set({ focus: one === ALL_CAMERAS ? null : one });
          }}
          options={[
            ...cameras.map((c) => ({ value: c, label: c })),
            { value: "all cameras", label: `all ${cameras.length} cameras` },
          ]}
          disabled={running}
          className="text-xs"
        />
      )}
      {options.length > 0 ? (
        <Select
          aria-label="Photometric document"
          value={doc?.name ?? ""}
          onValueChange={(v) => setChosen(v === "" ? null : v)}
          options={options}
          disabled={running}
          className="text-xs [&>span:first-child]:truncate"
        />
      ) : (
        (found !== null || project === null) && (
          <span data-testid="render-pose-typical">
            A typical camera, exposed automatically.{" "}
            <InfoHint label="About the typical camera">
              The project has no photometric document, so the sensor is a typical one of the cameras' pixel pitch, 8
              bit. A cell whose cameras have no lens, or without a light, renders as a plain picture.
            </InfoHint>
          </span>
        )
      )}
      {choice && (
        <span className="min-w-0 truncate" title={choice.doc.path}>
          <span data-testid="render-pose-doc-why">{DOC_WHY[choice.why]}</span>
          {" · "}
          <span data-testid="render-pose-doc">
            {choice.doc.cameras.length > 0 ? `blur of ${choice.doc.cameras.length} cameras` : "no camera blur"}
            {choice.doc.bits !== null ? ` · ${choice.doc.bits} bit` : ""}
          </span>
        </span>
      )}
      {(doc !== null || found !== null || project === null) && (
        <SettingRows>
          <Setting
            name="exposure"
            unit="ms"
            scale={1e3}
            document={doc?.exposureS ?? null}
            placeholder={doc ? "not set" : "automatic"}
            value={overrides.exposureS}
            min={0.001}
            onValue={(exposureS) => setTarget({ exposureS })}
            disabled={running}
          />
          <Setting
            name="gain"
            unit="DN/e⁻"
            scale={1}
            document={doc?.gainDnPerElectron ?? null}
            placeholder={doc ? "not set" : "full range"}
            value={overrides.gainDnPerElectron}
            min={1e-6}
            onValue={(gainDnPerElectron) => setTarget({ gainDnPerElectron })}
            disabled={running}
          />
          {hasLasers && (
            <>
              <Setting
                name="laser exposure"
                label={
                  <span className="inline-flex items-center gap-1">
                    laser exposure
                    <InfoHint label="About the laser frame">
                      The laser frame: each camera with its own laser only.
                    </InfoHint>
                  </span>
                }
                unit="µs"
                scale={1e6}
                document={doc?.laserFrame?.exposureS ?? null}
                value={overrides.laserExposureS}
                min={0.1}
                onValue={(laserExposureS) => set({ laserExposureS })}
                disabled={running}
              />
              <Setting
                name="laser gain"
                unit="×"
                scale={1}
                document={doc?.laserFrame?.gain ?? null}
                value={overrides.laserGain}
                min={0.01}
                onValue={(laserGain) => set({ laserGain })}
                disabled={running}
              />
            </>
          )}
          {lights.map((l) => {
            const over = overrides.lights[l.id];
            const toggle = (
              <Switch
                checked={over !== "off"}
                onCheckedChange={(on) => setLight(l.id, on ? null : "off")}
                label={<span className="text-[11px] text-fg-muted">{l.id}</span>}
                className="items-center gap-1.5"
                disabled={running}
              />
            );
            return (
              <div key={l.id} className="contents" data-testid={`light-${l.id}`}>
                {over === "off" ? (
                  <>
                    <span className="min-w-0 truncate">{toggle}</span>
                    <span className="px-2.5 text-xs text-fg-subtle">off</span>
                    <span className="flex items-center justify-end gap-1">
                      <OverrideMark text="override: off" />
                      <span className="size-6" aria-hidden />
                    </span>
                  </>
                ) : (
                  <Setting
                    name={`${l.id} power`}
                    label={toggle}
                    unit="W"
                    scale={1}
                    document={l.power_w}
                    value={typeof over === "number" ? over : null}
                    min={0}
                    onValue={(v) => setLight(l.id, v)}
                    disabled={running}
                  />
                )}
              </div>
            );
          })}
        </SettingRows>
      )}
      {doc && lights.length === 0 && <span>The scene has no lights.</span>}
      {doc && ratio !== 1 && (
        <span title="The live preview's exposure is locked at its metered one times this ratio to the document">
          live preview ×{ratio.toPrecision(3)}
        </span>
      )}
      <div className="flex min-w-0 items-center gap-2">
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
          <Button className="ml-auto" icon={<Square className="size-3.5" />} onClick={runner.cancel}>
            Cancel
          </Button>
        ) : (
          <Button
            variant="primary"
            className="ml-auto"
            icon={<Camera className="size-3.5" />}
            onClick={start}
            disabled={running || blocked !== null || target === undefined || (project !== null && found === null)}
            aria-label="Render this pose"
            title={running ? "A dataset run is going" : (blocked ?? "Render this pose")}
            data-testid="render-pose-start"
          >
            Render
          </Button>
        )}
      </div>
      {mine && (
        <ProgressBar
          fraction={step && step.total > 0 ? step.done / step.total : 0}
          label={step ? `${STAGES[step.stage]}: ${step.done} of ${step.total}` : "Starting…"}
          aria-label="Render this pose"
        />
      )}
      {!running && preview && (
        <span className="flex min-w-0 items-center gap-2">
          <StatusDot tone={shownAt === k ? "normal" : "neutral"} className="min-w-0 text-[11px]">
            <span className="truncate" data-testid="render-pose-status">
              {shownAt === k
                ? `Attempt ${preview.n} is shown.`
                : shownAt >= 0
                  ? "The render is of another sample."
                  : "The render is of a pose the program no longer has."}
            </span>
          </StatusDot>
          {shownAt >= 0 && shownAt !== k && (
            <Button size="sm" variant="ghost" className="ml-auto" onClick={() => playhead.set(shownAt)}>
              Go to it
            </Button>
          )}
        </span>
      )}
      {blocked !== null && <span className="text-warn">{blocked}</span>}
      {mine && run && run.log.length > 0 && (
        <pre className="max-h-16 overflow-hidden font-mono text-[10px] whitespace-pre-wrap text-fg-subtle">
          {run.log.slice(-3).join("\n")}
        </pre>
      )}
      {attemptFailure !== null && !running && (
        <Callout tone="error" title="The attempt failed">
          <span data-testid="render-pose-failure">{attemptFailure}</span>
        </Callout>
      )}
    </div>
  );
}
