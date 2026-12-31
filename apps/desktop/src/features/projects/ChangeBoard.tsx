import { Concept } from "../../components/ui/Concept";
import { createPortal } from "react-dom";
import { invoke } from "../../lib/desktop";
import { InitiativeWorkspace } from "../initiative/InitiativeWorkspace";
import { graphChanges, graphMembers } from "../initiative/initiativeGraphState";
import { PreparedCheckbox, ManagedQueueBadge } from "../orchestration/OrchestrationControls";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { BoardSegments, useInitiativeHighlight, type InitiativeHighlight } from "../initiative/BoardSegments";
import type { BoardTimeSelection } from "./boardTimeRange";
import type { BoardCard, PendingWorkRoundBlockers } from "../../types/projection";
import type { InitiativeRecord } from "../../types/session";
import { useEmptyInitiatives } from "./useEmptyInitiatives";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { commandOutcomeIsUnknown } from "../../lib/errors";
import { useChangeQueryStream } from "./useChangeQueryStream";
import { ChangeColumnFeedback } from "./ChangeColumnFeedback";
import { ChangeLoadMore } from "./ChangeLoadMore";
import type { CardActionRun } from "./useCardPreparation";
import type { Locale, Translation } from "../../i18n/locales";
import type { BoardChange as Change, ChangeStage } from "../../types/change";
import { MAIN_STAGES, type ChangeLifecycleOperationMap } from "./changeLifecycle";
import { ActionButton } from "../../components/ui/ActionButton";
import { AgentIntentPreview } from "../../components/agent/AgentIntentPreview";
import { BoardWorkRoundPlayback } from "./WorkRoundHeaderControls";
import { CardAcceptAction } from "./CardAcceptAction";
import { ChangeActivityStatus } from "./ChangeActivityStatus";
import { changeIdentityStyle, type ChangeIdentityColors } from "./changeIdentityColors";
import { useRecordChangeIdentityColors } from "./useChangeIdentityColors";
import { useOrchestrationSummary, type AdoptionCandidate } from "../orchestration/store";

import { ChangeTimes } from "./ChangeTimes";
import {
  ReadyRequirementSummaryCard,
  ReadyRequirementSummaryContext,
  useReadyRequirementSummaries,
} from "./ReadyRequirementSummary";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { IconButton } from "../../components/ui/IconButton";
import { AddIcon, RefreshIcon, WarningIcon } from "../../components/ui/icons";


export type ChangeBoardView = "current" | "cancelled";

type InitiativeDrag = { projectId: string; changeId: string; title: string; initiativeId?: string };
type MembershipIntent = {
  kind: "include" | "remove";
  projectId: string;
  changeId: string;
  changeTitle: string;
  initiativeId: string;
  initiativeTitle: string;
  record: InitiativeRecord;
  requestId: string;
  conflict: boolean;
  error: unknown;
  busy: boolean;
};

type ChangeBoardProps = {
  view: ChangeBoardView;
  onCreateChange?: (() => void) | undefined;
  cancelledHeader?: HTMLElement | null;
  projectId: string;
  range: BoardTimeSelection;
  refreshRevision: number;
  selectedChangeId: string | null;
  onSelectChange: (changeId: string) => void;
  pendingChangeOperations: ChangeLifecycleOperationMap;
  isDraftRunnable: (change: Change) => boolean;
  onAdvanceDraft: (change: Change) => void;
  onWorkRoundPlayback: (item: BoardCard, playing: boolean, commandId: string) => Promise<unknown>;
  onPrepareAccept: (change: Change, run: CardActionRun) => void;
  onOpenChange: (change: Change) => void;
  onOpenChangeById: (id: string) => void | Promise<void>;
  onOpenBlocker?: ((changeId: string, blocker: PendingWorkRoundBlockers) => void) | undefined;
  sessionDropChangeId?: string | null;
  identityColors?: ChangeIdentityColors | undefined;
  linkedChangeId?: string | null | undefined;
  onLinkChange?: ((changeId: string | null) => void) | undefined;
  changeStageLabel: (stage: ChangeStage) => string;
  onInitialPage?: ((stage: ChangeStage, error: unknown | null) => void) | undefined;
  onAdoptionDrag?: ((candidate: AdoptionCandidate | null) => void) | undefined;
  t: Translation;
  locale?: Locale;
};

