import { Concept } from "../../components/ui/Concept";
import { ArrowLeftIcon, ConversationIcon, EyeIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import type { ChangeSummary as Change } from "../../types/change";
import { TooltipIcon } from "../../components/ui/TooltipIcon";

export function WorkspaceBack({ t, onBack, label = t.backToBoard }: { t: Translation; label?: string; onBack: () => void }) {
  return <button type="button" className="workspace-view-back" onClick={onBack} aria-label={label} title={label}><ArrowLeftIcon size={18} aria-hidden="true" /></button>;
}

export function ChangeWorkspaceTabs({ active, change, canOpenChat, t, onOpenDetail, onOpenChat, onOpenPreview }: { active: "detail" | "chat" | "preview"; change: Pick<Change, "title">; canOpenChat: boolean; t: Translation; onOpenDetail: () => void; onOpenChat: () => void; onOpenPreview?: (() => void) | undefined }) {
  return <nav className="workspace-view-tabs" aria-label={t.workspaceViews}><div className="workspace-view-tabs__modes" role="tablist" aria-label={change.title}>
    <button type="button" role="tab" aria-selected={active === "detail"} className={active === "detail" ? "is-active" : ""} onClick={onOpenDetail} aria-label={t.changeDetail} title={t.changeDetail}><Concept kind="change" display="icon" /><span>{t.changeDetail}</span></button>
    <span className="workspace-view-tabs__chat"><button type="button" role="tab" aria-selected={active === "chat"} className={active === "chat" ? "is-active" : ""} onClick={onOpenChat} disabled={!canOpenChat} aria-label={t.discussion} title={t.discussion}><ConversationIcon size={15} aria-hidden="true" /><span>{t.discussion}</span></button>{!canOpenChat && <TooltipIcon label={t.noAvailableAgent} tone="warning" />}</span>
    {onOpenPreview && <button type="button" role="tab" aria-selected={active === "preview"} className={active === "preview" ? "is-active" : ""} onClick={onOpenPreview} aria-label={t.preview} title={t.preview}><EyeIcon size={15} aria-hidden="true" /><span>{t.preview}</span></button>}
  </div></nav>;
}
