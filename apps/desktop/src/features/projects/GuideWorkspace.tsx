import { useLocale } from "../../i18n";
import { forwardRef, useEffect, useImperativeHandle, useMemo, useRef, useState } from "react";
import { GuideEditorFields } from "./GuideEditorFields";
import { useGuideRecords } from "./useGuideRecords";
import { projectGuideCards } from "./guideProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { AddIcon, CloseIcon } from "../../components/ui/icons";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { acceptGuide, deleteGuide, createGuide, updateGuide } from "../../lib/desktop";
import type { Translation } from "../../i18n/locales";
import type { GuideDraftInput, GuideRecord } from "../../types/guide";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";

const EMPTY: GuideDraftInput = { title: "", body: "" };
export type GuideWorkspaceHandle = { beginCreate: () => void };

export const GuideWorkspace = forwardRef<GuideWorkspaceHandle, { projectId: string; t: Translation; active?: boolean }>(function GuideWorkspace({ projectId, t, active = true }, ref) {
  const { records, error: readError, loading, refresh } = useGuideRecords(projectId);
  const cards = useMemo(() => projectGuideCards(records), [records]);
  const [query, setQuery] = useState("");
  const [pendingOnly, setPendingOnly] = useState(false);
  const [selected, setSelected] = useState<GuideRecord | "new" | null>(null);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState<GuideDraftInput>(EMPTY);
  const draftDirty = editing && (selected === "new"
    ? Boolean(draft.title.trim() || draft.body.trim())
    : Boolean(selected && (draft.title !== selected.title || draft.body !== selected.body)));
  useUnsavedDraft(projectId, "guide-editor-draft", draftDirty);
  const [busy, setBusy] = useState(false);
  const [flashing, setFlashing] = useState<Set<string>>(new Set());
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!active) return;
    const fresh = new Set<string>();
    for (const card of cards.filter(card => card.isNew)) {
      const key = `sdable-guide-seen:${projectId}:${card.id}`;
      try { if (!localStorage.getItem(key)) { fresh.add(card.id); localStorage.setItem(key, "1"); } } catch {  }
    }
    if (fresh.size) setFlashing(current => new Set([...current, ...fresh]));
  }, [cards, projectId, active]);
  useEffect(() => {
    if (selected && !dialog.current?.open) {
      dialog.current?.showModal();
      if (editing) dialog.current?.querySelector<HTMLInputElement>("input")?.focus();
    }
  }, [selected, editing]);
  function begin(record: GuideRecord | "new", edit = false) {
    setSelected(record); setEditing(edit || record === "new");
    setDraft(record === "new" ? EMPTY : { title: record.title, body: record.body });
  }
  useImperativeHandle(ref, () => ({ beginCreate: () => begin("new") }));
  function close() { if (!busy) { dialog.current?.close(); setSelected(null); setEditing(false); } }
  async function save() {
    if (!selected) return;
    setBusy(true);
    try {
      if (selected === "new") await createGuide(projectId, "humanGuided", draft);
      else await updateGuide(projectId, selected, draft);
      refresh(); dialog.current?.close(); setSelected(null); setEditing(false);
    } catch {  } finally { setBusy(false); }
  }
  async function remove(record: GuideRecord) {
    setBusy(true);
    try { await deleteGuide(projectId, record); refresh(); dialog.current?.close(); setSelected(null); }
    catch {  } finally { setBusy(false); }
  }
  async function accept(record: GuideRecord) {
    setBusy(true);
    try { await acceptGuide(projectId, record); refresh(); dialog.current?.close(); setSelected(null); }
    catch {  } finally { setBusy(false); }
  }
  const visible = cards.filter(card => (!pendingOnly || card.pending) && [card.current, card.pending].some(record => record && `${record.title}\n${record.body}`.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  const selectedCard = selected && selected !== "new" ? cards.find(card => card.id === selected.id) : undefined;
  return <section className="guide-workspace">
    {readError != null && <ErrorProjection error={readError} fallback={t.unknownError} title={t.errorTitle} />}
    {loading ? <p>{t.loading}</p> : cards.length === 0 ? <div className="behavior-empty"><strong>{t.guideEmptyTitle}</strong><p>{t.guideEmptyDescription}</p></div> : <>
      <div className="guide-toolbar"><input type="search" aria-label={t.guideSearch} placeholder={t.guideSearch} value={query} onChange={event => setQuery(event.target.value)} /><label><input type="checkbox" checked={pendingOnly} onChange={event => setPendingOnly(event.target.checked)} />{t.guidePendingOnly}</label></div>
      <div className="guide-grid">{visible.map(card => <article key={card.id} className={flashing.has(card.id) ? "guide-card guide-card--new" : "guide-card"} onAnimationEnd={() => setFlashing(current => new Set([...current].filter(id => id !== card.id)))}>
        <button className="guide-card__open" onClick={() => begin(card.current)}><strong>{card.current.title}</strong><p>{card.current.body}</p></button>
        <footer>{card.accepted && <small>{t.guideCurrent}</small>}{card.pending && <ActionButton purpose="assist" onClick={() => begin(card.pending!)}>{t.guidePendingOnly}</ActionButton>}</footer>
      </article>)}</div>
      {visible.length === 0 && <p className="muted">{t.guideNoMatches}</p>}
    </>}
    <dialog ref={dialog} className="guide-detail" onCancel={event => { event.preventDefault(); close(); }} onClose={() => { if (!busy) setSelected(null); }}>
      {selected && <>
        <header><strong>{selected === "new" ? t.addGuide : selected.title}</strong>{selected !== "new" && <IconButton purpose="assist" label={t.close} disabled={busy} onClick={close}><CloseIcon size={15} aria-hidden="true" /></IconButton>}</header>
        {editing ? <div className="guide-editor"><GuideEditorFields draft={draft} onChange={setDraft} t={t} busy={busy} /><EditDecisionGroup confirmLabel={t.saveAndAcceptGuide} cancelLabel={t.cancel} onConfirm={() => void save()} onCancel={() => { if (selected === "new") close(); else setEditing(false); }} confirmDisabled={!draft.title.trim() || !draft.body.trim()} busy={busy} /></div> : selected !== "new" && <>
          <small>{selected.status === "accepted" ? t.guideCurrent : t.guidePendingOnly}</small>
          <MarkdownView content={selected.body} />
          <footer><div className="guide-detail__management"><ActionButton purpose="assist" disabled={busy} onClick={() => begin(selectedCard?.pending ?? selected, true)}>{t.editSection}</ActionButton><ActionButton purpose="destructive" disabled={busy} onClick={() => void remove(selectedCard?.pending ?? selected)}>{t.delete}</ActionButton></div>{selected.status === "draft" && <ActionButton purpose="advance" disabled={busy} onClick={() => void accept(selected)}>{t.acceptGuide}</ActionButton>}</footer>
        </>}
      </>}
    </dialog>
  </section>;
});

export function GuidePage({ project }: { project: string }) {
  const { t } = useLocale();
  const guide = useRef<GuideWorkspaceHandle>(null);
  return <section className="project-guide">
    <header className="workspace-page-header" data-tauri-drag-region>
      <h1 className="workspace-page-title">{t.scenarioGuide}</h1>
      <ActionButton purpose="entry" onClick={() => guide.current?.beginCreate()}><AddIcon size={16} aria-hidden="true" />{t.addGuide}</ActionButton>
    </header>
    <div className="work-index"><GuideWorkspace projectId={project} t={t} ref={guide}/></div>
  </section>;
}
