import { Button, DropdownMenu, MenuItem, MenuLabel, MenuSeparator } from "@vitavision/ui";
import { TreeView, type TreeNode } from "@vitavision/workbench";
import {
  Axis3d,
  Bot,
  Boxes,
  Camera,
  CircleDot,
  Globe,
  Grid3x3,
  Library,
  Lightbulb,
  Link2,
  type LucideIcon,
  Package,
  Plus,
  SquarePlus,
  Trash2,
  Zap,
} from "lucide-react";
import { memo, useMemo } from "react";
import type { LibraryRobot } from "virtual:etendue-robots";

import type { EntityList } from "../scene/edit";
import type { NodeKind, SceneNode } from "../scene/model";
import { countRender } from "../state/renders";

/** What “Add” offers: an entity of a list, or a light station at the world origin. */
export type AddKind = EntityList | "light_table" | "indirect_station";

/** What “Add” offers, in order. */
const ADDABLE: { kind: AddKind; label: string; icon: LucideIcon }[] = [
  { kind: "frames", label: "Frame", icon: Axis3d },
  { kind: "rigs", label: "Rig", icon: Boxes },
  { kind: "cameras", label: "Camera", icon: Camera },
  { kind: "lasers", label: "Laser", icon: Zap },
  { kind: "targets", label: "Target", icon: Grid3x3 },
  { kind: "lights", label: "Light", icon: Lightbulb },
  { kind: "light_table", label: "Flat light table (at origin)", icon: CircleDot },
  { kind: "indirect_station", label: "405 nm Indirect Annular station", icon: CircleDot },
];

const ICONS: Record<NodeKind, LucideIcon> = {
  world: Globe,
  frame: Axis3d,
  robot: Bot,
  links: Link2,
  link: Link2,
  rig: Boxes,
  camera: Camera,
  laser: Zap,
  light: Lightbulb,
  target: Grid3x3,
  part: Package,
};

function toTreeNode(node: SceneNode): TreeNode {
  const Icon = ICONS[node.kind];
  return {
    id: node.id,
    label: node.kind === "links" ? "links" : node.kind === "link" ? node.id.slice(node.id.indexOf("/") + 1) : node.id,
    icon: <Icon className="size-3.5" aria-hidden />,
    meta: node.kind === "links" ? node.children.length : node.kind,
    ...(node.kind === "links" ? { disabled: true } : {}),
    ...(node.children.length > 0 ? { children: node.children.map(toTreeNode) } : {}),
  };
}

/**
 * The scene's frame tree; selecting a node selects that thing everywhere. Above it, Add (attached
 * to the selected frame, else the world) and Remove (the selected entity with what hangs on it).
 */
export const Navigator = memo(function Navigator({
  tree,
  selected,
  onSelect,
  onAdd,
  robots,
  onAddRobot,
  onBrowseRobots,
  onRemove,
  onNewCell,
}: {
  tree: SceneNode;
  selected: string | null;
  onSelect: (id: string) => void;
  /** Add an entity of `kind`; `null` when the scene cannot be edited. */
  onAdd: ((kind: AddKind) => void) | null;
  /** The robot library. */
  robots: readonly LibraryRobot[];
  onAddRobot: (robot: LibraryRobot) => void;
  /** Open the robot library, to compare robots before adding or replacing one. */
  onBrowseRobots?: (() => void) | undefined;
  /** Remove the selection; `null` when it is not removable. */
  onRemove: (() => void) | null;
  /** Start the cell builder: a new cell from library items, in place of this one. */
  onNewCell?: (() => void) | undefined;
}) {
  countRender("Navigator");
  const nodes = useMemo(() => [toTreeNode(tree)], [tree]);
  // Everything open except the groups of bare robot links, which are long and rarely needed.
  const expanded = useMemo(() => {
    const ids: string[] = [];
    const visit = (n: SceneNode) => {
      if (n.kind !== "links") ids.push(n.id);
      n.children.forEach(visit);
    };
    visit(tree);
    return ids;
  }, [tree]);
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex h-9 shrink-0 items-center gap-1 border-b border-line px-2">
        <span className="flex-1 text-xs font-medium text-fg-muted">Scene</span>
        {onNewCell && (
          <Button
            variant="ghost"
            size="sm"
            icon={<SquarePlus className="size-4" />}
            title="Build a new cell from library items, step by step"
            onClick={onNewCell}
          >
            New cell…
          </Button>
        )}
        <DropdownMenu
          align="end"
          trigger={
            <Button
              variant="ghost"
              size="sm"
              icon={<Plus className="size-4" />}
              aria-label="Add to the scene"
              title={`Add, attached to ${selected ?? "world"}`}
              disabled={onAdd === null}
            />
          }
        >
          <MenuLabel>Attach to {selected ?? "world"}</MenuLabel>
          {ADDABLE.map(({ kind, label, icon: Icon }) => (
            <MenuItem key={kind} icon={<Icon className="size-4" />} onSelect={() => onAdd?.(kind)}>
              {label}
            </MenuItem>
          ))}
          {robots.length > 0 && (
            <>
              <MenuSeparator />
              <MenuLabel>Robot</MenuLabel>
              {robots.map((r) => (
                <MenuItem key={r.manifest} icon={<Bot className="size-4" />} onSelect={() => onAddRobot(r)}>
                  {r.local ? `${r.name} (local only)` : r.name}
                </MenuItem>
              ))}
              {onBrowseRobots && (
                <MenuItem icon={<Library className="size-4" />} onSelect={onBrowseRobots}>
                  Robot library…
                </MenuItem>
              )}
            </>
          )}
        </DropdownMenu>
        <Button
          variant="ghost"
          size="sm"
          icon={<Trash2 className="size-4" />}
          aria-label={selected ? `Remove ${selected}` : "Remove"}
          title={onRemove ? `Remove ${selected} and what is attached to it` : "Select an entity to remove it"}
          disabled={onRemove === null}
          onClick={() => onRemove?.()}
        />
      </div>
      {onAdd && (
        <div className="flex flex-wrap gap-1 border-b border-line bg-surface-raised/30 px-2 py-1.5">
          <Button size="sm" variant="ghost" icon={<Camera className="size-3" />} onClick={() => onAdd("cameras")}>
            + Camera
          </Button>
          <Button size="sm" variant="ghost" icon={<Grid3x3 className="size-3" />} onClick={() => onAdd("targets")}>
            + Target
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<CircleDot className="size-3" />}
            title="Add calib-light 405 nm PTFE Indirect Annular Station at world origin"
            onClick={() => onAdd("indirect_station")}
          >
            + 405nm Station
          </Button>
          {onBrowseRobots && (
            <Button size="sm" variant="ghost" icon={<Bot className="size-3" />} onClick={onBrowseRobots}>
              + Robot
            </Button>
          )}
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-auto">
        <TreeView
          key={tree.id + expanded.length}
          nodes={nodes}
          selectedId={selected}
          onSelect={onSelect}
          defaultExpanded={expanded}
          aria-label="Scene frames"
          className="p-1"
        />
      </div>
    </div>
  );
});
