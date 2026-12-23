import { useId, type ReactNode, type Ref } from "react";
import "./DocumentTabs.scss";

export function DocumentTabs<T extends string>({ tabs, value, onChange, label, children, selectedTabRef, orientation = "horizontal", className = "", tabsClassName = "" }: {
  tabs: readonly { id: T; label: ReactNode; disabled?: boolean; accessibleName?: string }[]; value: T | null; onChange: (value: T) => void;
  selectedTabRef?: Ref<HTMLButtonElement>;
  orientation?: "horizontal" | "vertical";
  label: string; children: ReactNode; className?: string; tabsClassName?: string;
}) {
  const id = useId();
  const tabStop = tabs.some(tab => tab.id === value && !tab.disabled) ? value : tabs.find(tab => !tab.disabled)?.id;
  const forward = orientation === "vertical" ? "ArrowDown" : "ArrowRight";
  const backward = orientation === "vertical" ? "ArrowUp" : "ArrowLeft";
  return <>
    <div className={`document-tabs ${tabsClassName}`} role="tablist" aria-label={label} aria-orientation={orientation}>
      {tabs.map((tab, index) => <button key={tab.id} ref={tabStop === tab.id ? selectedTabRef : undefined} type="button" disabled={tab.disabled} role="tab" id={`${id}-${tab.id}`} aria-controls={`${id}-panel`} aria-selected={value === tab.id} tabIndex={tabStop === tab.id ? 0 : -1} onClick={() => onChange(tab.id)}
        aria-label={tab.accessibleName} title={tab.accessibleName}
        onFocus={event => event.currentTarget.scrollIntoView({ block: "nearest", inline: "nearest" })} onKeyDown={event => {
        const enabled = tabs.map((item, i) => item.disabled ? -1 : i).filter(i => i >= 0);
        const position = enabled.indexOf(index);
        const next = event.key === forward ? enabled[(position + 1) % enabled.length] : event.key === backward ? enabled[(position + enabled.length - 1) % enabled.length] : event.key === "Home" ? enabled[0] : event.key === "End" ? enabled.at(-1) : null;
        if (next == null) return;
        const nextTab = tabs[next];
        if (!nextTab) return;
        event.preventDefault(); onChange(nextTab.id);
        (event.currentTarget.parentElement?.children[next] as HTMLButtonElement | undefined)?.focus();
      }}>{tab.label}</button>)}
    </div>
    <div className={className} id={`${id}-panel`} role="tabpanel" aria-labelledby={value === null ? undefined : `${id}-${value}`} aria-label={value === null ? label : undefined} tabIndex={0}>{children}</div>
  </>;
}
