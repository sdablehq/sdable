import { Concept } from "../../components/ui/Concept";
import { ChangePrincipleChoices } from "./ChangePrincipleChoices";
import { CatalogReadFeedback, type CatalogReadState } from "../behavior/CatalogReadFeedback";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import {
  ArrowLeftIcon,
  ChevronRightIcon,
  EditIcon,
  GuideIcon,
  PrincipleIcon,
} from "../../components/ui/icons";
import { useWork } from "../exploration/work";
import { CreationMaterials } from "./CreationMaterials";
import type { Translation } from "../../i18n/locales";
import type { PrincipleRecord } from "../../types/semantics";
import type { ChangeCreationDraft } from "./changeCreationDraft";
import { NewChangeServiceSelector } from "./ChangeServiceSelector";
import { ChangeContextChoices } from "./ChangeContextChoices";

type CreateChangeDraftActions = {
  setSpace?: (value: string | undefined) => void;
  setOriginals?: (value: ChangeCreationDraft["draftOriginals"]) => void;
  setTitle: (value: string) => void;
  setDescription: (value: string) => void;
  setDestinationRef: (value: string) => void;
  setPrincipleKeys: (value: string[]) => void;
  setSelectedServiceIds: (value: string[]) => void;
  setContextChangeIds: (value: string[]) => void;
};

