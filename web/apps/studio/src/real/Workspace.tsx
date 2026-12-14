/**
 * The Real workspace (P20e, P24e): a real dataset's calibration against its twin, beside the pose
 * planner's check on its poses (Twin); and the real run replayed under a light table, its images
 * and its report (Replay). It needs no open cell: a real dataset is its own. Each pane subscribes
 * to its runner itself, so a run's progress re-renders the panes, not the App.
 *
 * In a browser only the replay's cell can be edited and saved: real datasets, twins and replays
 * run in the desktop app.
 */

import { Empty, SegmentedControl } from "@vitavision/ui";
import { type Dispatch, type ReactNode, type SetStateAction, useEffect, useState } from "react";

import { isTauri, parentDir } from "../io/tauri";
import type { Project } from "../io/project";
import { readText } from "../kernel/real";
import type { RealRunner, RealState } from "../state/realRun";
import { useRealRun } from "../state/realRun";
import { ReplayRunner, type ReplayShown, useReplayRun } from "../state/replayRun";
import { PlannerView } from "./PlannerView";
import { REAL_FORM, type RealForm, RealPanel } from "./RealPanel";
import { CellPanel } from "./replay/CellPanel";
import { REPLAY_FORM, type ReplayForm } from "./replay/form";
import { ReplayImages } from "./replay/ReplayImages";
import { ReplayReportView } from "./replay/ReplayReportView";
import { TwinView } from "./TwinView";

export type RealView = "twin" | "replay";

export interface RealWorkspace {
  left: ReactNode;
  main: ReactNode;
  right: ReactNode;
  leftLabel: string;
  rightLabel: string;
}

interface Replay {
  runner: ReplayRunner;
  form: ReplayForm;
  onForm: Dispatch<SetStateAction<ReplayForm>>;
  camera: string;
  onCamera: (camera: string) => void;
}

function ViewSwitch({ view, onView }: { view: RealView; onView: (v: RealView) => void }) {
  return (
    <div className="px-3 pt-3">
      <SegmentedControl
        aria-label="Real view"
        value={view}
        options={[
          { value: "twin", label: "Twin" },
          { value: "replay", label: "Replay" },
        ]}
        onValueChange={(v) => (v === "twin" || v === "replay") && onView(v)}
      />
    </div>
  );
}

function Left({
  runner,
  form,
  onForm,
  view,
  onView,
  replay,
  project,
  native,
}: {
  runner: RealRunner;
  form: RealForm;
  onForm: Dispatch<SetStateAction<RealForm>>;
  view: RealView;
  onView: (v: RealView) => void;
  replay: Replay;
  project: Project | null;
  native: boolean;
}) {
  const state = useRealRun(runner);
  const replayState = useReplayRun(replay.runner);
  // One dataset's replay is never shown beside another's run.
  const dataset = datasetOf(state);
  useEffect(() => replay.runner.keepTo(dataset), [replay.runner, dataset]);
  return (
    <div className="flex h-full min-h-0 flex-col">
      {native && <ViewSwitch view={view} onView={onView} />}
      {view === "twin" ? (
        <RealPanel
          runner={runner}
          state={state}
          form={form}
          onForm={onForm}
          replaying={replayState.running?.dataset ?? null}
        />
      ) : (
        <CellPanel
          form={replay.form}
          onForm={replay.onForm}
          real={state}
          replay={replayState}
          runner={replay.runner}
          project={project}
          native={native}
        />
      )}
    </div>
  );
}

/** The folder of the dataset the real run shown is kept in (`real/<dataset>`), if one is shown. */
function datasetOf(state: RealState): string | null {
  return state.calibrated ? parentDir(state.calibrated.run) : null;
}

/** The replay shown, if it replays the dataset shown (a replay may end while another is). */
function shownWith(shown: ReplayShown | null, state: RealState): ReplayShown | null {
  return shown !== null && shown.dataset === datasetOf(state) ? shown : null;
}

