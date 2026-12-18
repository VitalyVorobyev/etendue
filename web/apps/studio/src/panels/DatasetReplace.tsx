/**
 * Generate never replaces a dataset without saying so: when the output folder already holds one
 * (its ground truth, `gt.json`), the Dataset panel asks first, with what is there (its views and
 * when it was written), and generates only on **Replace**; another output folder keeps it.
 */

import { Button, Callout } from "@vitavision/ui";

import { pathExists } from "../kernel/native";
import { datasetIndex } from "../kernel/renderedDataset";

/** A dataset already in the output folder. */
export interface Existing {
  output: string;
  /** Its views and captures; null when its ground truth does not read. */
  views: number | null;
  captures: number | null;
  /** When its ground truth was written, ms since the epoch (null: not known). */
  writtenMs: number | null;
}

/** The dataset in `output`, if one is there. */
export async function existingDataset(output: string): Promise<Existing | null> {
  if (!(await pathExists(`${output}/gt.json`).catch(() => false))) return null;
  const index = await datasetIndex(output).catch(() => null);
  return {
    output,
    views: index?.views ?? null,
    captures: index?.captures.length ?? null,
    writtenMs: index?.writtenMs ?? null,
  };
}

/** What is there, in words. */
export function describeExisting(e: Existing): string {
  const what =
    e.views === null ? "a dataset whose ground truth does not read" : `${e.views} views of ${e.captures} captures`;
  const when =
    e.writtenMs === null
      ? ""
      : `, written ${new Date(e.writtenMs).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`;
  return `${what}${when}`;
}

/** The question, and its two answers. */
export function ReplaceDataset({
  existing,
  onReplace,
  onKeep,
}: {
  existing: Existing;
  onReplace: () => void;
  onKeep: () => void;
}) {
  const folder = existing.output.split(/[\\/]/).at(-1);
  return (
    <div data-testid="dataset-replace">
      <Callout
        tone="warning"
        title={`Replace the dataset in ${folder}?`}
        actions={
          <>
            <Button size="sm" variant="danger" onClick={onReplace}>
              Replace
            </Button>
            <Button size="sm" variant="ghost" onClick={onKeep}>
              Keep it
            </Button>
          </>
        }
      >
        <span className="text-xs" data-testid="dataset-replace-what">
          It holds {describeExisting(existing)}. Generate replaces it; another output folder keeps it.
        </span>
      </Callout>
    </div>
  );
}
