/**
 * The Rigs workspace (P11): k identical units as a stereo pair or a ring, and what they cover. Its
 * rig starts as a stereo pair of the Optics workspace's head (or the project's default camera)
 * and is a draft (`rigDraft`): kept across workspaces and reloads, per project, and held outside
 * the App, so an edit re-renders the Rigs panes only (P23). Place puts it into the open cell.
 */

import { Button, Empty } from "@vitavision/ui";
import { type ReactNode, useEffect, useState } from "react";

import type { Project } from "../io/project";
import { type Baked, expandRig } from "../kernel/etendue";
import { LOOKING_DOWN, headDraft, useHead } from "../optics/Workspace";
import { KernelError } from "../panels/KernelError";
import { IDENTITY, applyLayout, uniqueId } from "../scene/edit";
import { Draft, useDraft } from "../state/draft";
import type { Studio } from "../state/studio";
import { type RigAnalysis, analyse } from "./analysis";
import { type RigParams, initialRig, toItem, toLayout } from "./design";
import { RigForm, RigReadouts, TiltChart } from "./RigPanels";
import { RigView, type VoxelShow } from "./RigView";
import { CoverageLegend, SliceMaps } from "./SliceMaps";

/** The rig as edited in the Rigs workspace (`null`: not edited, the starting rig is shown). */
export const rigDraft = new Draft<RigParams>("rig", 1);

const starts = new WeakMap<Project, RigParams | null>();
const analyses = new WeakMap<RigParams, RigAnalysis | string>();

/**
 * The rig `project` starts from: a stereo pair of the Optics workspace's head as edited when the
 * project first shows here (a head edited later does not replace the unit), else of its camera.
 */
function startRig(project: Project): RigParams | null {
  if (!starts.has(project)) starts.set(project, initialRig(project, headDraft.get()));
  return starts.get(project) ?? null;
}

/** `p` analysed once, however many panes show it. */
function analysed(p: RigParams): RigAnalysis | string {
  let a = analyses.get(p);
  if (a === undefined) {
    a = analyse(p);
    analyses.set(p, a);
  }
  return a;
}

function useRig(project: Project | null): { params: RigParams | null; analysis: RigAnalysis | string | null } {
  const draft = useDraft(rigDraft);
  const params = draft ?? (project ? startRig(project) : null);
  return { params, analysis: params ? analysed(params) : null };
}

export interface RigsWorkspace {
  left: ReactNode;
  main: ReactNode;
  right: ReactNode;
}

interface Context {
  studio: Studio;
  project: Project | null;
  current: Baked | null;
  loading: boolean;
  /** The frame a placed rig attaches to (the selection's, else the world). */
  parent: string;
  /** A rig was placed into the cell, as `id`. */
  onPlaced: (id: string) => void;
  active?: boolean;
}

/** What the 3-D view and the figures show: shared by two panes, rarely changed. */
interface View {
  voxels: VoxelShow;
  setVoxels: (v: VoxelShow) => void;
  selected: string | null;
  setSelected: (id: string | null) => void;
}

function RigsLeft({ studio, project, current, parent, onPlaced }: Context) {
  const { params, analysis } = useRig(project);
  // The Optics workspace's head as shown, which the form offers as a unit.
  const { params: shownHead } = useHead(project);
  if (!params || !analysis) return null;
  // A rig frame under the selected frame (or above the world origin, looking down), its cameras
  // and lasers expanded from the layout.
  const place = (p: RigParams) => {
    if (!current) return;
    const pose = parent === "world" ? LOOKING_DOWN : IDENTITY;
    const id = uniqueId(current.loaded.scene, p.id || "rig");
    const layout = toLayout(p);
    const ok = studio.edit(`place ${p.name}`, (d) => {
      const withRig = { ...d.scene, rigs: [...(d.scene.rigs ?? []), { id, parent, parent_se3_self: pose, layout }] };
      return { ...d, scene: applyLayout(withRig, id, layout, expandRig(layout, id)) };
    });
    if (ok) onPlaced(id);
  };
  return (
    <RigForm
      params={params}
      onChange={rigDraft.set}
      analysis={analysis}
      project={project}
      head={shownHead}
      onSave={project?.write ? (p) => studio.saveLibraryItem(toItem(p)) : null}
      onPlace={current ? place : null}
    />
  );
}

function RigsMain({ project, loading, view }: Context & { view: View }) {
  const { params, analysis } = useRig(project);
  if (!params || !analysis) {
    return (
      <Empty>{loading ? "Loading…" : "The Rigs workspace needs a camera or a head in the project's library."}</Empty>
    );
  }
  if (typeof analysis === "string") {
    return (
      <div className="p-4">
        <KernelError
          title="The kernel refused this rig"
          failure={analysis}
          actions={
            <Button size="sm" onClick={() => rigDraft.set(null)}>
              Start again from the starting rig
            </Button>
          }
        />
      </div>
    );
  }
  return (
    <div className="grid h-full min-h-0 grid-rows-[3fr_2fr] divide-y divide-line">
      <div className="relative min-h-0">
        <RigView analysis={analysis} show={view.voxels} selected={view.selected} onSelect={view.setSelected} />
        <div className="pointer-events-none absolute bottom-2 left-3 rounded bg-surface/80 px-2 py-1">
          <CoverageLegend cameras={analysis.cameras.length} pairs={analysis.fans.length} />
        </div>
      </div>
      <div className="grid min-h-0 grid-cols-[2fr_1fr] divide-x divide-line">
        <SliceMaps analysis={analysis} params={params} onChange={rigDraft.set} />
        <div className="min-h-0 p-2" data-testid="rig-tilt-chart">
          <TiltChart params={params} />
        </div>
      </div>
    </div>
  );
}

function RigsRight({ project, view }: Context & { view: View }) {
  const { params, analysis } = useRig(project);
  return params && analysis ? (
    <RigReadouts params={params} analysis={analysis} show={view.voxels} onShow={view.setVoxels} />
  ) : null;
}

export function useRigsWorkspace(context: Context): RigsWorkspace {
  const { project } = context;
  const [voxels, setVoxels] = useState<VoxelShow>({ kind: "views", min: 2 });
  const [selected, setSelected] = useState<string | null>(null);
  const view: View = { voxels, setVoxels, selected, setSelected };
  // The project's stored draft, once it is open.
  useEffect(() => rigDraft.open(project, project ? startRig(project) : null), [project]);
  if (context.active === false) return { left: null, main: null, right: null };
  return {
    left: <RigsLeft {...context} />,
    main: <RigsMain {...context} view={view} />,
    right: <RigsRight {...context} view={view} />,
  };
}
