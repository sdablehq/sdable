import { useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { locales, type Locale } from "../../i18n/locales";
import "./definitionPlanWorkspace.scss";

export function DefinitionPlanDialog({ locale, title, titleAction, destinationRef, plans, pendingPlanId, refresh, reading = false, onClose, children }: {
  plans?: { label?: string; id: string | null; detail?: string | null; tabs: { id: string; label: string; disabled: boolean }[]; select: (id: string) => void } | undefined;
  destinationRef?: string | null | undefined;
  pendingPlanId?: string | null | undefined;
  refresh?: { label: string; onClick: () => void | Promise<unknown> } | undefined;
  reading?: boolean;
  locale: Locale; title: string; titleAction?: ReactNode; onClose: () => void; children: ReactNode;
}) {
  const selectedTab = useRef<HTMLButtonElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const position = useRef<{ planId: string; top: number } | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const titleId = useId();
  const selectedId = plans?.id;
  const readingMaterials = refreshing || reading;
  useLayoutEffect(() => {
    if (pendingPlanId || !position.current) return;
    if (selectedId === position.current.planId && scroll.current) scroll.current.scrollTop = position.current.top;
    else position.current = null;
  }, [pendingPlanId, selectedId]);
  const readAgain = async () => {
    if (!refresh || readingMaterials) return;
    setRefreshing(true);
    await Promise.resolve().then(() => refresh.onClick()).catch(() => undefined);
    setRefreshing(false);
  };
  const body = <>
    <header className="definition-plan-dialog__header">
      <div className="definition-plan-dialog__title">
        <h2 id={titleId}>{title}</h2>
        {titleAction}
        {plans?.detail && <small>{plans.detail}</small>}
        {destinationRef && <span className="definition-plan-dialog__target" title={destinationRef}>
          {locales[locale].targetRef} <code>{destinationRef}</code>
        </span>}
        {plans?.id && refresh && <IconButton purpose="assist" className="definition-plan-dialog__refresh"
          label={refresh.label} busy={readingMaterials} onClick={() => void readAgain()}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
      </div>
    </header>
    <div ref={scroll} className="definition-plan-dialog__scroll" onScroll={event => {
      if (selectedId) position.current = { planId: selectedId, top: event.currentTarget.scrollTop };
    }}>{children}</div>
  </>;
  return <Dialog className="definition-plan-dialog" onClose={onClose} labelledBy={titleId} initialFocus={selectedTab}>
    <div className="confirmation-card definition-plan-dialog__surface">
      <DialogCloseButton label={locales[locale].close} onClick={onClose} />
      {plans ? <DocumentTabs selectedTabRef={selectedTab} tabs={plans.tabs} value={plans.id} onChange={plans.select}
        label={plans.label ?? (locale === "zh-CN" ? "会话方案" : "Session proposals")}
        tabsClassName="definition-plan-dialog__tabs" className="definition-plan-dialog__panel">
        {body}
      </DocumentTabs> : body}
    </div>
  </Dialog>;
}
