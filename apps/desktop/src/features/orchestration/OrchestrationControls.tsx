import { HistoricalAcceptDialog } from "../projects/HistoricalAcceptDialog";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { FlowchartIcon, PauseIcon, PlayIcon } from "../../components/ui/icons";
import { OrchestrationDialog } from "./OrchestrationDialog";
import { useId, useState, type DragEvent } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { adoptionBlockReason, control, useOrchestrationSummary } from "./store";
import type { AdoptionCandidate } from "./store";
import { setPrepared, useCardMarker } from "./cardMarkers";
import type { ChangeSummary } from "../../types/change";
import { boardQueryCopy } from "../projects/boardQueryCopy";
import { useLocale } from "../../i18n";
import { orchestrationCopy } from "./orchestrationCopy";
import type { Locale } from "../../i18n/locales";
import "./orchestration.css";
type PreparedPresentation = "board" | "detail";
export function PreparedMark({ checked, disabled = false, busy = false, label, presentation = "detail", describedBy, onChange }: {
  checked: boolean;
  disabled?: boolean;
  busy?: boolean;
  label: string;
  presentation?: PreparedPresentation;
  describedBy?: string | undefined;
  onChange: (checked: boolean) => void;
}) {
  return <div className={`prepared-control prepared-control--${presentation}`} data-busy={busy || undefined} onClick={event => event.stopPropagation()}>
    <label className="prepared-control__label">
      <input className="prepared-control__input" type="checkbox" checked={checked} disabled={disabled} aria-busy={busy || undefined} aria-describedby={describedBy} onChange={event => onChange(event.target.checked)} />
      <span className="prepared-control__box" aria-hidden="true"><span className="prepared-control__check" /></span>
      {presentation === "detail" ? <span className="prepared-control__text">{label}</span> : <span className="sr-only">{label}</span>}
    </label>
  </div>;
}

export function PreparedCheckbox({ change, presentation = "detail" }: { change: Pick<ChangeSummary, "projectId" | "id" | "revision" | "stage">; presentation?: PreparedPresentation }) {
  const { marker, busy: isBusy, error } = useCardMarker(change.projectId, "prepared", change.stage === "Draft" ? change.id : null);
  const { locale } = useLocale();
  const copy = orchestrationCopy[locale];
  const helpId = useId();
  if (change.stage !== "Draft") return null;
  return <>
    <PreparedMark checked={marker?.kind === "prepared" && marker.marked}
      disabled={marker === undefined || isBusy} busy={isBusy} label={copy.prepared}
      presentation={presentation} describedBy={presentation === "detail" ? helpId : undefined}
      onChange={checked => void setPrepared(change, checked)} />
    {presentation === "detail" && <TooltipIcon label={copy.prepared} content={copy.preparedHelp} icon="ⓘ" />}
    {presentation === "detail" && <span id={helpId} className="sr-only">{copy.preparedHelp}</span>}
    {error != null && <div className="prepared-control__error" role="status"><ErrorProjection compact error={error} locale={locale} fallback={copy.preparedFailed} summary={copy.preparedFailed} /></div>}
  </>;
}
function ManagedCornerBadgeLabel({ locale }: { locale: Locale }) {
  return <>{boardQueryCopy[locale].managedBadge}</>;
}
export function ManagedQueueBadge({ locale }: { locale: Locale }) {
  return <span className="managed-corner-badge"><ManagedCornerBadgeLabel locale={locale} /></span>;
}
export function ManagedMergedBadge({ change, locale = "zh-CN" }: {
  change: Pick<ChangeSummary, "projectId" | "id" | "stage">; locale?: Locale;
}) {
  const { marker: source } = useCardMarker(change.projectId, "merged", change.stage === "Done" ? change.id : null);
  const [opened, setOpened] = useState(false);
  if (source?.kind !== "merged") return null;
  const record = locale === "zh-CN" ? "查看验收记录" : "View acceptance record";
  return <><button className="managed-corner-badge managed-merged" type="button" title={`${boardQueryCopy[locale].managedBadge}；${record} ${source.commandId}`} onClick={event => { event.stopPropagation(); setOpened(true); }}><ManagedCornerBadgeLabel locale={locale} /></button>
    {opened && <HistoricalAcceptDialog target={{projectId:change.projectId,changeId:change.id,commandId:source.commandId}} locale={locale} onClose={()=>setOpened(false)} />}</>;
}
export function OrchestrationControls(props: { projectId: string; onOpenChange: (id: string) => void | Promise<void>; adoptionDrag?: AdoptionCandidate | null; onAdoptionSettled?: () => void }) {
  return <ProjectOrchestrationControls key={props.projectId} {...props} />;
}