export function ChangeBoard({
  view,
  onCreateChange,
  cancelledHeader = null,
  projectId,
  range,
  refreshRevision,
  selectedChangeId,
  onSelectChange,
  pendingChangeOperations,
  isDraftRunnable,
  onAdvanceDraft,
  onWorkRoundPlayback,
  onPrepareAccept,
  onOpenChange,
  onOpenChangeById,
  onOpenBlocker,
  sessionDropChangeId,
  identityColors,
  linkedChangeId,
  onLinkChange,
  changeStageLabel,
  onInitialPage,
  onAdoptionDrag,
  t,
  locale = "zh-CN",
}: ChangeBoardProps) {
  const [openedInitiative, setOpenedInitiative] = useState<string | null>(null);
  const [initiativeOpen, setInitiativeOpen] = useState(false);
  const [initiativeDrag, setInitiativeDrag] = useState<InitiativeDrag | null>(null);
  const highlight = useInitiativeHighlight();
  const [membership, setMembership] = useState<MembershipIntent | null>(null);
  const [completionConfirm, setCompletionConfirm] = useState(false);
  const [membershipError, setMembershipError] = useState<unknown>(null);
  const [membershipRevision, setMembershipRevision] = useState(0);
  const membershipTitleId = useId();
  const openInitiative = (id: string) => {
    setOpenedInitiative(id);
    setInitiativeOpen(true);
  };
  const beginInitiativeDrag = (item: BoardCard) => setInitiativeDrag({
    projectId, changeId: item.change.id, title: item.change.title,
    ...(item.initiative?.initiativeId ? { initiativeId: item.initiative.initiativeId } : {}),
  });
  const readInitiative = (initiativeId: string) =>
    invoke<InitiativeRecord>("read_initiative_canvas", { projectId, initiativeId }, { reportFailure: false });
  const removalCompletes = (record: InitiativeRecord, changeId: string) => {
    const remaining = record.members.filter(member => member.changeId !== changeId);
    return remaining.length > 0 && remaining.every(member => member.stage === "Done");
  };
  const dropInitiative = async (initiativeId: string) => {
    const drag = initiativeDrag;
    if (!drag || drag.initiativeId) return;
    try {
      const record = await readInitiative(initiativeId);
      setCompletionConfirm(false);
      setMembership({ kind: "include", projectId, changeId: drag.changeId, changeTitle: drag.title,
        initiativeId, initiativeTitle: record.title, record, requestId: crypto.randomUUID(), conflict: false, error: null, busy: false });
    } catch (reason) { setMembershipError(reason); }
  };
  const dropOutOfInitiative = async () => {
    const drag = initiativeDrag;
    if (!drag?.initiativeId) return;
    try {
      const record = await readInitiative(drag.initiativeId);
      setCompletionConfirm(false);
      setMembership({ kind: "remove", projectId, changeId: drag.changeId, changeTitle: drag.title,
        initiativeId: drag.initiativeId, initiativeTitle: record.title, record, requestId: crypto.randomUUID(), conflict: false, error: null, busy: false });
    } catch (reason) { setMembershipError(reason); }
  };
  const confirmMembership = async () => {
    const intent = membership;
    if (!intent || intent.busy) return;
    setMembership({ ...intent, busy: true, error: null });
    let current: InitiativeRecord;
    try { current = await readInitiative(intent.initiativeId); }
    catch (reason) {
      setMembership({ ...intent, busy: false, error: reason });
      return;
    }
    const graphChanged = current.title !== intent.record.title
      || current.description !== intent.record.description
      || graphChanges(intent.record.members, current.members).length > 0;
    if (graphChanged) {
      setCompletionConfirm(false);
      setMembership({ ...intent, record: current, initiativeTitle: current.title,
        requestId: crypto.randomUUID(), conflict: true, busy: false, error: null });
      return;
    }
    const fresh: MembershipIntent = { ...intent, record: current, initiativeTitle: current.title,
      busy: false, error: null, conflict: false };
    if (intent.kind === "remove" && !completionConfirm && removalCompletes(current, intent.changeId)) {
      setMembership(fresh);
      setCompletionConfirm(true);
      return;
    }
    const previous = graphMembers(current.members);
    const present = previous.some(member => member.changeId === intent.changeId);
    if (intent.kind === "include" ? present : !present) {
      setMembership(null);
      setCompletionConfirm(false);
      return;
    }
    const members = intent.kind === "include"
      ? [...previous, { changeId: intent.changeId, dependsOn: [] }]
      : previous.filter(member => member.changeId !== intent.changeId)
        .map(member => ({ ...member, dependsOn: member.dependsOn.filter(id => id !== intent.changeId) }));
    const previousIds = new Set(previous.map(member => member.changeId));
    const memberStages = Object.fromEntries(current.members
      .filter(member => previousIds.has(member.changeId))
      .map(member => [member.changeId, member.stage ?? null]));
    setMembership({ ...fresh, busy: true });
    try {
      await invoke("update_initiative", { projectId: intent.projectId, requestId: intent.requestId,
        initiativeId: intent.initiativeId, title: current.title, description: current.description, members,
        basis: { title: current.title, description: current.description, members: previous, memberStages } }, { reportFailure: false });
      setMembership(null);
      setCompletionConfirm(false);
      setMembershipRevision(revision => revision + 1);
    } catch (reason) {
      if (commandOutcomeIsUnknown(reason)) {
        setMembership({ ...fresh, busy: false, error: reason });
        return;
      }
      let observed: InitiativeRecord | null = null;
      try { observed = await readInitiative(intent.initiativeId); } catch { observed = null; }
      const changed = observed != null && (observed.title !== current.title
        || observed.description !== current.description
        || graphChanges(current.members, observed.members).length > 0
        || current.members.some(member => (observed!.members.find(candidate => candidate.changeId === member.changeId)?.stage ?? null) !== (member.stage ?? null)));
      if (observed && changed) {
        setCompletionConfirm(false);
        setMembership({ ...fresh, record: observed, initiativeTitle: observed.title,
          requestId: crypto.randomUUID(), conflict: true, busy: false, error: null });
      } else {
        setMembership({ ...fresh, busy: false, error: reason });
      }
    }
  };
  const { value: orchestration } = useOrchestrationSummary(projectId);
  const tasks = orchestration?.snapshot.tasks;
  const managedChanges = useMemo(() => new Set(
    tasks?.filter(task => !task.handedOver && task.group !== "settled").map(task => task.changeId),
  ), [tasks]);

  function renderBoardCard(item: BoardCard) {
    const change = item.change;
    const adoptionStage = change.stage === "Running" || change.stage === "Ready" ? change.stage : null;
    const canDrag = Boolean(adoptionStage && onAdoptionDrag);
    const selected = selectedChangeId === change.id;
    const identityColor = change.stage === "Done" || change.stage === "Cancelled" ? undefined : identityColors?.[change.id];
    const operation = pendingChangeOperations[change.id];
    const busy = operation !== undefined;
    const archived = change.stage === "Done" || change.stage === "Cancelled";
    const active = change.stage === "Running";
    const pending = active ? item.workRound?.pendingBlockers : null;
    const hasAction = !active || item.workRound;
    return (
      <article
        className={`board-card-shell${selected ? " board-card-shell--selected" : ""}${sessionDropChangeId === change.id ? " board-card-shell--session-drop" : ""}${linkedChangeId === change.id ? " change-identity--linked" : ""}`}
        key={change.id}
        data-blocker-attention={Boolean(pending) || undefined}
        data-session-drop-change-id={change.id}
        data-change-identity={identityColor}
        style={changeIdentityStyle(identityColor)}
        draggable={view === "current" && !busy || undefined}
        onDragStart={event => {
          event.stopPropagation();
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", change.id);
          beginInitiativeDrag(item);
          if (adoptionStage && onAdoptionDrag) onAdoptionDrag({ projectId, changeId: change.id, revision: change.revision, stage: adoptionStage });
        }}
        onDragEnd={() => { setInitiativeDrag(null); if (canDrag) onAdoptionDrag?.(null); }}
        onMouseEnter={() => onLinkChange?.(change.id)}
        onMouseLeave={() => onLinkChange?.(null)}
        onFocusCapture={() => onLinkChange?.(change.id)}
        onBlurCapture={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) onLinkChange?.(null); }}
      >
        <button
          type="button"
          className="board-card"
          aria-label={change.stage === "Done" ? `${t.viewDoneChange} ${change.title}` : undefined}
          onClick={() => { onSelectChange(change.id); onOpenChange(change); }}
        >
          <span className="board-card__title" title={change.title}><Concept display="icon" kind="change" />{change.title}</span>
          {archived && <ChangeTimes change={change} />}
        </button>
        {change.stage === "Draft" && <PreparedCheckbox change={change} presentation="board" />}
        {change.stage === "Ready" && <ReadyRequirementSummaryCard change={change} locale={locale} />}
        {active && <ChangeActivityStatus workRound={item.workRound} t={t} locale={locale}
          onOpen={pending && onOpenBlocker ? () => onOpenBlocker(change.id, pending) : undefined} />}
        {adoptionStage && managedChanges.has(change.id) && <ManagedQueueBadge locale={locale} />}
        {!archived && <footer className="board-card__footer">
          <ChangeTimes change={change} />
          {hasAction && <div className="board-card__actions">
            {change.stage === "Draft" && <AgentIntentPreview trigger="approveAndRun">
              <ActionButton purpose="advance" busy={operation === "approveAndRun"} busyLabel={t.approvingAndRunning}
                disabled={!isDraftRunnable(change) || busy} title={!isDraftRunnable(change) ? t.draftStartNeedsPlan : undefined} onClick={() => onAdvanceDraft(change)}>
                {t.startChange}
              </ActionButton>
            </AgentIntentPreview>}
            {change.stage === "Ready" && <CardAcceptAction change={change} t={t} pending={busy} prepare={onPrepareAccept} />}
            {change.stage === "Running" && item.workRound && <BoardWorkRoundPlayback
              playing={item.workRound.playing} disabled={busy} t={t}
              changePlayback={(playing, commandId) => onWorkRoundPlayback(item, playing, commandId)}
            />}
          </div>}
        </footer>}
      </article>
    );
  }

  const stages: readonly ChangeStage[] = view === "cancelled" ? ["Cancelled"] : MAIN_STAGES;
  const canRemove = view === "current" && Boolean(initiativeDrag?.initiativeId);
  return <><div className={view === "cancelled" ? "board-cancelled-query" : "board-columns"} aria-label={view === "cancelled" ? t.cancelledChanges : t.board}
    onDragOver={canRemove ? event => {
      if (event.target !== event.currentTarget) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
    } : undefined}
    onDrop={canRemove ? event => {
      if (event.target !== event.currentTarget) return;
      event.preventDefault();
      void dropOutOfInitiative();
    } : undefined}>
    {stages.map((stage) => <BoardStagePage key={`${projectId}:${stage}`} projectId={projectId} stage={stage} range={range}
      cancelledHeader={cancelledHeader} refreshRevision={refreshRevision + membershipRevision} label={stage === "Cancelled" ? t.cancelledChanges : stage === "Running" ? "Active" : changeStageLabel(stage)} t={t} renderCard={renderBoardCard}
      onCreateChange={onCreateChange} highlight={highlight}
      onInitialPage={onInitialPage} onOpenInitiative={openInitiative} locale={locale}
      canInclude={view === "current" && Boolean(initiativeDrag && !initiativeDrag.initiativeId)}
      canRemove={canRemove}
      onDropInitiative={id => void dropInitiative(id)}
      onDropOut={() => void dropOutOfInitiative()} />)}
  </div>
    {openedInitiative && <InitiativeWorkspace key={`${projectId}:${openedInitiative}`} projectId={projectId}
      initiativeId={openedInitiative} locale={locale} open={initiativeOpen} onClose={() => setInitiativeOpen(false)}
      onOpenChange={onOpenChangeById} />}
    {membership && !completionConfirm && <Dialog className="initiative-confirm" labelledBy={membershipTitleId}
      onClose={() => { if (!membership.busy) setMembership(null); }}>
      <div className="confirmation-card">
        <h2 id={membershipTitleId}>{membership.kind === "include"
          ? (locale === "zh-CN" ? "纳入专项" : "Add to initiative")
          : (locale === "zh-CN" ? "移出专项" : "Remove from initiative")}</h2>
        <p>{membership.changeTitle} → {membership.initiativeTitle}</p>
        {membership.kind === "remove" && <p>{locale === "zh-CN" ? "移出后将解除该变更的相连依赖。" : "Removing it also disconnects its dependencies."}</p>}
        {membership.conflict && <section role="status" className="initiative-workspace__review">
          <p>{locale === "zh-CN" ? "确认依据已变化，已更新为当前事实，请重新确认。" : "The basis changed. Current facts are shown below; confirm again."}</p>
          <ul>{membership.record.members.map(member => <li key={member.changeId}>{member.title ?? member.changeId}</li>)}</ul>
        </section>}
        {membership.error != null && <ErrorProjection error={membership.error} fallback={t.unknownError} />}
        <div className="confirmation-actions">
          <ActionButton purpose="assist" disabled={membership.busy} onClick={() => setMembership(null)}>{t.cancel}</ActionButton>
          <ActionButton purpose="advance" busy={membership.busy} onClick={() => void confirmMembership()}>
            {membership.kind === "include" ? (locale === "zh-CN" ? "纳入专项" : "Add to initiative") : (locale === "zh-CN" ? "移出专项" : "Remove from initiative")}
          </ActionButton>
        </div>
      </div>
    </Dialog>}
    {membership && completionConfirm && <Dialog className="initiative-confirm" labelledBy={membershipTitleId}
      onClose={() => { if (!membership.busy) { setCompletionConfirm(false); setMembership(null); } }}>
      <div className="confirmation-card">
        <h2 id={membershipTitleId}>{locale === "zh-CN" ? "移除并完成专项" : "Remove and complete initiative"}</h2>
        <p>{locale === "zh-CN"
          ? `移除 ${membership.changeTitle} 后，「${membership.initiativeTitle}」将解除活动归属并转为已完成。`
          : `Removing ${membership.changeTitle} releases “${membership.initiativeTitle}” from its active membership and marks it completed.`}</p>
        {membership.error != null && <ErrorProjection error={membership.error} fallback={t.unknownError} />}
        <div className="confirmation-actions">
          <ActionButton purpose="assist" disabled={membership.busy} onClick={() => { setCompletionConfirm(false); setMembership(null); }}>{t.cancel}</ActionButton>
          <ActionButton purpose="advance" busy={membership.busy} onClick={() => void confirmMembership()}>
            {locale === "zh-CN" ? "移除并完成专项" : "Remove and complete"}
          </ActionButton>
        </div>
      </div>
    </Dialog>}
    {membershipError != null && <Dialog className="initiative-confirm" labelledBy={membershipTitleId} onClose={() => setMembershipError(null)}>
      <div className="confirmation-card">
        <header>
          <h2 id={membershipTitleId} className="settings-section-title">{locale === "zh-CN" ? "无法读取专项" : "Could not read the initiative"}</h2>
          <DialogCloseButton label={t.close} onClick={() => setMembershipError(null)} />
        </header>
        <DialogBody><ErrorProjection error={membershipError} locale={locale} fallback={t.unknownError} /></DialogBody>
      </div>
    </Dialog>}
  </>;
}


