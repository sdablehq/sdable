import { ChangePrincipleChoices } from "./ChangePrincipleChoices";
import { CatalogReadFeedback, type CatalogReadState } from "../behavior/CatalogReadFeedback";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { LineNumberedTextarea } from "../../components/ui/LineNumberedTextarea";
import type { Translation } from "../../i18n/locales";
import type { PrincipleRecord } from "../../types/semantics";
import type { ChangeCreationDraft } from "./changeCreationDraft";
import { NewChangeServiceSelector } from "./ChangeServiceSelector";
import { ChangeContextChoices } from "./ChangeContextChoices";

type CreateChangeDraftActions = {
  setTitle: (value: string) => void;
  setDescription: (value: string) => void;
  setDestinationRef: (value: string) => void;
  setPrincipleKeys: (value: string[]) => void;
  setSelectedServiceIds: (value: string[]) => void;
  setContextChangeIds: (value: string[]) => void;
};

type Props = {
  projectId: string;
  draft: ChangeCreationDraft;
  actions: CreateChangeDraftActions;
  principles: PrincipleRecord[] | null;
  principlesRead?: CatalogReadState;
  targetRefs: string[];
  defaultTargetRef: string;
  saving: boolean;
  t: Translation;
  onCancel: () => void;
  onCreate: () => void;
};

export function CreateChangeDrawer({ projectId, draft, actions, principles, principlesRead, targetRefs, defaultTargetRef, saving, t, onCancel, onCreate }: Props) {
  return <section className="change-drawer" aria-labelledby="change-title" onKeyDown={(event) => {
    if (event.key !== "Escape" || saving) return;
    event.preventDefault();
    onCancel();
  }}>
    <header className="change-drawer__header workspace-page-header">
      <div className="change-drawer__heading"><h2 className="workspace-page-title" id="change-title">{t.createChange}</h2></div>
    </header>
    <main className="change-drawer__body">
      <form className="change-drawer__page change-card-surface" onSubmit={(event) => { event.preventDefault(); onCreate(); }}>
        <div className="change-drawer__scroll">
          <div className="change-drawer__content">
            <label className="change-drawer__field" htmlFor="new-change-title"><span className="change-drawer__field-label">{t.changeTitle}</span><input id="new-change-title" autoFocus value={draft.title} onChange={(event) => actions.setTitle(event.target.value)} /></label>
            <label className="change-drawer__field" htmlFor="new-change-description"><span className="change-drawer__field-label">{t.changeDescription}</span><LineNumberedTextarea id="new-change-description" value={draft.description} onChange={actions.setDescription} rows={8} /></label>
            <label className="change-drawer__field change-drawer__field--target-ref" htmlFor="new-change-destination"><span className="change-drawer__field-label">{t.targetRef}</span><select id="new-change-destination" value={draft.destinationRef || defaultTargetRef} onChange={(event) => actions.setDestinationRef(event.target.value)}>{targetRefs.map((ref) => <option value={ref} key={ref}>{ref}</option>)}</select></label>
            <NewChangeServiceSelector projectId={projectId} selectedServiceIds={draft.selectedServiceIds} saving={saving} t={t} onChange={actions.setSelectedServiceIds} />
            <fieldset className="change-drawer__field change-drawer__principles detail-principles"><legend className="change-drawer__field-label">{t.principles}</legend>{principlesRead && <CatalogReadFeedback read={principlesRead} loaded={principles !== null} t={t} />}
              {principles && <ChangePrincipleChoices principles={principles} selectedKeys={draft.principleKeys} t={t} onChange={actions.setPrincipleKeys} />}</fieldset>
            <div className="change-drawer__field change-drawer__context"><span className="change-drawer__field-label" id="new-change-context-title">{t.contextChanges}</span><div className="change-drawer__context-options"><ChangeContextChoices projectId={projectId} t={t} ownerId={null} selectedIds={draft.contextChangeIds} emptyLabel={t.contextChangesEmpty} onChange={actions.setContextChangeIds} /></div></div>
          </div>
        </div>
        <ActionGroup as="footer" className="change-drawer__actions"
          secondary={<ActionButton type="button" purpose="assist" onClick={onCancel} disabled={saving}>{t.cancel}</ActionButton>}
          primary={<ActionButton type="submit" purpose="advance" busy={saving} busyLabel={t.creating} disabled={!draft.title.trim()}>{t.create}</ActionButton>} />
      </form>
    </main>
  </section>;
}