function ProjectOrchestrationControls({ projectId, onOpenChange, adoptionDrag, onAdoptionSettled }: { projectId: string; onOpenChange: (id: string) => void | Promise<void>; adoptionDrag?: AdoptionCandidate | null; onAdoptionSettled?: () => void }) {
  const { locale } = useLocale();
  const copy = orchestrationCopy[locale];
  const { value, error, busy } = useOrchestrationSummary(projectId);
  const [editing, setEditing] = useState(false);
  const [over, setOver] = useState(false);
  const configuration = value?.snapshot.configuration;
  const tasks = value?.snapshot.tasks ?? [];
  const working = tasks.filter(task => !task.handedOver && task.group === "work" && !task.temporary).length;
  const humanStarts = value?.snapshot.humanStartCount;
  const compactCounts = humanStarts != null && humanStarts > 0;
  const blocked = tasks.filter(task => !task.handedOver && task.group === "blocked").length;
  const paused = value?.paused ?? true;
  const active = !paused;
  const pending = busy.has("control");
  const candidate = adoptionDrag ?? null;
  const blockedReason = candidate ? adoptionBlockReason(candidate, value) : null;
  const adopting = candidate != null && busy.has(`adopt:${candidate.changeId}`);
  const workCount = `${working}/${configuration?.workLimit ?? "—"}`;
  const blockedCount = `${blocked}/${configuration?.blockedLimit ?? "—"}`;
  const workLabel = `${copy.automated} ${workCount}${compactCounts ? ` + ${humanStarts} ${copy.manual}` : ""}`;
  const blockedLabel = `${copy.blocked} ${blockedCount}`;
  async function drop(event: DragEvent<HTMLElement>) {
    event.preventDefault();
    setOver(false);
    if (!candidate || blockedReason != null) { onAdoptionSettled?.(); return; }
    await control(projectId, "adopt", { changeId: candidate.changeId });
    onAdoptionSettled?.();
  }
  return <>
    <section
      className="orchestration-control"
      aria-label={copy.title}
      data-running={active}
      data-adoption={candidate && over ? (blockedReason ? "forbidden" : "allowed") : undefined}
      onClick={event => { if (!(event.target as HTMLElement).closest("button")) setEditing(true); }}
      onDragEnter={candidate ? event => { event.preventDefault(); setOver(true); } : undefined}
      onDragOver={candidate ? event => { event.preventDefault(); event.dataTransfer.dropEffect = blockedReason ? "none" : "move"; setOver(true); } : undefined}
      onDragLeave={candidate ? event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false); } : undefined}
      onDrop={candidate ? event => void drop(event) : undefined}
    >
      {active && <div className="orchestration-control__waves" aria-hidden="true" />}
      <div className="orchestration-control__header">
        <FlowchartIcon aria-hidden="true" size={16} />
        <button type="button" className="orchestration-control__title" aria-label={copy.openBoard} onClick={() => setEditing(true)}>{copy.title}</button>
        <div className="orchestration-control__actions">
          <IconButton purpose="assist" label={paused ? copy.resume : copy.pause} disabled={!configuration || pending} onClick={() => void control(projectId, paused ? "play" : "pause")}>
            {paused ? <PlayIcon aria-hidden="true" /> : <PauseIcon aria-hidden="true" />}
          </IconButton>
        </div>
      </div>
      <button type="button" className="orchestration-control__counts" data-compact={compactCounts || undefined} title={copy.counts} aria-live="polite"
        aria-label={`${workLabel}；${blockedLabel}。${copy.openBoard}`} onClick={() => setEditing(true)}>
        <span title={workLabel}>
          {compactCounts ? `${workCount} +${humanStarts}${locale === "zh-CN" ? "" : " "}${copy.manual}` : `${copy.work} ${workCount}`}
        </span><span className="orchestration-control__separator" aria-hidden="true" /><span title={blockedLabel}>
          {compactCounts ? blockedCount : blockedLabel}
        </span>
      </button>
      {candidate && over && blockedReason && <p className="orchestration-control__adoption" role="status" aria-busy={adopting}>{`⊘ ${copy.cannotDrop} · ${copy[blockedReason]}`}</p>}
    </section>
    {(error != null || value?.failure != null) && <div className="orchestration-control__error"><ErrorProjection compact error={error ?? value?.failure} locale={locale} fallback={copy.failed} /><ActionButton purpose="assist" type="button" onClick={() => setEditing(true)}>{copy.recover}</ActionButton></div>}
    {editing && <OrchestrationDialog projectId={projectId} onOpenChange={onOpenChange} onClose={() => setEditing(false)} />}
  </>;
}
