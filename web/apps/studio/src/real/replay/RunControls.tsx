/**
 * Starting, following and cancelling a replay (P24e), and the replays kept beside the real run.
 * A replay starts only from its button: an edit never starts one.
 */

import { Button, Callout, Input, ProgressBar, StatusDot } from "@vitavision/ui";
import { Play, Square } from "lucide-react";
import { useEffect, useState } from "react";

import type { BlenderStatus } from "../../kernel/native";
import { type ReplayRunning, type ReplayState, clock, replayFraction, replayLabel } from "../../state/replayRun";
import { Row } from "./Rows";

/** The time since `since`, ticking every second. */
function Elapsed({ since }: { since: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return (
    <span className="font-mono tabular-nums" data-testid="replay-elapsed">
      {clock(now - since)}
    </span>
  );
}

function Running({ running, onCancel }: { running: ReplayRunning; onCancel: () => void }) {
  return (
    <div className="flex flex-col gap-2" data-testid="replay-progress">
      <div className="flex items-center gap-2 text-xs">
        <span className="min-w-0 flex-1 truncate">
          Replaying <span className="font-mono">{running.name}</span> · <Elapsed since={running.startedAt} />
        </span>
        <Button size="sm" variant="danger" icon={<Square className="size-3.5" />} onClick={onCancel}>
          Cancel
        </Button>
      </div>
      <ProgressBar fraction={replayFraction(running)} label={replayLabel(running)} aria-label="Replay" />
      {running.log.length > 0 && (
        <pre className="max-h-24 overflow-auto rounded border border-line bg-canvas p-2 font-mono text-[11px] text-fg-muted">
          {running.log.join("\n")}
        </pre>
      )}
    </div>
  );
}

/** The replay's name, Blender, the button (or the run in flight), and why it cannot start. */
export function RunControls({
  state,
  name,
  onName,
  nameError,
  replaces,
  blocked,
  blender,
  native,
  onStart,
  onCancel,
}: {
  state: ReplayState;
  name: string;
  onName: (name: string) => void;
  nameError: string | null;
  /** The kept replay the name is (in any case), which this one replaces. */
  replaces: string | null;
  /** Why the replay cannot start now (the first reason), or `null`. */
  blocked: string | null;
  blender: BlenderStatus | null;
  /** In the desktop app; a browser cannot replay. */
  native: boolean;
  onStart: () => void;
  onCancel: () => void;
}) {
  const running = state.running;
  return (
    <section aria-label="Replay" className="flex flex-col gap-2 border-t border-line px-3 pt-3">
      <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-2 gap-y-1.5">
        <Row
          label="name"
          title="The replay's folder, beside the real run (replays/<name>)"
          error={nameError ?? undefined}
        >
          <Input
            aria-label="Replay name"
            value={name}
            disabled={running !== null}
            className="h-7 font-mono text-xs"
            onChange={(e) => onName(e.target.value)}
          />
        </Row>
      </div>
      {native && (
        <div className="text-xs" data-testid="replay-blender">
          {blender === null ? (
            <StatusDot tone="neutral">Looking for Blender…</StatusDot>
          ) : blender.found ? (
            <StatusDot tone={blender.message === null ? "normal" : "warning"}>Blender {blender.version}</StatusDot>
          ) : (
            <StatusDot tone="defect">Blender not found</StatusDot>
          )}
          {blender?.message && <p className="mt-1 text-[11px] text-fg-muted">{blender.message}</p>}
        </div>
      )}
      {running ? (
        <Running running={running} onCancel={onCancel} />
      ) : (
        <div className="flex flex-col gap-1">
          <div>
            <Button
              variant="primary"
              icon={<Play className="size-4" />}
              disabled={blocked !== null}
              title={blocked ?? undefined}
              onClick={onStart}
            >
              Replay
            </Button>
          </div>
          {blocked !== null && (
            <p className="text-[11px] text-fg-muted" data-testid="replay-blocked">
              {blocked}
            </p>
          )}
          {native && blocked === null && replaces !== null && (
            <p className="text-[11px] text-warn" data-testid="replay-replaces">
              Replaces the replay kept as <span className="font-mono">{replaces}</span> once this one has its report.
            </p>
          )}
          {native && blocked === null && (
            <p className="text-[11px] text-fg-muted">
              Renders every view of the real run, then detects and calibrates: minutes to tens of minutes.
            </p>
          )}
        </div>
      )}
      {state.failure && (
        <Callout tone="error" title="The replay failed">
          <p className="font-mono text-xs whitespace-pre-wrap">{state.failure}</p>
        </Callout>
      )}
    </section>
  );
}

/** The replays kept beside the real run, to show again. */
export function KeptReplays({
  names,
  shown,
  disabled,
  onShow,
}: {
  names: readonly string[];
  shown: string | null;
  disabled: boolean;
  onShow: (name: string) => void;
}) {
  return (
    <section aria-label="Kept replays" className="flex flex-col gap-2 border-t border-line px-3 pt-3">
      <h3 className="text-xs font-medium">Replayed before</h3>
      {names.length === 0 ? (
        <p className="text-xs text-fg-muted">None yet: they are kept beside the real run, under replays/.</p>
      ) : (
        <ul className="flex flex-col gap-1 text-xs" data-testid="replay-kept">
          {names.map((n) => (
            <li key={n} className="flex items-center gap-2">
              <Button variant="ghost" size="sm" disabled={disabled} onClick={() => onShow(n)}>
                {n}
              </Button>
              {shown === n && <span className="text-fg-muted">shown</span>}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
