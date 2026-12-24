import { DeliveryFields, validScope } from "./DeliveryFields";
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
  ProjectBoxIcon,
} from "../../components/ui/icons";
import { useWork } from "../exploration/work";
import { CreationMaterials } from "./CreationMaterials";
import type { Translation } from "../../i18n/locales";
import type { PrincipleRecord } from "../../types/semantics";
import type { ChangeCreationDraft } from "./changeCreationDraft";
import { NewChangeServiceSelector } from "./ChangeServiceSelector";
import { ChangeContextChoices } from "./ChangeContextChoices";

type CreateChangeDraftActions = {
  setDelivery?: (value: ChangeCreationDraft["delivery"]) => void;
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
  const ready = Boolean(draft.title.trim()) && validScope(draft.delivery) && !saving;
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
          {t.createChange}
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
        className="change-drawer__body"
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
                {zh ? "交付方案" : "Delivery plan"}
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
            {actions.setDelivery && (
              <DeliveryFields
                destination={destination || null}
                value={draft.delivery}
                versions={versions}
                update={actions.setDelivery}
                zh={zh}
                project={projectId}
              />
            )}
          </div>
        </div>
        <aside className="creation-inspector">
          {actions.setDelivery && (
            <CreationMaterials
              project={projectId}
              zh={zh}
              versions={versions}
              value={draft.delivery}
              update={actions.setDelivery}
            />
          )}
          <section className="creation-settings">
            <h3>{zh ? "变更设置" : "Change settings"}</h3>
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
                <ProjectBoxIcon />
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
