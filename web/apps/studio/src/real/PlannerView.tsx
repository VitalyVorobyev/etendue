/**
 * The pose planner on the real cell's own poses (P20c, `etendue real split-half`): the planner's
 * predicted system σ of the real pose set, on the twin with the noise learnt from the real run,
 * against the real calibration's σ and a split-half estimate (the halves of the views calibrated
 * on their own). Planning new poses for a real cell needs its robot model and candidate poses,
 * which a real dataset does not have: this checks the planner's prediction where it can be
 * checked.
 */

import { Button, Field, NumberInput, ProgressBar, Table } from "@vitavision/ui";
import { Play, Square } from "lucide-react";
import { useState } from "react";

import { formatValue } from "../calibrate/ParamStatsView";
import type { GroupRow, SplitHalfView } from "../kernel/real";
import type { RealRunner, RealState } from "../state/realRun";
import { deg, mm, px } from "../units";
import { parentDir } from "../io/tauri";
import { Num, Ratio } from "./Figures";
import { REPLAY_IN_FLIGHT } from "./RealPanel";

function Result({ s }: { s: SplitHalfView }) {
  const m = s.model;
  return (
    <div className="flex flex-col gap-3 text-xs" data-testid="split-half">
      <dl className="grid grid-cols-2 gap-2">
        {(
          [
            ["Planner", s.planner_mm],
            ["Real", s.real_mm],
            ["Split-half", s.split_half_mm],
            ["Planner, exact robot poses", s.planner_exact_robot_mm],
          ] as const
        ).map(([label, v]) => (
          <div key={label} className="flex flex-col">
            <dt className="text-fg-muted">{label} σ</dt>
            <dd className="font-mono">
              <Num value={v}>{v == null ? "—" : mm(v / 1e3, 3)}</Num>
            </dd>
          </div>
        ))}
      </dl>
      <p>
        Planner / split-half: <Ratio value={s.ratio} /> over {s.views} views ({s.splits.length} splits,{" "}
        <span className="font-mono">{s.procedure}</span>). With 30–40 views a split-half σ moves by 20–30 % from one
        draw to the next, so read it as an indication, not a verdict.
      </p>
      <p className="text-fg-muted">
        The planner's noise: {px(m.pixel_sigma_px, 4)} per axis
        {m.robot
          ? `, robot ${deg(m.robot.rot_sigma_rad, 4)} and ${mm(m.robot.trans_sigma_m, 3)}`
          : ", exact robot poses"}
        {m.view_scatter != null ? `, view scatter ${m.view_scatter.toFixed(2)}` : ""}.
      </p>
      <Table
        columns={[
          { key: "group", header: "Parameters", cell: (g: GroupRow) => g.group },
          { key: "unit", header: "Unit", cell: (g: GroupRow) => g.unit },
          {
            key: "planner",
            header: "Planner σ",
            numeric: true,
            cell: (g: GroupRow) => <Num value={g.planner}>{formatValue(g.planner ?? undefined)}</Num>,
          },
          {
            key: "real",
            header: "Real / planner",
            numeric: true,
            cell: (g: GroupRow) => <Ratio value={g.real_ratio} />,
          },
          {
            key: "split",
            header: "Split-half / planner",
            numeric: true,
            cell: (g: GroupRow) => <Ratio value={g.split_ratio} />,
          },
        ]}
        rows={s.groups}
        rowKey={(g) => g.group}
        caption="The planner's σ per parameter group"
      />
      {s.failed.length > 0 && (
        <ul className="font-mono text-fg-muted">
          {s.failed.map((f) => (
            <li key={f}>left out: {f}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function PlannerView({
  runner,
  state,
  replaying,
}: {
  runner: RealRunner;
  state: RealState;
  /** The folder of the dataset a replay in flight replays, if any. */
  replaying: string | null;
}) {
  const [random, setRandom] = useState(8);
  const [seed, setSeed] = useState(0);
  const running = state.running;
  const mine = running?.step === "split_half" ? running : null;
  const p = mine?.progress;
  const calibrated = state.calibrated;
  const blocked = !calibrated
    ? "Calibrate a dataset first"
    : replaying !== null && parentDir(calibrated.run) === replaying
      ? REPLAY_IN_FLIGHT
      : null;
  return (
    <div className="flex min-h-0 flex-col gap-3 overflow-auto p-4" data-testid="planner-panel">
      <h2 className="text-sm font-medium">The planner on these poses</h2>
      <p className="text-xs text-fg-muted">
        The pose planner's system σ for this cell's own views (the twin, with the noise learnt from the real run),
        against the real σ and a split-half estimate: each half of the views calibrated alone, over several splits.
      </p>
      <div className="flex flex-wrap items-end gap-3">
        <Field label="Random splits">
          <NumberInput value={random} min={0} step={1} onValueChange={(v) => setRandom(Math.max(0, Math.round(v)))} />
        </Field>
        <Field label="Seed">
          <NumberInput value={seed} min={0} step={1} onValueChange={(v) => setSeed(Math.max(0, Math.round(v)))} />
        </Field>
        {mine ? (
          <Button icon={<Square className="size-4" />} variant="ghost" onClick={runner.cancel}>
            Cancel
          </Button>
        ) : (
          <Button
            icon={<Play className="size-4" />}
            disabled={running !== null || blocked !== null}
            title={blocked ?? undefined}
            onClick={() => void runner.checkPlanner(random, seed)}
          >
            Check the planner
          </Button>
        )}
      </div>
      {blocked === REPLAY_IN_FLIGHT && (
        <p className="text-[11px] text-fg-muted" data-testid="planner-blocked">
          {blocked}
        </p>
      )}
      {mine && (
        <ProgressBar
          fraction={p && p.total > 0 ? p.done / p.total : 0}
          label={p ? `Calibrating halves: ${p.done} of ${p.total}` : "Twinning the real run…"}
          aria-label="Split-half check"
        />
      )}
      {state.splitHalf ? (
        <Result s={state.splitHalf} />
      ) : (
        !mine && <p className="text-xs text-fg-muted">No split-half check of this dataset yet.</p>
      )}
    </div>
  );
}
