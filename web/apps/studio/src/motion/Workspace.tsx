/**
 * The Motion workspace: the program (with its motion report), jogging a robot at the playhead
 * (P12), the pose generator, and the joint chart. The 3-D view is the studio's; this gives it the
 * jogged robot's poses and handle, the generator's candidates and each robot's TCP path.
 */

import type { FrameTreeRuntime } from "@vitavision/three";
import { Button, Empty, Panel, SegmentedControl, Select } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import type { GeneratedPoses } from "@etendue/wasm";
import { ChevronDown, ChevronUp, Pin } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";

import type { Baked } from "../kernel/etendue";
import type { PoseOverride } from "../kernel/posed";
import { usePlayheadSelect } from "../kernel/useThrottled";
import { GeneratorPanel } from "../panels/GeneratorPanel";
import { JointChart, type JointQuantity } from "../panels/JointChart";
import { StepList } from "../panels/StepList";
import type { GizmoTarget, Viewport } from "../panels/Viewport";
import { type Jog, bakedQ, jogOverrides, motionSteps, reteach, robotFrames, teach } from "../robot/jog";
import { JogPanel } from "../robot/JogPanel";
import { stepAt, tcpPath } from "../scene/TcpPath";
import type { Studio } from "../state/studio";
import { toastFailure } from "../panels/KernelError";
import { seconds } from "../units";

export interface JogSnapshot {
  jog: Jog;
  baked: unknown;
  overrides: readonly PoseOverride[];
}

export interface JogStore {
  get: () => JogSnapshot | null;
  set: (next: JogSnapshot | null) => void;
  subscribe: (listener: () => void) => () => void;
}

