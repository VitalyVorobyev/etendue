/** The open project: what it tells about itself, then a card per cell with what the cell holds and
 * what its dataset has to show (the desktop app, `cell_results`). */

import { Badge, Button } from "@vitavision/ui";
import { Pencil } from "lucide-react";
import { useEffect, useState } from "react";

import type { Cell, Project, ProjectStory } from "../io/project";
import { fileUrl, isTauri } from "../io/tauri";
import { type CellResult, cellResults } from "../kernel/real";
import { contentsText, projectFolder, resultText } from "./cellText";
import { ProjectStoryEditor, ProjectStoryText } from "./ProjectStoryView";

export function OpenProject({
  project,
  current,
  onCell,
  onTell,
}: {
  project: Project;
  /** The open cell. */
  current: string;
  onCell: (id: string) => void;
  onTell: (story: ProjectStory) => Promise<boolean>;
}) {
  const [editing, setEditing] = useState(false);
  const results = useCellResults(project);
  const { manifest } = project;
  return (
    <section className="rounded-panel border border-line bg-surface p-4" data-testid="open-project">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <h2 className="text-base font-semibold text-fg">{manifest.name}</h2>
            {!project.write && <Badge>read-only</Badge>}
          </div>
          <p className="mt-0.5 font-mono text-[11px] text-fg-muted">{project.location}</p>
        </div>
        {project.write && !editing && (
          <Button size="sm" variant="ghost" icon={<Pencil className="size-3.5" />} onClick={() => setEditing(true)}>
            {manifest.goal ? "Edit summary" : "Write a summary"}
          </Button>
        )}
      </div>
      {editing ? (
        <ProjectStoryEditor project={project} onSave={onTell} onClose={() => setEditing(false)} />
      ) : (
        <ProjectStoryText story={manifest} />
      )}
      {project.cells.length > 0 && (
        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {project.cells.map((c) => (
            <CellCard
              key={c.id}
              cell={c}
              current={c.id === current}
              recommended={c.id === manifest.recommended}
              result={results.get(c.id)}
              onOpen={() => onCell(c.id)}
            />
          ))}
        </div>
      )}
    </section>
  );
}

function CellCard({
  cell,
  current,
  recommended,
  result,
  onOpen,
}: {
  cell: Cell;
  current: boolean;
  recommended: boolean;
  result: CellResult | undefined;
  onOpen: () => void;
}) {
  return (
    <button
      type="button"
      aria-current={current}
      aria-label={cell.title}
      onClick={onOpen}
      className={`flex flex-col overflow-hidden rounded border text-left ${
        current ? "border-signal bg-signal/10" : "border-line hover:border-line-strong"
      }`}
    >
      {result?.image && (
        <img
          src={fileUrl(result.image)}
          alt={`A simulated camera image of ${cell.title}`}
          loading="lazy"
          className="aspect-[3/2] w-full border-b border-line bg-sunken object-cover"
        />
      )}
      <span className="flex flex-col gap-1 p-3">
        <span className="flex items-start justify-between gap-2">
          <span className="text-sm font-medium text-fg">{cell.title}</span>
          {recommended && <Badge tone="info">Look here first</Badge>}
        </span>
        <span className="text-xs text-fg-muted">{contentsText(cell.contents)}</span>
        {result && <span className="text-xs text-fg">{resultText(result)}</span>}
        {cell.description && (
          <span className="line-clamp-3 text-xs text-fg-muted" title={cell.description}>
            {cell.description}
          </span>
        )}
        {cell.title !== cell.id && <span className="font-mono text-[11px] text-fg-muted">{cell.id}</span>}
      </span>
    </button>
  );
}

/** The kept results of the project's cells, by cell; none in a browser. */
function useCellResults(project: Project): ReadonlyMap<string, CellResult> {
  const [results, setResults] = useState<ReadonlyMap<string, CellResult>>(new Map());
  const folder = projectFolder(project);
  const ids = project.cells.map((c) => c.id).join("\n");
  useEffect(() => {
    if (!isTauri() || folder === null) return;
    let live = true;
    cellResults(folder, ids.split("\n")).then(
      (list) => live && setResults(new Map(list.map((r) => [r.cell, r]))),
      (e: unknown) => console.warn(`cell results: ${e instanceof Error ? e.message : String(e)}`),
    );
    return () => {
      live = false;
    };
  }, [folder, ids]);
  return results;
}
