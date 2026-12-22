/**
 * What a project tells about itself: its goal, what came out so far and what is open, read first
 * on the Projects page and edited in place, with its cells' titles, in a project that can be
 * written. Kept in the project's manifest.
 */

import { Button, Field, Input, Select, Textarea } from "@vitavision/ui";
import { useState } from "react";

import type { Project, ProjectStory } from "../io/project";

const PARTS = [
  { key: "goal", title: "Goal", hint: "What this project is to find out or to build." },
  { key: "outcome", title: "What came out", hint: "The answer so far, in a few sentences." },
  { key: "next", title: "Still open", hint: "What is not settled yet." },
] as const;

/** The parts of the story that are told. */
export function ProjectStoryText({ story }: { story: ProjectStory }) {
  const told = PARTS.filter((p) => story[p.key]);
  if (told.length === 0) return null;
  return (
    <dl className="mt-3 grid max-w-4xl gap-3" data-testid="project-story">
      {told.map((p) => (
        <div key={p.key}>
          <dt className="text-xs font-semibold text-fg-muted">{p.title}</dt>
          <dd className="mt-0.5 whitespace-pre-line text-sm text-fg">{story[p.key]}</dd>
        </div>
      ))}
    </dl>
  );
}

export function ProjectStoryEditor({
  project,
  onSave,
  onClose,
}: {
  project: Project;
  /** Resolves to whether it was written. */
  onSave: (story: ProjectStory) => Promise<boolean>;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<ProjectStory>(project.manifest);
  const [saving, setSaving] = useState(false);
  const save = async () => {
    setSaving(true);
    const saved = await onSave(draft);
    setSaving(false);
    if (saved) onClose();
  };
  const noName = draft.name.trim() === "";
  return (
    <form
      className="mt-3 max-w-4xl space-y-3"
      data-testid="project-story-editor"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <Field label="Name" error={noName ? "A name is needed." : undefined}>
        <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
      </Field>
      {PARTS.map((p) => (
        <Field key={p.key} label={p.title} description={p.hint}>
          <Textarea
            value={draft[p.key] ?? ""}
            minRows={2}
            maxRows={8}
            onValueChange={(v) => setDraft({ ...draft, [p.key]: v })}
          />
        </Field>
      ))}
      {project.cells.length > 0 && (
        <>
          <Field label="Look at first">
            <Select
              value={draft.recommended ?? ""}
              onValueChange={(v) => setDraft({ ...draft, recommended: v })}
              options={[
                { value: "", label: "No cell in particular" },
                ...project.cells.map((c) => ({ value: c.id, label: draft.titles?.[c.id] || c.id })),
              ]}
            />
          </Field>
          <fieldset className="space-y-2">
            <legend className="text-xs font-semibold text-fg-muted">Cell titles</legend>
            {project.cells.map((c) => (
              <Field key={c.id} label={c.id}>
                <Input
                  value={draft.titles?.[c.id] ?? ""}
                  placeholder={c.id}
                  onChange={(e) => setDraft({ ...draft, titles: { ...draft.titles, [c.id]: e.target.value } })}
                />
              </Field>
            ))}
          </fieldset>
        </>
      )}
      <div className="flex justify-end gap-2">
        <Button size="sm" variant="ghost" onClick={onClose}>
          Cancel
        </Button>
        <Button size="sm" variant="primary" type="submit" disabled={noName || saving}>
          Save
        </Button>
      </div>
    </form>
  );
}