function createJogStore(): JogStore {
  let current: JogSnapshot | null = null;
  const listeners = new Set<() => void>();
  return {
    get: () => current,
    set: (next) => {
      current = next;
      for (const l of listeners) l();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

type ViewportProps = Parameters<typeof Viewport>[0];

type MotionPanel = "program" | "generate" | "jog";

export interface MotionWorkspace {
  /** The program, the jog or the generator. */
  right: ReactNode;
  /** The joint chart, under the 3-D view. */
  chart: ReactNode;
  /** Live jog store (subscribable without re-rendering App). */
  jogStore: JogStore;
  /** The jogged robot's TCP handle. */
  gizmo: GizmoTarget | null;
  /** The generator's candidates, while it shows. */
  candidates: GeneratedPoses["candidates"] | null;
  /** Each robot's TCP over the program, with the step at the playhead. */
  paths: NonNullable<ViewportProps["paths"]>;
  /** The robot whose joints the chart shows (and whose motion the exports export). */
  shownRobot: string | null;
}

function LiveJogPane({
  jogStore,
  defaultJog,
  current,
  onJog,
  onReset,
  onTeach,
  steps,
  defaultStep,
  onReteach,
}: {
  jogStore: JogStore;
  defaultJog: Jog;
  current: Baked;
  onJog: (jog: Jog) => void;
  onReset: (robot: string) => void;
  onTeach: (capture: boolean) => void;
  steps: readonly { index: number; label: string }[];
  defaultStep: number | null;
  onReteach: (index: number) => void;
}) {
  const snap = useSyncExternalStore(jogStore.subscribe, jogStore.get, jogStore.get);
  const activeJog =
    snap && snap.baked === current.baked && snap.jog.k === defaultJog.k && snap.jog.robot === defaultJog.robot
      ? snap.jog
      : defaultJog;
  return (
    <JogPanel
      session={current.session}
      robots={current.loaded.robots}
      jog={activeJog}
      onJog={onJog}
      onReset={onReset}
      onTeach={onTeach}
      steps={steps}
      defaultStep={defaultStep}
      onReteach={onReteach}
    />
  );
}

export function useMotionWorkspace({
  active,
  studio,
  current,
  opened,
  playing,
  playhead,
  runtime,
  selectedRobot,
}: {
  /** Whether the workspace shows: what it computes is computed only then. */
  active: boolean;
  studio: Studio;
  current: Baked | null;
  /** The open document's number: the generator starts again for another. */
  opened: number;
  playing: boolean;
  playhead: Playhead;
  runtime: FrameTreeRuntime | null;
  /** The robot of the selection, if any. */
  selectedRobot: string | null;
}): MotionWorkspace {
  const [panel, setPanel] = useState<MotionPanel>("program");
  const [jogStore] = useState(() => createJogStore());
  const [jogRobot, setJogRobot] = useState<string | null>(null);
  const [preview, setPreview] = useState<GeneratedPoses | null>(null);
  const [chartRobot, setChartRobot] = useState<string | null>(null);
  const [chartOpen, setChartOpen] = useState(true);
  const [quantity, setQuantity] = useState<JointQuantity>("position");

  const jogging = current !== null && active && panel === "jog" && !playing;
  // The playhead only while jogging: following it always would re-render the studio as it plays.
  const k = usePlayheadSelect(playhead, 50, jogging ? (i) => i : null) ?? 0;
  const jogFrames = useMemo(() => {
    const robot = jogRobot ?? current?.loaded.scene.robots?.[0]?.id;
    return robot && current ? { robot, frames: robotFrames(current.loaded.robots, robot) } : null;
  }, [current, jogRobot]);
  const defaultJog = useMemo<Jog | null>(() => {
    if (!jogging || !current || !jogFrames) return null;
    const q = bakedQ(current.baked, jogFrames.robot, k);
    return q ? { robot: jogFrames.robot, q, k } : null;
  }, [jogging, current, jogFrames, k]);
  useEffect(() => {
    const snap = jogStore.get();
    if (!snap) return;
    if (
      !defaultJog ||
      !current ||
      snap.baked !== current.baked ||
      snap.jog.k !== defaultJog.k ||
      snap.jog.robot !== defaultJog.robot
    ) {
      jogStore.set(null);
    }
  }, [jogStore, defaultJog, current]);
  const liveJogNow = useCallback((): Jog | null => {
    if (!defaultJog || !current) return null;
    const snap = jogStore.get();
    return snap && snap.baked === current.baked && snap.jog.k === defaultJog.k && snap.jog.robot === defaultJog.robot
      ? snap.jog
      : defaultJog;
  }, [defaultJog, current, jogStore]);
  const updateJog = useCallback(
    (j: Jog) => {
      if (!current || !runtime || !jogFrames?.frames) return;
      const ov = jogOverrides(
        current.session,
        runtime,
        current.loaded.scene,
        current.baked.frames,
        jogFrames.frames.base,
        j,
      );
      jogStore.set({ jog: j, baked: current.baked, overrides: ov });
    },
    [current, runtime, jogFrames, jogStore],
  );
  const gizmo: GizmoTarget | null = useMemo(
    () =>
      defaultJog && current && jogFrames?.frames
        ? {
            frame: jogFrames.frames.tcp,
            parent: jogFrames.frames.base,
            placement: () => {
              const j = liveJogNow() ?? defaultJog;
              return current.session.robotTcp(j.robot, j.q).base_se3_tcp;
            },
            onPreview: (pose) => {
              const j = liveJogNow() ?? defaultJog;
              const answer = current.session.robotIk(j.robot, pose, j.q, { restarts: 0 });
              updateJog({ ...j, q: answer.converged ? answer.q : j.q, unreachable: !answer.converged });
            },
            onCommit: () => {},
            onCancel: () => {},
          }
        : null,
    [defaultJog, current, jogFrames, liveJogNow, updateJog],
  );

  const scenario = current?.loaded.scenario ?? null;
  // The motion report (computed when the workspace shows).
  const report = useMemo(() => {
    if (!active || !current?.loaded.scenario) return null;
    try {
      return current.session.motionReport(current.loaded.scenario);
    } catch {
      return null;
    }
  }, [active, current]);
  const unresolved = scenario?.steps.some((s) => s.type === "ptp_pose" && s.q === undefined) ?? false;
  const resolveIk = () => {
    if (!current || !scenario) return;
    try {
      studio.setScenario(current.session.resolveScenario(scenario), "resolve IK");
    } catch (e) {
      toastFailure("Could not resolve IK", e);
    }
  };

  // Each robot's TCP over the program, the motion at (or that led to) the playhead highlighted.
  const tcpPaths = useMemo(
    () =>
      current
        ? (current.loaded.scene.robots ?? []).flatMap((r) => {
            const frames = robotFrames(current.loaded.robots, r.id);
            const path = frames && tcpPath(current.baked, frames.tcp);
            return path ? [path] : [];
          })
        : [],
    [current],
  );
  const pathStep =
    usePlayheadSelect(
      playhead,
      50,
      active && current ? (i) => stepAt(report, current.baked.samples[i]?.t ?? 0, true) : null,
    ) ?? -1;
  const paths = useMemo(
    () => ({ data: tcpPaths, report, current: pathStep, onSeek: (i: number) => playhead.set(i) }),
    [tcpPaths, report, pathStep, playhead],
  );

  // The jogged robot's steps, any of which can be re-taught at the jogged pose; the last that ran
  // by the playhead is offered first.
  const jogRobotId = defaultJog?.robot ?? null;
  const jogK = defaultJog?.k ?? null;
  const jogSteps = useMemo(
    () => (jogRobotId ? motionSteps(current?.loaded.scenario ?? null, jogRobotId) : []),
    [jogRobotId, current],
  );
  const jogStep = useMemo(
    () =>
      jogK !== null
        ? (jogSteps.filter((s) => s.index <= stepAt(report, current?.baked.samples[jogK]?.t ?? 0)).at(-1)?.index ??
          null)
        : null,
    [jogK, jogSteps, report, current],
  );
  const reteachJog = (index: number) => {
    const j = liveJogNow();
    const step = scenario?.steps[index];
    if (!j || !current || !scenario || !step) return;
    const next = reteach(step, j.q, current.session.robotTcp(j.robot, j.q).base_se3_tcp);
    if (next) {
      jogStore.set(null);
      studio.setScenario(
        { ...scenario, steps: scenario.steps.map((s, i) => (i === index ? next : s)) },
        `re-teach step ${index + 1}`,
      );
    }
  };
  // The jogged pose as a program step (and a capture), the playhead at its end.
  const teachJog = (capture: boolean) => {
    const j = liveJogNow();
    if (!j || !current) return;
    const tcp = current.session.robotTcp(j.robot, j.q).base_se3_tcp;
    if (
      studio.setScenario(
        teach(current.loaded.scenario, j.robot, j.q, tcp, capture),
        capture ? "teach a capture" : "teach a pose",
      )
    ) {
      jogStore.set(null);
      const baked = studio.get().current?.baked;
      if (baked) playhead.set(baked.samples.length - 1);
    }
  };

  const robots = useMemo(() => current?.baked.robots ?? [], [current]);
  const shownRobot = robots.find((r) => r.id === chartRobot)?.id ?? selectedRobot ?? robots[0]?.id ?? null;

  const right = current ? (
    <div className="flex h-full min-h-0 flex-col">
      <div className="border-b border-line p-2">
        <SegmentedControl
          value={panel}
          options={[
            { value: "program", label: "Program" },
            { value: "jog", label: "Jog" },
            { value: "generate", label: "Generate poses" },
          ]}
          onValueChange={(v) => {
            if (v === "program" || v === "generate" || v === "jog") setPanel(v);
            if (v === "jog") studio.setPlaying(false);
          }}
          aria-label="Motion panel"
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {panel === "jog" ? (
          defaultJog ? (
            <LiveJogPane
              jogStore={jogStore}
              defaultJog={defaultJog}
              current={current}
              onJog={updateJog}
              onReset={(robot) => {
                jogStore.set(null);
                setJogRobot(robot);
              }}
              onTeach={teachJog}
              steps={jogSteps}
              defaultStep={jogStep}
              onReteach={reteachJog}
            />
          ) : (
            <Empty>{playing ? "Pause to jog." : "The cell has no robot to jog."}</Empty>
          )
        ) : panel === "generate" ? (
          <GeneratorPanel
            key={opened}
            session={current.session}
            scene={current.loaded.scene}
            initial={current.loaded.scenario?.generator ?? null}
            onPreview={setPreview}
            onApply={(generated) => {
              if (studio.setScenario(generated.scenario, "generate poses")) setPanel("program");
            }}
          />
        ) : (
          <Panel
            title="Program"
            bodyClassName="p-0"
            actions={
              <Button
                size="sm"
                variant="ghost"
                icon={<Pin className="size-3.5" />}
                disabled={!unresolved}
                title={
                  unresolved
                    ? "Store every PTP pose's joint configuration, so the IK branch can never change"
                    : "Every PTP pose's configuration is stored"
                }
                onClick={resolveIk}
              >
                Resolve IK
              </Button>
            }
          >
            {report && (
              <div
                className="border-b border-line px-3 py-2 font-mono text-xs text-fg-muted"
                data-testid="motion-summary"
              >
                {seconds(report.duration_s, 2)} · {report.captures} captures ·{" "}
                {report.steps.reduce((n, s) => n + (s.warnings?.length ?? 0), 0)} warnings
              </div>
            )}
            <StepList
              scenario={current.loaded.scenario}
              baked={current.baked}
              report={report}
              playhead={playhead}
              onSteps={(steps, label) =>
                current.loaded.scenario && studio.setScenario({ ...current.loaded.scenario, steps }, label)
              }
            />
          </Panel>
        )}
      </div>
    </div>
  ) : null;

  const chart = useMemo(
    () =>
      current && robots.length > 0 ? (
        <div className={`flex shrink-0 flex-col border-t border-line bg-surface ${chartOpen ? "h-60" : ""}`}>
          <div className="flex h-8 items-center gap-2 px-2">
            <Button
              variant="ghost"
              size="sm"
              icon={chartOpen ? <ChevronDown className="size-4" /> : <ChevronUp className="size-4" />}
              onClick={() => setChartOpen(!chartOpen)}
              aria-expanded={chartOpen}
            >
              Joints
            </Button>
            {robots.length > 1 && shownRobot && (
              <Select
                aria-label="Robot"
                value={shownRobot}
                options={robots.map((r) => ({ value: r.id, label: r.id }))}
                onValueChange={(v) => v !== "" && setChartRobot(v)}
                className="w-40"
              />
            )}
            {chartOpen && (
              <SegmentedControl
                value={quantity}
                options={[
                  { value: "position", label: "Position" },
                  { value: "velocity", label: "Velocity" },
                  { value: "acceleration", label: "Acceleration" },
                ]}
                onValueChange={(v) => v !== "" && setQuantity(v as JointQuantity)}
                aria-label="Joint quantity"
              />
            )}
          </div>
          {chartOpen && shownRobot && (
            <div className="min-h-0 flex-1 px-2 pb-2">
              <JointChart
                baked={current.baked}
                robot={shownRobot}
                joints={current.loaded.robots.find((r) => r.id === shownRobot)?.manifest.joints ?? []}
                quantity={quantity}
                playhead={playhead}
                height={150}
              />
            </div>
          )}
        </div>
      ) : null,
    [current, robots, shownRobot, chartOpen, quantity, playhead],
  );

  return {
    right,
    chart,
    jogStore,
    gizmo,
    candidates: active && panel === "generate" ? (preview?.candidates ?? null) : null,
    paths,
    shownRobot,
  };
}
