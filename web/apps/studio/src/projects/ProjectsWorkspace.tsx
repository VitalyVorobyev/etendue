/**
 * The Projects workspace: the open project and its cells, and (the desktop app) the projects it
 * finds in the data root — `local/projects/*`, the examples — or that were imported.
 */

import { Badge, Button, Callout, Empty, Section } from "@vitavision/ui";
import { Box, FolderInput, FolderOpen, FolderPlus, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";

import { isTauri } from "../io/tauri";
import { type DiscoveredProject, discoverLocalProjects, pickAnyImport } from "../kernel/real";
import type { Studio, StudioState } from "../state/studio";

const SOURCES: Record<string, string> = { local: "local", examples: "examples", imported: "imported" };

export function ProjectsWorkspace({
  studio,
  state,
  onOpened,
}: {
  studio: Studio;
  state: StudioState;
  /** A project or a cell was opened: show it. */
  onOpened: () => void;
}) {
  const native = isTauri();
  const [projects, setProjects] = useState<DiscoveredProject[]>([]);
  const [error, setError] = useState<string | null>(null);
  // Counts the lists asked for: Refresh and an import ask again.
  const [asked, setAsked] = useState(0);

  useEffect(() => {
    if (!native) return;
    let live = true;
    discoverLocalProjects().then(
      (list) => {
        if (!live) return;
        setProjects(list);
        setError(null);
      },
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [native, asked]);

  const open = async (dir: string, cell?: string) => {
    await studio.openProjectAt(dir, cell);
    onOpened();
  };
  const importFolder = async () => {
    const imported = await pickAnyImport("Import an etendue project folder", true);
    if (!imported) return;
    setAsked((n) => n + 1);
    if (imported.kind === "project") await open(imported.path);
  };
  const { project } = state;

  return (
    <div
      className="mx-auto flex h-full w-full max-w-6xl flex-col gap-5 overflow-auto p-6"
      data-testid="projects-workspace"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line pb-4">
        <h1 className="text-lg font-semibold text-fg">Projects</h1>
        <div className="flex items-center gap-2">
          {native && (
            <>
              <Button
                size="sm"
                variant="ghost"
                icon={<RefreshCw className="size-3.5" />}
                onClick={() => setAsked((n) => n + 1)}
              >
                Refresh
              </Button>
              <Button
                size="sm"
                variant="ghost"
                icon={<FolderInput className="size-3.5" />}
                onClick={() => void importFolder()}
              >
                Import folder…
              </Button>
            </>
          )}
          {studio.canOpenProjects() && (
            <>
              <Button
                size="sm"
                variant="ghost"
                icon={<FolderPlus className="size-3.5" />}
                onClick={() => void studio.openProject(true)}
              >
                New project…
              </Button>
              <Button
                size="sm"
                variant="primary"
                icon={<FolderOpen className="size-3.5" />}
                onClick={() => void studio.openProject(false)}
              >
                Open folder…
              </Button>
            </>
          )}
        </div>
      </div>

      {error && (
        <Callout tone="error" title="Could not list the projects">
          {error}
        </Callout>
      )}

      {project && (
        <Section title="Open project">
          <div className="rounded-panel border border-line bg-surface p-4" data-testid="open-project">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-sm font-semibold text-fg">{project.manifest.name}</span>
                  <Badge tone={project.write ? "info" : "neutral"}>{project.write ? "writable" : "read-only"}</Badge>
                </div>
                <p className="mt-0.5 font-mono text-[11px] text-fg-muted">{project.location}</p>
              </div>
              <Button size="sm" variant="primary" icon={<Box className="size-3.5" />} onClick={onOpened}>
                Go to Scene
              </Button>
            </div>
            {project.cells.length > 0 && (
              <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                {project.cells.map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    aria-current={state.example === c.id}
                    onClick={() => {
                      studio.openExample(c.id);
                      onOpened();
                    }}
                    className={`flex flex-col items-start gap-1 rounded border p-2.5 text-left ${
                      state.example === c.id ? "border-signal bg-signal/10" : "border-line hover:border-line-strong"
                    }`}
                  >
                    <span className="font-mono text-xs font-medium text-fg">{c.id}</span>
                    {c.description && <span className="line-clamp-2 text-[11px] text-fg-muted">{c.description}</span>}
                  </button>
                ))}
              </div>
            )}
          </div>
        </Section>
      )}

      <Section title="Projects on this computer">
        {!native ? (
          <Empty>
            In a browser, open a project folder with Open folder. The desktop app lists the data root's projects here.
          </Empty>
        ) : projects.length === 0 ? (
          <Empty>No project found.</Empty>
        ) : (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {projects.map((p) => (
              <div
                key={p.path}
                className="flex flex-col justify-between gap-3 rounded-panel border border-line bg-surface p-4"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold text-fg">{p.name}</span>
                    <Badge tone={p.source === "local" ? "info" : "neutral"}>{SOURCES[p.source] ?? p.source}</Badge>
                  </div>
                  {p.description && <p className="mt-1 text-xs text-fg-muted">{p.description}</p>}
                  <p className="mt-1 truncate font-mono text-[11px] text-fg-muted" title={p.path}>
                    {p.path}
                  </p>
                  {p.cells.length > 0 && (
                    <div className="mt-3 flex flex-wrap gap-1.5">
                      {p.cells.map((cell) => (
                        <button
                          key={cell}
                          type="button"
                          onClick={() => void open(p.path, cell)}
                          className="rounded border border-line px-2 py-1 font-mono text-[11px] text-fg hover:border-signal"
                        >
                          {cell}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
                <div className="flex justify-end">
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<FolderOpen className="size-3.5" />}
                    onClick={() => void open(p.path)}
                  >
                    Open project
                  </Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Section>
    </div>
  );
}