/** The camera the replay views show: the one chosen, if the replay has it, else its first. */
function cameraOf(chosen: string, cameras: readonly string[]): string {
  return cameras.includes(chosen) ? chosen : (cameras[0] ?? "");
}

function Main({
  runner,
  view,
  replay,
  native,
}: {
  runner: RealRunner;
  view: RealView;
  replay: Replay;
  native: boolean;
}) {
  const state = useRealRun(runner);
  const { report } = state;
  const shown = shownWith(useReplayRun(replay.runner).shown, state);
  if (view === "replay") {
    if (!native) {
      return (
        <div className="grid h-full place-items-center">
          <Empty>
            Real datasets, their twins and replays run in the desktop app. Here you can edit and save a cell.
          </Empty>
        </div>
      );
    }
    return (
      <div className="h-full min-h-0 p-3">
        {shown ? (
          <ReplayImages
            shown={shown}
            camera={cameraOf(
              replay.camera,
              shown.report.cameras.map((c) => c.camera),
            )}
            onCamera={replay.onCamera}
          />
        ) : (
          <div className="grid h-full place-items-center">
            <Empty>Replay the real run under a light table, or show a replay kept beside it.</Empty>
          </div>
        )}
      </div>
    );
  }
  return (
    <div className="h-full min-h-0 overflow-auto p-4">
      {report ? (
        <TwinView report={report} />
      ) : (
        <div className="grid h-full place-items-center">
          <Empty>Choose a real dataset and twin it, or show one twinned before.</Empty>
        </div>
      )}
    </div>
  );
}

function Right({ runner, view, replay }: { runner: RealRunner; view: RealView; replay: Replay }) {
  const state = useRealRun(runner);
  const replayState = useReplayRun(replay.runner);
  const running = replayState.running;
  const shown = shownWith(replayState.shown, state);
  if (view === "twin") {
    return <PlannerView runner={runner} state={state} replaying={running?.dataset ?? null} />;
  }
  if (!shown) {
    return (
      <div className="grid h-full place-items-center p-4">
        <Empty>The replay's report shows here.</Empty>
      </div>
    );
  }
  return (
    <ReplayReportView
      name={shown.name}
      report={shown.report}
      twin={state.report}
      onUseCell={
        running
          ? null
          : () =>
              replay.onForm((f) => ({
                ...f,
                cell: shown.report.cell,
                origin: `${shown.folder}/cell.json`,
                name: shown.name,
              }))
      }
    />
  );
}

export function useRealWorkspace(runner: RealRunner, project: Project | null, active = true): RealWorkspace {
  const native = isTauri();
  // The forms and the replay runner outlive the panes, so a workspace switch keeps them.
  const [form, setForm] = useState(REAL_FORM);
  const [replayForm, setReplayForm] = useState(REPLAY_FORM);
  const [replayRunner] = useState(() => new ReplayRunner(readText, runner.refresh));
  const [chosenView, setView] = useState<RealView>("twin");
  const [camera, setCamera] = useState("");
  // A browser has the replay's cell only.
  const view: RealView = native ? chosenView : "replay";
  if (!active) {
    return {
      left: null,
      main: null,
      right: null,
      leftLabel: view === "twin" ? "Real dataset" : "Replay cell",
      rightLabel: view === "twin" ? "Planner" : "Replay report",
    };
  }
  const replay: Replay = { runner: replayRunner, form: replayForm, onForm: setReplayForm, camera, onCamera: setCamera };
  return {
    left: (
      <Left
        runner={runner}
        form={form}
        onForm={setForm}
        view={view}
        onView={setView}
        replay={replay}
        project={project}
        native={native}
      />
    ),
    main: <Main runner={runner} view={view} replay={replay} native={native} />,
    right: native ? (
      <Right runner={runner} view={view} replay={replay} />
    ) : (
      <div className="grid h-full place-items-center p-4">
        <Empty>A replay's report shows here, in the desktop app.</Empty>
      </div>
    ),
    leftLabel: view === "twin" ? "Real dataset" : "Replay cell",
    rightLabel: view === "twin" ? "Planner" : "Replay report",
  };
}
