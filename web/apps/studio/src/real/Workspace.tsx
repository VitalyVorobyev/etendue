/**
 * The Real workspace (desktop only, P20e): a real dataset's calibration against its twin, beside
 * the pose planner's check on its poses. It needs no open cell: a real dataset is its own. Each
 * pane subscribes to the runner itself, so a run's progress re-renders the panes, not the App.
 */

import { Empty } from "@vitavision/ui";
import { type Dispatch, type ReactNode, type SetStateAction, useState } from "react";

import type { RealRunner } from "../state/realRun";
import { useRealRun } from "../state/realRun";
import { PlannerView } from "./PlannerView";
import { REAL_FORM, type RealForm, RealPanel } from "./RealPanel";
import { TwinView } from "./TwinView";

export interface RealWorkspace {
  left: ReactNode;
  main: ReactNode;
  right: ReactNode;
}

function Left({
  runner,
  form,
  onForm,
}: {
  runner: RealRunner;
  form: RealForm;
  onForm: Dispatch<SetStateAction<RealForm>>;
}) {
  return <RealPanel runner={runner} state={useRealRun(runner)} form={form} onForm={onForm} />;
}

function Main({ runner }: { runner: RealRunner }) {
  const { report } = useRealRun(runner);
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

function Right({ runner }: { runner: RealRunner }) {
  return <PlannerView runner={runner} state={useRealRun(runner)} />;
}

export function useRealWorkspace(runner: RealRunner): RealWorkspace {
  // The form outlives the panel, so a workspace switch keeps the choices.
  const [form, setForm] = useState(REAL_FORM);
  return {
    left: <Left runner={runner} form={form} onForm={setForm} />,
    main: <Main runner={runner} />,
    right: <Right runner={runner} />,
  };
}