function outsideInitiative(target: EventTarget) {
  return target instanceof Element && !target.closest(".board-initiative-card, .board-empty-initiative");
}

function BoardStagePage({ projectId, cancelledHeader, stage, range, refreshRevision, label, t, renderCard, onInitialPage, onOpenInitiative, locale, onCreateChange, highlight,
  canInclude, canRemove, onDropInitiative, onDropOut }: {
  onCreateChange: ChangeBoardProps["onCreateChange"];
  highlight: InitiativeHighlight;
  cancelledHeader: HTMLElement | null;
  projectId: string; stage: ChangeStage; range: BoardTimeSelection; refreshRevision: number; label: string; t: Translation; renderCard: (item: BoardCard) => ReactNode;
  onInitialPage?: ((stage: ChangeStage, error: unknown | null) => void) | undefined;
  onOpenInitiative: (id: string) => void;
  locale: Locale;
  canInclude: boolean; canRemove: boolean;
  onDropInitiative: (initiativeId: string) => void;
  onDropOut: () => void;
}) {
  const column = useRef<HTMLElement>(null);
  const [visible, setVisible] = useState(stage === "Cancelled");
  const [overColumn, setOverColumn] = useState(false);
  const [overEmpty, setOverEmpty] = useState<string | null>(null);
  const empty = useEmptyInitiatives(projectId, stage === "Draft", refreshRevision);
  useEffect(() => {
    if (visible || !column.current) return;
    if (typeof IntersectionObserver === "undefined") { setVisible(true); return; }
    const observer = new IntersectionObserver(entries => {
      if (entries.some(entry => entry.isIntersecting)) setVisible(true);
    });
    observer.observe(column.current);
    return () => observer.disconnect();
  }, [visible]);
  useEffect(() => {
    if (!canInclude && !canRemove) { setOverColumn(false); setOverEmpty(null); }
  }, [canInclude, canRemove]);
  const query = useChangeQueryStream(projectId, { stage, limit: 50 }, range, refreshRevision, visible);
  const readyCards = useMemo(
    () => stage === "Ready"
      ? (query.page?.items ?? []).filter(item => item.change.stage === "Ready")
          .map(item => ({
            changeId: item.change.id,
            revision: item.change.revision,
            candidateBasis: item.change.candidateBasis ?? null,
            reviewRevision: item.change.reviewRevision ?? 0,
          }))
      : [],
    [query.page, stage],
  );
  const readySummaries = useReadyRequirementSummaries(projectId, readyCards, stage === "Ready" && visible);
  const recordIdentityColors = useRecordChangeIdentityColors(projectId);
  useEffect(() => {
    if (query.error) onInitialPage?.(stage, query.error);
    else if (query.page) onInitialPage?.(stage, null);
  }, [stage, query.error, query.page, onInitialPage]);
  useEffect(() => {
    if (query.page) recordIdentityColors(query.page.items.map(item => item.change));
  }, [query.page, recordIdentityColors]);
  const readingStatus = query.page ? t.boardColumnUpdating : t.boardColumnReading;
  const status = query.loading ? readingStatus : query.page && (query.updated || query.error) ? t.changePageStale : null;
  const cancelled = stage === "Cancelled";
  const summary = <>
    {stage !== "Done" && <span className={cancelled ? "board-main__count" : "board-column__count"}>
      {query.page && !query.page.countsDeferred ? `${query.page.matchedCount} / ${query.page.totalCount}` : "—"}
    </span>}
    <span className="board-column__status-slot">
      {query.loading ? <TooltipIcon label={readingStatus} icon={<RefreshIcon size={11} className="board-column__status-icon" />} />
        : status ? <TooltipIcon label={status} tone="warning" icon={<WarningIcon size={11} />} /> : null}
    </span>
  </>;
  return <ReadyRequirementSummaryContext.Provider value={readySummaries}><section ref={column} className={`board-column board-column--${stage.toLowerCase()}`} aria-label={label} aria-busy={query.loading}>
    {cancelled
      ? cancelledHeader && createPortal(summary, cancelledHeader)
      : <div className="board-column__header">
          <h2>{label}</h2>{summary}
          {stage === "Draft" && onCreateChange && <TooltipIcon label={t.createChange} side="bottom" trigger={
            <IconButton purpose="assist" className="board-draft-add" label={t.createChange} title={undefined} onClick={onCreateChange}>
              <AddIcon size={18} aria-hidden="true" />
            </IconButton>
          } />}
        </div>}
    <ChangeColumnFeedback error={query.error} retry={query.retry} t={t} />
    {empty.error != null && <div className="change-column-feedback">
      <div>
        <ErrorProjection compact error={empty.error} fallback={t.unknownError} locale={locale}
          title={locale === "zh-CN" ? "无法读取空专项" : "Could not load empty initiatives"} />
        <ActionButton purpose="assist" busy={empty.loading} onClick={empty.retry}>{t.changePageRetry}</ActionButton>
      </div>
    </div>}
    <div className={stage === "Cancelled" ? "board-cancelled-grid" : "board-column__cards"}
      data-initiative-drag={canInclude ? "include" : canRemove ? "remove" : undefined}
      data-drop-target={overColumn || undefined}
      onDragOver={canRemove ? event => {
        if (!outsideInitiative(event.target)) { setOverColumn(false); return; }
        event.preventDefault();
        event.dataTransfer.dropEffect = "move";
        setOverColumn(true);
      } : undefined}
      onDragLeave={canRemove ? event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOverColumn(false); } : undefined}
      onDrop={canRemove ? event => {
        if (!outsideInitiative(event.target)) return;
        event.preventDefault();
        setOverColumn(false);
        onDropOut();
      } : undefined}>
      {stage === "Draft" && empty.initiatives.map(initiative => <button type="button" key={initiative.initiativeId}
        className="board-empty-initiative" title={initiative.title}
        data-drop-target={overEmpty === initiative.initiativeId || undefined}
        onClick={() => onOpenInitiative(initiative.initiativeId)}
        onDragOver={canInclude ? event => {
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          setOverEmpty(initiative.initiativeId);
        } : undefined}
        onDragLeave={canInclude ? event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOverEmpty(null); } : undefined}
        onDrop={canInclude ? event => {
          event.preventDefault();
          setOverEmpty(null);
          onDropInitiative(initiative.initiativeId);
        } : undefined}>
        <span className="board-empty-initiative__number">#{initiative.number}</span>
        <span className="board-empty-initiative__title"><Concept display="icon" kind="initiative" />{initiative.title}</span>
      </button>)}
      {cancelled ? query.page?.items.map(renderCard) : <BoardSegments
        pages={query.itemPages} renderCard={renderCard} locale={locale} highlight={highlight}
        onOpen={onOpenInitiative} canInclude={canInclude} onInclude={onDropInitiative} />}
    </div>
    <ChangeLoadMore query={query} t={t} />
  </section></ReadyRequirementSummaryContext.Provider>;
}
