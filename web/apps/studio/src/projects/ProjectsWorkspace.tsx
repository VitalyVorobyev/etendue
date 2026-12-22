/**
 * The Projects workspace: the open project (`OpenProject`), and (the desktop app) the projects it
 * finds in the data root — `local/projects/*`, the examples — or that were imported.
 */

import { Badge, Button, Callout, Empty, Section } from "@vitavision/ui";
import { FolderInput, FolderOpen, FolderPlus, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";

import { isTauri } from "../io/tauri";
import { type DiscoveredProject, discoverLocalProjects, pickAnyImport } from "../kernel/real";
import type { Studio, StudioState } from "../state/studio";
import { projectFolder } from "./cellText";
import { OpenProject } from "./OpenProject";

const SOURCES: Record<string, string> = { local: "local", examples: "examples", imported: "imported" };

export function ProjectsWorkspace({
  studio,
  state,
  onOpened,
}: {
  studio: Studio;
  state: StudioState;
  /** A cell was opened: show it. */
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

  const open = async (dir: string) => {
    await studio.openProjectAt(dir);
  };
  const importFolder = async () => {
    const imported = await pickAnyImport("Import an etendue project folder", true);
    if (!imported) return;
    setAsked((n) => n + 1);
    if (imported.kind === "project") await open(imported.path);
  };
  const { project } = state;
  const openFolder = project && projectFolder(project);
  const others = projects.filter((p) => p.path !== openFolder);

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
        <OpenProject
          key={project.location}
          project={project}
          current={state.example}
          onCell={(id) => {
            studio.openExample(id);
            onOpened();
          }}
          onTell={studio.tellProject}
        />
      )}

      <Section title="Other projects on this computer">
        {!native ? (
          <Empty>
            In a browser, open a project folder with Open folder. The desktop app lists the data root's projects here.
          </Empty>
        ) : others.length === 0 ? (
          <Empty>No other project found.</Empty>
        ) : (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {others.map((p) => (
              <div
                key={p.path}
                className="flex flex-col justify-between gap-3 rounded-panel border border-line bg-surface p-4"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold text-fg">{p.name}</span>
                    <Badge tone={p.source === "local" ? "info" : "neutral"}>{SOURCES[p.source] ?? p.source}</Badge>
                  </div>
                  {p.goal && <p className="mt-1 text-xs text-fg-muted">{p.goal}</p>}
                  {p.outcome && <p className="mt-1 line-clamp-3 text-xs text-fg">{p.outcome}</p>}
                  <p className="mt-1 truncate font-mono text-[11px] text-fg-muted" title={p.path}>
                    {p.cells} {p.cells === 1 ? "cell" : "cells"} · {p.path}
                  </p>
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
