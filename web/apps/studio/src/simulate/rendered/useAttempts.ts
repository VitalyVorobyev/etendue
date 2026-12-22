import { useMemo, useSyncExternalStore } from "react";

import type { Attempt } from "../../state/attempts";
import { type DatasetRunner, type RunnerState, attemptOf } from "../../state/datasetRun";

const NONE: Pick<RunnerState, "attempts" | "shown" | "compared"> = { attempts: [], shown: null, compared: null };
const none = (): typeof NONE => NONE;
const noSubscribe = (): (() => void) => () => undefined;

/** `runner`'s attempts at `cell`: all of them, the one shown, and the pair when another is beside it. */
export function useAttempts(
  runner: DatasetRunner | null,
  cell: string,
): { attempts: readonly Attempt[]; preview: Attempt | null; pair: readonly [Attempt, Attempt] | null } {
  const { attempts, shown, compared } = useSyncExternalStore(
    runner?.subscribe ?? noSubscribe,
    runner?.get ?? none,
    runner?.get ?? none,
  );
  return useMemo(() => {
    const own = attempts.filter((a) => a.cell === cell);
    const preview = attemptOf({ attempts: own }, shown);
    const other = attemptOf({ attempts: own }, compared);
    return { attempts: own, preview, pair: preview && other ? ([preview, other] as const) : null };
  }, [attempts, shown, compared, cell]);
}