type Props = {
  zh?: boolean;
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

export function CreateChangeDrawer({
  zh = false,
  projectId,
  draft,
  actions,
  principles,
  principlesRead,
  targetRefs,
  defaultTargetRef,
  saving,
  t,
  onCancel,
  onCreate,
}: Props) {
  const work = useWork();
  const versions = work?.project === projectId ? work.catalog.experiments.flatMap((e) => e.versions) : [];
  const destination = draft.destinationRef || defaultTargetRef;
  const count = (n: number) => (zh ? n + " 项" : String(n));
  const selected = principles?.filter(
    (p) =>
      p.application === "base" ||
      draft.principleKeys.includes(p.key) ||
      (p.legacyKey && draft.principleKeys.includes(p.legacyKey)),
  ).length;
  const spaces = work?.project === projectId ? work.index.spaces.filter(s => !s.archived) : [];
  const missingSpace = !!draft.initialSpace && !spaces.some(s => s.id === draft.initialSpace);
  const ready = Boolean(draft.title.trim()) && !saving && !missingSpace;
  return (
    <section
      className="change-drawer"
      aria-labelledby="change-title"
      onKeyDown={(event) => {
        if (
          event.key !== "Escape" ||
          event.defaultPrevented ||
          event.nativeEvent.isComposing ||
          saving ||
          (event.target as Element).closest("dialog[open]")
        )
          return;
        event.preventDefault();
        onCancel();
      }}
    >
      <header className="change-drawer__header workspace-page-header" data-tauri-drag-region>
        <button type="button" className="creation-back" disabled={saving} onClick={onCancel} aria-label={t.backToBoard}>
          <ArrowLeftIcon />
        </button>
        <h2 className="workspace-page-title" id="change-title">
          <Concept kind="change" display="icon" size={18} /> {t.createChange}
        </h2>
        <ActionGroup
          className="change-drawer__actions"
          secondary={
            <ActionButton type="button" purpose="assist" onClick={onCancel} disabled={saving}>
              {t.cancel}
            </ActionButton>
          }
          primary={
            <ActionButton
              type="submit"
              form="change-creation"
              purpose="entry"
              className="button-cmp--flat"
              busy={saving}
              busyLabel={t.creating}
              disabled={!ready}
            >
              {zh ? "创建变更" : "Create Change"}
            </ActionButton>
          }
        />
      </header>
      <form
        className="change-drawer__body change-sheet"
        id="change-creation"
        onSubmit={(event) => {
          event.preventDefault();
          if (ready) onCreate();
        }}
      >
        <div className="change-drawer__scroll">
          <div className="change-drawer__content">
            <input
              id="new-change-title"
              aria-label={t.changeTitle}
              autoFocus
              required
              placeholder={zh ? "变更标题" : "Change title"}
              value={draft.title}
              onChange={(event) => actions.setTitle(event.target.value)}
            />
            <label className="creation-plan" htmlFor="new-change-description">
              <span>
                <EditIcon />
                {zh ? "变更描述" : "Change description"}
              </span>
              <textarea
                id="new-change-description"
                value={draft.description}
                rows={5}
                placeholder={
                  zh
                    ? "想改变什么？可以先写下想法，稍后再完善方案。"
                    : "Describe the change. You can refine the plan later."
                }
                onChange={(event) => actions.setDescription(event.target.value)}
              />
            </label>
          </div>
        </div>
        <aside className="creation-inspector change-inspector">
          {actions.setOriginals && (
            <CreationMaterials
              project={projectId}
              zh={zh}
              space={draft.initialSpace}
              versions={versions}
              value={draft.draftOriginals}
              update={actions.setOriginals}
            />
          )}
          <section className="creation-settings">
            <h3>{zh ? "变更设置" : "Change settings"}</h3>
            {actions.setSpace && (spaces.length > 0 || missingSpace) && <label className="creation-setting" htmlFor="new-change-space">
              <Concept display="icon" kind="space" />
              <span>{zh ? "所属空间" : "Space"}</span>
              <select id="new-change-space" value={draft.initialSpace ?? ""} disabled={saving}
                onChange={(event) => actions.setSpace?.(event.target.value || undefined)}>
                <option value="">{zh ? "未归入空间" : "No space"}</option>
                {missingSpace && <option value={draft.initialSpace} disabled>{zh ? "空间不可用，请重新选择" : "Space unavailable, choose again"}</option>}
                {spaces.map(space => <option key={space.id} value={space.id}>{space.title}</option>)}
              </select>
            </label>}
            <label className="creation-setting" htmlFor="new-change-destination">
              <GuideIcon />
              <span>{zh ? "目标分支" : t.targetRef}</span>
              <select
                id="new-change-destination"
                value={destination}
                aria-label={t.targetRef}
                onChange={(event) => actions.setDestinationRef(event.target.value)}
              >
                {targetRefs.map((ref) => (
                  <option value={ref} key={ref}>
                    {ref}
                  </option>
                ))}
              </select>
            </label>
            <details>
              <summary className="creation-setting">
                <PrincipleIcon />
                <span>{t.principles}</span>
                <small>{count(selected ?? draft.principleKeys.length)}</small>
                <ChevronRightIcon />
              </summary>
              {principlesRead && <CatalogReadFeedback read={principlesRead} loaded={principles !== null} t={t} />}
              {principles && (
                <ChangePrincipleChoices
                  principles={principles}
                  selectedKeys={draft.principleKeys}
                  t={t}
                  onChange={actions.setPrincipleKeys}
                />
              )}
            </details>
            <details className="change-drawer__context">
              <summary className="creation-setting">
                <Concept kind="change" display="icon" size={17} />
                <span className="change-drawer__field-label">{t.contextChanges}</span>
                <small>
                  {draft.contextChangeIds.length ? count(draft.contextChangeIds.length) : zh ? "添加" : "Add"}
                </small>
                <ChevronRightIcon />
              </summary>
              <ChangeContextChoices
                projectId={projectId}
                t={t}
                ownerId={null}
                selectedIds={draft.contextChangeIds}
                emptyLabel={t.contextChangesEmpty}
                onChange={actions.setContextChangeIds}
              />
            </details>
            <NewChangeServiceSelector
              projectId={projectId}
              selectedServiceIds={draft.selectedServiceIds}
              saving={saving}
              t={t}
              onChange={actions.setSelectedServiceIds}
            />
          </section>
        </aside>
      </form>
    </section>
  );
}
