import { useState } from "react";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { IconButton } from "../../components/ui/IconButton";
import type { Translation } from "../../i18n/locales";
import type { Change } from "../../types/change";
import type { useProjectDraftEditors } from "./useProjectDraftEditors";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";

type DraftInput = { projectId: string; changeId: string; content: string };
type SaveVisualResult = ReturnType<typeof useProjectDraftEditors>["addDraftVisualResult"];

export function useDraftVisualResultEditor(save: SaveVisualResult) {
  const [input, setInput] = useState<DraftInput | null>(null);
  return {
    input,
    open: (change: Change) => setInput({ projectId: change.projectId, changeId: change.id, content: "" }),
    cancel: () => setInput(null),
    update: (content: string) => setInput(current => current ? { ...current, content } : null),
    submit(change: Change) {
      const submitted = input;
      const content = submitted?.content.trim();
      if (!content || submitted?.projectId !== change.projectId || submitted.changeId !== change.id) return;
      void save(change, content, () => {
        setInput(current => current === submitted ? null : current);
      });
    },
  };
}

export function DraftVisualResultEntry({ change, editor, busy, t }: {
  change: Change;
  editor: ReturnType<typeof useDraftVisualResultEditor>;
  busy: boolean;
  t: Translation;
}) {
  const input = editor.input?.projectId === change.projectId && editor.input.changeId === change.id ? editor.input : null;
  useUnsavedDraft(change.projectId, "draft-visual-result-input", Boolean(input?.content.trim()));
  return <div className="draft-requirement-entry">
    {input ? <div className="draft-requirement-editor">
      <input autoFocus value={input.content} disabled={busy} onChange={event => editor.update(event.target.value)}
        onKeyDown={event => {
          if (busy || event.nativeEvent.isComposing || event.key !== "Enter" || !input.content.trim()) return;
          event.preventDefault(); editor.submit(change);
        }} aria-label={t.quickVisualResult} />
      <EditDecisionGroup confirmLabel={t.addRequirement} cancelLabel={t.cancel} busy={busy}
        onConfirm={() => editor.submit(change)} onCancel={editor.cancel} confirmDisabled={!input.content.trim()} />
    </div> : <IconButton purpose="assist" className="draft-requirement-add" label={t.quickVisualResult}
      disabled={busy} onClick={() => editor.open(change)}>+</IconButton>}
  </div>;
}
