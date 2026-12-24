import type { AnnotationBlock } from "../../types/structuredInput";
import type { PreviewNote } from "../../state/workspace/workspaceStore";
import type { Conversation, Experiment, PreviewContent, WorkingCopy } from "./data";

export function editRecipient(conversations: Conversation[], experiment: Experiment, version?: PreviewContent) {
  const active = conversations.filter((row) => !row.archived && !row.dispatchOrigin);
  const original = (id: string | null | undefined) => {
    const assigned = conversations.find((row) => row.id === id)?.dispatchOrigin;
    return active.find((row) => row.id === (assigned ?? id));
  };
  return (
    original(version?.source) ??
    original(experiment.source) ??
    active.find((row) => row.id === experiment.space) ??
    active[0]
  );
}

export function annotationBlock(
  experiment: Experiment,
  version: WorkingCopy,
  notes: PreviewNote[],
  mode: AnnotationBlock["mode"],
): AnnotationBlock {
  return {
    type: "annotation",
    mode,
    target: {
      ...(experiment.space ? { space: experiment.space } : {}),
      experiment: experiment.id,
      revision: experiment.revision,
      workspaceRevision: notes[0]!.revision,
      title: version.title,
      format: version.kind,
      entry: notes[0]!.capture?.entry ?? version.entry,
    },
    notes: notes.map(({ id, text, scene, locator, screen, capture }) => ({
      id,
      text,
      scene,
      locator,
      screen,
      capture,
    })),
  };
}
