import type { Translation } from "../../i18n/locales";
import type { ChangeSummary as Change } from "../../types/change";
import { TooltipIcon } from "../../components/ui/TooltipIcon";

export function WorkspaceBack({ t, onBack }: { t: Translation; onBack: () => void }) {
  return <button type="button" className="workspace-view-back" onClick={onBack} aria-label={t.backToBoard} title={t.backToBoard}><span aria-hidden="true">←</span></button>;
}

export function ChangeWorkspaceTabs({ active, change, canOpenChat, t, onOpenDetail, onOpenChat, onOpenPreview }: { active: "detail" | "chat" | "preview"; change: Pick<Change, "title">; canOpenChat: boolean; t: Translation; onOpenDetail: () => void; onOpenChat: () => void; onOpenPreview?: (() => void) | undefined }) {
  return <nav className="workspace-view-tabs" aria-label={t.workspaceViews}><div className="workspace-view-tabs__modes" role="tablist" aria-label={change.title}>
    <button type="button" role="tab" aria-selected={active === "detail"} className={active === "detail" ? "is-active" : ""} onClick={onOpenDetail}>{t.changeDetail}</button>
    <span className="workspace-view-tabs__chat"><button type="button" role="tab" aria-selected={active === "chat"} className={active === "chat" ? "is-active" : ""} onClick={onOpenChat} disabled={!canOpenChat}>{t.discussion}</button>{!canOpenChat && <TooltipIcon label={t.noAvailableAgent} tone="warning" />}</span>
    {onOpenPreview && <button type="button" role="tab" aria-selected={active === "preview"} className={active === "preview" ? "is-active" : ""} onClick={onOpenPreview}>{t.preview}</button>}
  </div></nav>;
}
