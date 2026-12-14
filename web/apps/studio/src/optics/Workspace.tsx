/**
 * The Optics workspace (P10): a triangulation head designed against its window. Its head starts
 * from the project's parts and is a draft (`headDraft`): kept across workspaces and reloads, per
 * project, and held outside the App, so a slider re-renders the Optics panes only (P23). Place
 * puts it into the open cell.
 */

import { Button, Empty } from "@vitavision/ui";
import { type ReactNode, useEffect } from "react";

import type { Project } from "../io/project";
import { IDENTITY, addEntity, uniqueId } from "../scene/edit";
import type { Baked } from "../kernel/etendue";
import { KernelError } from "../panels/KernelError";
import { Draft, useDraft } from "../state/draft";
import type { Studio } from "../state/studio";
import { type HeadAnalysis, analyse } from "./analysis";
import { type HeadParams, initialHead, placement, toItem } from "./design";
import { HeadView } from "./HeadView";
import { OpticsForm, OpticsReadouts } from "./OpticsPanels";
import { PlaneMap } from "./PlaneMap";
import { RangeViews } from "./RangeViews";

/** Above the world origin, looking down: where a design goes without a selected frame. */
export const LOOKING_DOWN = {
  rotation: [1, 0, 0, 0] as [number, number, number, number],
  translation: [0, 0, 0.8] as [number, number, number],
};

/** The head as edited in the Optics workspace (`null`: not edited, the project's is shown). */
export const headDraft = new Draft<HeadParams>("head", 2);

const starts = new WeakMap<Project, HeadParams>();
const analyses = new WeakMap<HeadParams, HeadAnalysis | string>();

/** The head `project`'s parts start from. */
export function startHead(project: Project): HeadParams {
  let head = starts.get(project);
  if (!head) {
    head = initialHead(project);
    starts.set(project, head);
  }
  return head;
}

/** `p` analysed once, however many panes show it. */
function analysed(p: HeadParams): HeadAnalysis | string {
  let a = analyses.get(p);
  if (a === undefined) {
    a = analyse(p);
    analyses.set(p, a);
  }
  return a;
}

/** The head shown (the draft, else the project's) and its analysis; re-renders on an edit. */
export function useHead(project: Project | null): {
  params: HeadParams | null;
  analysis: HeadAnalysis | string | null;
} {
  const draft = useDraft(headDraft);
  const params = draft ?? (project ? startHead(project) : null);
  return { params, analysis: params ? analysed(params) : null };
}

export interface OpticsWorkspace {
  left: ReactNode;
  main: ReactNode;
  right: ReactNode;
}

interface Context {
  studio: Studio;
  project: Project | null;
  current: Baked | null;
  loading: boolean;
  /** The frame a placed head attaches to (the selection's, else the world). */
  parent: string;
  /** A head was placed into the cell, its camera `id`. */
  onPlaced: (id: string) => void;
  active?: boolean;
}

function OpticsLeft({ studio, project, current, parent, onPlaced }: Context) {
  const { params, analysis } = useHead(project);
  if (!params || !analysis) return null;
  // Under the selected frame, or above the world origin looking down; its camera then selected.
  const place = (p: HeadParams) => {
    if (!current) return;
    const scene = current.loaded.scene;
    const pose = parent === "world" ? LOOKING_DOWN : IDENTITY;
    const cameraId = uniqueId(scene, "head_cam");
    const laserId = uniqueId(
      { ...scene, cameras: [...(scene.cameras ?? []), { id: cameraId } as never] },
      "head_laser",
    );
    const { camera, laser } = placement(p, parent, pose, cameraId, laserId);
    const ok = studio.edit(`place ${p.name}`, (d) => ({
      ...d,
      scene: addEntity(addEntity(d.scene, "cameras", camera), "lasers", laser),
    }));
    if (ok) onPlaced(cameraId);
  };
  return (
    <OpticsForm
      params={params}
      onChange={headDraft.set}
      analysis={analysis}
      project={project}
      onSave={project?.write ? (p) => studio.saveLibraryItem(toItem(p)) : null}
      onPlace={current ? place : null}
    />
  );
}

function OpticsMain({ project, loading }: Context) {
  const { params, analysis } = useHead(project);
  if (!params || !analysis) {
    return <Empty>{loading ? "Loading…" : "The Optics workspace needs a project's parts."}</Empty>;
  }
  if (typeof analysis === "string") {
    return (
      <div className="p-4">
        <KernelError
          title="The kernel refused this head"
          failure={analysis}
          actions={
            <Button size="sm" onClick={() => headDraft.set(null)}>
              Start again from the project's head
            </Button>
          }
        />
      </div>
    );
  }
  return (
    <div className="grid h-full min-h-0 grid-rows-[3fr_2fr] divide-y divide-line">
      <HeadView analysis={analysis} params={params} onChange={headDraft.set} />
      <div className="grid min-h-0 grid-cols-[minmax(0,3fr)_minmax(0,2fr)] divide-x divide-line">
        <PlaneMap
          map={analysis.map}
          stripe={typeof analysis.stripe === "string" ? null : analysis.stripe.map}
          targetSnr={params.target_snr}
          range={analysis.range}
          width={params.width_m}
          blurLimitPx={params.max_blur_px}
        />
        <RangeViews
          map={analysis.map}
          range={analysis.range}
          resolution={analysis.design.camera.resolution}
          blurLimitPx={params.max_blur_px}
          focus={params.laser.beam_waist_m !== null ? params.laser.waist_distance_m : null}
        />
      </div>
    </div>
  );
}

function OpticsRight({ project }: Context) {
  const { params, analysis } = useHead(project);
  return params && analysis ? <OpticsReadouts params={params} analysis={analysis} /> : null;
}

export function useOpticsWorkspace(context: Context): OpticsWorkspace {
  const { project } = context;
  // The project's stored draft, once it is open.
  useEffect(() => headDraft.open(project, project ? startHead(project) : null), [project]);
  if (context.active === false) return { left: null, main: null, right: null };
  return {
    left: <OpticsLeft {...context} />,
    main: <OpticsMain {...context} />,
    right: <OpticsRight {...context} />,
  };
}
