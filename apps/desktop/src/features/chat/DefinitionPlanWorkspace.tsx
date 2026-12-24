import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ActionButton } from "../../components/ui/ActionButton";
import { SessionPlanEntryButton } from "./SessionPlanEntryButton";
import { DefinitionPlanDialog } from "./DefinitionPlanDialog";
import { locales, type Locale } from "../../i18n/locales";
import { DefinitionReview } from "./DefinitionReview";
import { DefinitionRevisionContent } from "../definition/DefinitionRevisionContent";
import type { DefinitionActionsRenderer } from "./definitionReviewPresentation";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { rememberDefinitionPlan } from "../../state/workspace/definitionState";
import { activeDefinitionPlans, definitionPlanEntryState, sessionPlanEntryState, type DefinitionPlan } from "./definitionPlanHistory";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { DefinitionPlanContext, type DefinitionPlanReader } from "./DefinitionPlanContext";
import { useProjectPlanEntryFact, useSessionViewActive, useSessionViewHost } from "./ChatWorkspace";
import { useAgentInteractions } from "./useAgentInteractions";
import { AgentInteractionView } from "./AgentInteraction";
import { InteractionHistory } from "./InteractionContent";
import { definitionRevisionAnchor } from "./interactionTimeline";
import type {
  AgentTurn, DefinitionPlanRecord, InitiativePlanSessionMaterials, SessionEvent,
} from "../../types/session";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import { InitiativeReviewDialog, type InitiativeConfirm } from "./InitiativePlanView";
import type { InitiativeProgressRead } from "./InitiativeCreationProgress";
import { InitiativeWorkspace } from "../initiative/InitiativeWorkspace";

const REVISION_ITEM = "__definition-revision__";

export function DefinitionPlanWorkspace({ records = [], identity, locale, renderActions, status = () => null, materialRead, retainMaterials, retryMaterials, refreshMaterials, onAbandon, revisionSource, currentRevisionNumber, revisionEvents = [], revisionTurns = [], revisionRecovery, readOnly = false, initiativeMaterials, onConfirmInitiative, onReadInitiativeProgress, onOpenInitiativeMember, children }: {
  records?: DefinitionPlanRecord[];
  identity: string; locale: Locale; renderActions: DefinitionActionsRenderer; children: ReactNode;
  revisionSource?: { projectId: string; sessionId: string } | null;
  currentRevisionNumber?: number | undefined;
  revisionEvents?: SessionEvent[]; revisionTurns?: AgentTurn[]; revisionRecovery?: ReactNode;
  readOnly?: boolean;
  onAbandon?: ((planId: string) => Promise<unknown>) | undefined;
  initiativeMaterials?: InitiativePlanSessionMaterials | undefined;
  onConfirmInitiative?: InitiativeConfirm | undefined;
  onReadInitiativeProgress?: InitiativeProgressRead | undefined;
  onOpenInitiativeMember?: ((changeId: string) => void) | undefined;
  status?: (plan: DefinitionPlan) => string | null;
  materialRead?: { loaded: boolean; loading: boolean; error: unknown };
  retainMaterials?: () => () => void;
  retryMaterials?: () => void;
  refreshMaterials?: (() => Promise<unknown>) | undefined;
}) {
  const projectEntry = useProjectPlanEntryFact();
  const host = useSessionViewHost("definition-plan");
  const zh = locale === "zh-CN";
  const [opened, setOpened] = useState<{ identity: string; planId: string | null; materialId: string | null; fromAnchor?: boolean } | null>(null);
  const [openedInitiative, setOpenedInitiative] = useState<{
    identity: string; initiativeId: string | null; memberId?: string | undefined; established?: boolean; fixed?: boolean;
  } | null>(null);
  const [canvas, setCanvas] = useState<{ initiativeId: string; open: boolean } | null>(null);
  const [initiativeConfirm, setInitiativeConfirm] = useState<Record<string, { busy: boolean; error: unknown }>>({});
  const owner = useWorkspaceOwner();
  const initiativeSelectionKey = JSON.stringify([identity, "initiatives"]);
  const initiativeEntries = projectEntry?.initiativeEntries ?? [];
  const showInitiativeEntry = initiativeEntries.length > 0 || projectEntry?.error != null;
  const preferredInitiative = owner.store.getState().definition.selectedPlans[initiativeSelectionKey];
  const readableInitiatives = initiativeEntries.map(entry => ({
    ...entry,
    readable: !materialRead?.loaded || !!initiativeMaterials?.proposals.some(proposal =>
      proposal.initiativeId === entry.initiativePlanId && proposal.versions.some(version => version.versionId === entry.versionId)),
  }));
  const reopenInitiative = readableInitiatives.find(entry => entry.readable && entry.initiativeId === preferredInitiative)
    ?? readableInitiatives.find(entry => entry.readable);
  const openInitiativePlan: NonNullable<DefinitionPlanReader["openInitiativePlan"]> = (initiativeId, member) => {
    if (member && !initiativeEntries.some(entry => entry.initiativeId === initiativeId)) projectEntry?.retry();
    setOpened(null);
    setOpenedInitiative({ identity, initiativeId, memberId: member?.planId, established: member?.kind === "initiative" });
  };
  const confirmInitiative: InitiativeConfirm | undefined = onConfirmInitiative && !readOnly
    ? async input => {
      const update = (busy: boolean, error: unknown) =>
        setInitiativeConfirm(current => ({ ...current, [input.versionId]: { busy, error } }));
      update(true, null);
      let result: unknown;
      try {
        result = await onConfirmInitiative(input);
      } catch (error) {
        update(false, error);
        return;
      }
      await refreshMaterials?.().catch(() => undefined);
      projectEntry?.retry();
      update(false, null);
      return result;
    }
    : undefined;
  const latestVersions = projectEntry?.latestVersions;
  const entryAnchors = projectEntry?.anchors;
  const hasProjectEntry = !!projectEntry;
  const projectAnchors = useMemo(() => hasProjectEntry ? (entryAnchors ?? []).filter(anchor =>
    !records.some(record => record.planId === anchor.planId && (record.abandoned
      || (record.versionSequence ?? 0) > (latestVersions?.[anchor.planId] ?? 0)))) : undefined,
  [entryAnchors, hasProjectEntry, latestVersions, records]);
  const versionBehind = (record: DefinitionPlanRecord) =>
    (record.versionSequence ?? 0) < (latestVersions?.[record.planId] ?? 0);
  const collection = activeDefinitionPlans(records).map(item => versionBehind(item.record) ? { ...item, content: null } : item);
  const readablePlans = collection.flatMap(item => item.content ? [item.content] : []);
  const aggregate = definitionPlanEntryState(collection);
  const [abandonOperations, setAbandonOperations] = useState<Record<string, { busy: boolean; error: unknown }>>({});
  const abandonOperationKey = (planId: string) => JSON.stringify([identity, planId]);
  const abandon = async (planId: string) => {
    if (!onAbandon) return;
    const key = abandonOperationKey(planId);
    const update = (busy: boolean, error: unknown) => setAbandonOperations(current => ({ ...current, [key]: { busy, error } }));
    update(true, null);
    try {
      await onAbandon(planId);
      await refreshMaterials?.();
      update(false, null);
    } catch (error) { update(false, error); }
  };
  const abandonAction = (record: DefinitionPlanRecord) => {
    const operation = abandonOperations[abandonOperationKey(record.planId)];
    return !readOnly && <>
      {(record.canAbandon ?? !record.terminal) && onAbandon && <div className="definition-plan-decision__abandon">
        <ActionButton purpose="remove" disabled={operation?.busy}
          onClick={() => void abandon(record.planId)}>{zh ? "放弃方案" : "Abandon proposal"}</ActionButton>
        {operation?.error != null
          && <ErrorProjection error={toAppResponseError(operation.error, locales[locale].unknownError)} locale={locale} />}
      </div>}
    </>;
  };
  const active = useSessionViewActive();
  const revisions = useAgentInteractions({
    projectId: revisionSource?.projectId, sessionId: revisionSource?.sessionId, locale, active: active && !!revisionSource,
  });
  const isSourceRevision = (item: AgentInteractionRequest) => item.payload.kind === "definitionRevision"
    && !!revisionSource && item.sessionId === revisionSource.sessionId && item.projectId === revisionSource.projectId;
  const allRevisionItems = revisions.requests.filter(isSourceRevision);
  const latestRevision = allRevisionItems.reduce<AgentInteractionRequest | null>((latest, item) =>
    !latest || (item.payload.kind === "definitionRevision" && latest.payload.kind === "definitionRevision"
      && item.payload.arguments.proposalRevision > latest.payload.arguments.proposalRevision) ? item : latest, null);
  const currentRevision = latestRevision?.definitionProposal ? latestRevision : null;
  const revisionItems = currentRevision ? [currentRevision] : [];
  const ownsRevision = (item: AgentInteractionRequest) => !!host && isSourceRevision(item);
  const revisionAnchor = (item: AgentInteractionRequest) => definitionRevisionAnchor(item, revisionSource?.sessionId, revisionEvents, revisionTurns);
  const revisionSources = allRevisionItems.flatMap(item => { const anchor = revisionAnchor(item); return anchor ? [anchor] : []; });
  const unreadableRevisions = latestRevision && !latestRevision.definitionProposal ? [latestRevision] : [];
  const failed = materialRead?.error != null || (!!revisionSource && revisions.error != null);
  const planEntryVisible = projectEntry?.available === true || projectEntry?.error != null;
  const hasRecord = records.some(record => !record.abandoned && record.latestProposalEventId !== null) || !!latestRevision;
  const showEntry = planEntryVisible || hasRecord || failed;
  const canOpen = planEntryVisible || !!currentRevision || readablePlans.length > 0 || failed;
  const activeOpened = active && opened?.identity === identity;
  const requested = activeOpened ? opened.planId : null;
  const preferred = requested ?? owner.store.getState().definition.selectedPlans[identity];
  const preferredItem = collection.find(item => item.record.planId === preferred);
  const knownVersionMissing = preferredItem ? versionBehind(preferredItem.record)
    : !!preferred && preferred !== REVISION_ITEM && !!latestVersions?.[preferred] && !records.some(record => record.planId === preferred && record.abandoned);
  const requestedExists = (key: string | null | undefined) => key == null ? false
    : key === REVISION_ITEM ? !!latestRevision
    : collection.some(item => item.record.planId === key) || latestVersions?.[key] !== undefined;
  const firstReadableKey = currentRevision ? REVISION_ITEM : collection.find(item => item.content)?.record.planId ?? null;
  const defaultKey = requestedExists(preferred) ? preferred ?? null : firstReadableKey;
  const effectiveKey = activeOpened ? (requested && requestedExists(requested) ? requested : defaultKey) : null;
  const showingRevision = effectiveKey === REVISION_ITEM;
  const selectedItem = showingRevision || !effectiveKey ? undefined : collection.find(item => item.record.planId === effectiveKey);
  const selectedContent = selectedItem?.content ?? null;
  const shown = activeOpened ? (showingRevision ? null : selectedContent) : null;
  const shownRevision = activeOpened && showingRevision ? currentRevision : null;
  const redirectSource = useRef<{ proposalEventId: string } | null>(null);
  const shownProposalEventId = shown?.proposalEventId;
  useLayoutEffect(() => {
    redirectSource.current = shownProposalEventId ? { proposalEventId: shownProposalEventId } : null;
    return () => { redirectSource.current = null; };
  }, [identity, shownProposalEventId]);
  const captureInitiativeRedirect: NonNullable<DefinitionPlanReader["captureInitiativeRedirect"]> = proposalEventId => {
    const source = redirectSource.current;
    if (source?.proposalEventId !== proposalEventId) return undefined;
    return (initiativeId, member) => {
      if (redirectSource.current === source) openInitiativePlan(initiativeId, member);
    };
  };
  const revisionTitle = currentRevision?.definitionProposal?.title ?? currentRevision?.definitionProposal?.preparedTitle;
  const defaultTitle = defaultKey === REVISION_ITEM ? revisionTitle
    : collection.find(item => item.record.planId === defaultKey)?.content?.review.title;
  const summaryTitle = (activeOpened ? (showingRevision ? revisionTitle : selectedContent?.review.title) : undefined)
    ?? defaultTitle ?? (collection.length === 1 ? collection[0]?.content?.review.title : undefined);
  const rememberedId = showingRevision ? REVISION_ITEM : selectedItem?.record.planId;
  useEffect(() => {
    if (rememberedId) rememberDefinitionPlan(owner, identity, rememberedId);
  }, [owner, identity, rememberedId]);
  if (activeOpened && !showEntry) {
    setOpened(null);
  } else if (activeOpened && requested && effectiveKey && effectiveKey !== requested) {
    setOpened({ identity, planId: effectiveKey, materialId: effectiveKey === REVISION_ITEM ? currentRevision?.requestId ?? null : selectedContent?.proposalEventId ?? null });
  }
  const materialId = showingRevision ? currentRevision?.requestId : selectedContent?.proposalEventId;
  const updated = activeOpened && !!opened.materialId && !!materialId && opened.materialId !== materialId;
  useEffect(() => {
    if (!updated || !materialId) return;
    const timer = window.setTimeout(() => {
      setOpened(current => current === opened ? { ...opened, materialId } : current);
    }, 3000);
    return () => window.clearTimeout(timer);
  }, [updated, opened, materialId]);
  const activeInitiative = active && openedInitiative?.identity === identity ? openedInitiative : null;
  const requestedInitiative = initiativeEntries.find(entry => entry.initiativeId === activeInitiative?.initiativeId);
  const fixedFallback = activeInitiative?.fixed && !requestedInitiative ? reopenInitiative : undefined;
  if (activeInitiative?.fixed && !showInitiativeEntry) {
    setOpenedInitiative(null);
  } else if (activeInitiative && fixedFallback) {
    setOpenedInitiative({ ...activeInitiative, initiativeId: fixedFallback.initiativeId });
  }
  const establishedInitiative = activeInitiative?.established && requestedInitiative
    ? initiativeMaterials?.initiatives.find(item => item.initiativeId === activeInitiative.initiativeId)
    : undefined;
  const acceptedVersion = establishedInitiative?.currentVersion;
  const selectedInitiative = activeInitiative?.established
    ? (establishedInitiative && acceptedVersion ? {
      initiativeId: establishedInitiative.initiativeId,
      initiativePlanId: establishedInitiative.initiativeId,
      versionId: acceptedVersion.versionId,
      title: establishedInitiative.title,
      complete: true,
    } : undefined)
    : requestedInitiative ?? fixedFallback;
  const visible = activeOpened || !!activeInitiative || (!projectEntry && Boolean(host));
  useEffect(() => visible ? retainMaterials?.() : undefined, [visible, identity, retainMaterials]);
  const refreshReading = () => { void revisions.refresh(); void refreshMaterials?.(); };
  const choose = (plan: DefinitionPlan) => {
    const item = collection.find(item => item.content?.id === plan.id);
    if (!item?.content) return;
    if (!projectEntry) refreshReading();
    setOpened({ identity, planId: item.record.planId, materialId: item.content.proposalEventId });
  };
  const openRevision = (item: AgentInteractionRequest) => {
    refreshReading();
    setOpened({ identity, planId: REVISION_ITEM, materialId: item.requestId });
  };
  const openCurrent = () => {
    if (!defaultKey) {
      if (projectEntry?.available || projectEntry?.error != null) {
        refreshReading();
        setOpened({ identity, planId: null, materialId: null });
      }
      return;
    }
    if (defaultKey === REVISION_ITEM) {
      if (!currentRevision) {
        refreshReading();
        setOpened({ identity, planId: REVISION_ITEM, materialId: null });
        return;
      }
      openRevision(currentRevision);
      return;
    }
    const item = collection.find(item => item.record.planId === defaultKey);
    if (!projectEntry) refreshReading();
    setOpened({ identity, planId: defaultKey, materialId: item?.content?.proposalEventId ?? null });
  };
  const open = (plan: DefinitionPlan | null) => plan ? choose(plan) : openCurrent();
  const missingLatest = knownVersionMissing || collection.some(item => item.record.latestProposalEventId && !item.content);
  const waiting = (materialRead && (!materialRead.loaded || materialRead.loading)) || (!!revisionSource && !revisions.loaded);
  const availability = failed ? zh ? "方案读取失败" : "Proposal could not be read"
    : waiting ? zh ? "正在读取方案…" : "Reading proposals…"
    : unreadableRevisions.length ? zh ? "部分方案正文不可读" : "Proposal text unavailable"
    : !aggregate.readable && !currentRevision ? zh ? "方案正文不可读" : "Proposal text unavailable" : null;
  const showInlineAvailability = !projectEntry?.available;
  const availabilityId = useId();
  const diagnostics = <>
    {materialRead?.error != null && <ErrorProjection error={toAppResponseError(materialRead.error, locales[locale].unknownError)} locale={locale} />}
    {revisionSource && revisions.error != null && <ErrorProjection error={toAppResponseError(revisions.error, locales[locale].unknownError)} locale={locale} />}
    {unreadableRevisions.map(item => <p key={item.requestId} role="status">{zh ? "修订提案的精确正文不可读取，当前不能确认。" : "The exact revision proposal is unavailable and cannot be confirmed."}</p>)}
    {missingLatest && !waiting && knownVersionMissing && !preferredItem && <p role="status">{zh ? "最新方案正文不可读" : "The latest proposal text is unavailable"}</p>}
    {missingLatest && collection.map(({ record, content }, index) => !content && record.latestProposalEventId && (!waiting || !versionBehind(record)) &&
      <p key={record.planId} role="status">{zh ? `方案${index + 1}：最新方案正文不可读` : `Proposal ${index + 1}: The latest proposal text is unavailable`}</p>)}
    {collection.filter(item => !item.content && !versionBehind(item.record))
      .flatMap(({ record }) => (record.diagnostics ?? []).map((error, index) =>
        <ErrorProjection key={`${record.planId}:${index}`} error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />))}
    {(failed || missingLatest || unreadableRevisions.length > 0) && <ActionButton purpose="assist" onClick={() => { retryMaterials?.(); void revisions.refresh(); }} disabled={materialRead?.loading}>{locales[locale].retry}</ActionButton>}
  </>;
  const entryCreated = projectEntry
    ? projectEntry.complete && !materialRead?.error && (!materialRead?.loaded || aggregate.readable)
    : !latestRevision && aggregate.complete;
  const planTabs = collection.map(({ record, content }, index) => ({
    id: record.planId, disabled: !content, label: `${zh ? "方案" : "Proposal "}${index + 1}`,
  }));
  const revisionTab = latestRevision ? { id: REVISION_ITEM, disabled: !currentRevision, label: zh ? "修订" : "Revision" } : null;
  const tabs = collection.length ? (revisionTab ? [revisionTab, ...planTabs] : planTabs) : undefined;
  const pendingPlanId = selectedItem && (versionBehind(selectedItem.record) || (materialRead?.loading ?? false)) ? selectedItem.record.planId : null;
  const tabSelection = showingRevision ? (currentRevision ? REVISION_ITEM : null) : selectedContent ? selectedItem?.record.planId ?? null : null;
  const entry = <div className="definition-plan-entry">
    <SessionPlanEntryButton kind="proposal" label={zh ? "方案" : "Proposal"} title={summaryTitle} onOpen={openCurrent}
      disabled={!canOpen} complete={!!entryCreated}
      describedBy={showInlineAvailability && availability ? availabilityId : undefined} />
    {showInlineAvailability && availability && <small id={availabilityId} className="sr-only" role="status">{availability}</small>}
    {showInlineAvailability && diagnostics}
  </div>;
  const initiativeAggregate = sessionPlanEntryState(readableInitiatives);
  const initiativeError = materialRead?.error ?? projectEntry?.error;
  const retryInitiative = async () => {
    projectEntry?.retry();
    await refreshMaterials?.().catch(() => undefined);
  };
  return <DefinitionPlanContext.Provider value={{ plans: readablePlans, projectAnchors,
    openProjectAnchor: plan => {
      setOpenedInitiative(null);
      setOpened({ identity, planId: plan.planId, materialId: plan.proposalEventId,
        fromAnchor: true });
    }, open, status, revisions: revisionItems, revisionSources, openRevision, ownsRevision, revisionAnchor,
    initiativeAnchors: projectEntry?.initiativeAnchors, openInitiativePlan, captureInitiativeRedirect }}>
    {host && projectEntry?.error != null && createPortal(<div role="status"><ErrorProjection error={toAppResponseError(projectEntry.error, locales[locale].unknownError)} locale={locale} /><ActionButton purpose="assist" onClick={projectEntry.retry}>{locales[locale].retry}</ActionButton></div>, host)}
    {host && (showEntry || showInitiativeEntry) && createPortal(<>
      {showEntry && entry}
      {showInitiativeEntry && <div className="definition-plan-entry">
        <SessionPlanEntryButton kind="initiative" label={zh ? "专项" : "Initiative"} title={reopenInitiative?.title}
          complete={initiativeAggregate.complete && initiativeError == null}
          onOpen={() => {
            setOpened(null);
            setOpenedInitiative({ identity, initiativeId: reopenInitiative?.initiativeId ?? null, fixed: true });
          }} />
      </div>}
    </>, host)}
    {children}
    {activeOpened && <DefinitionPlanDialog locale={locale} onClose={() => setOpened(null)}
      destinationRef={shown?.review.destinationRef}
      pendingPlanId={pendingPlanId}
      title={summaryTitle ?? (zh ? "方案" : "Proposal")}
      refresh={projectEntry && refreshMaterials && !showingRevision ? { label: zh ? "刷新方案材料与资格" : "Refresh proposal materials and eligibility",
        onClick: () => refreshMaterials() } : undefined}
      reading={materialRead?.loading ?? false}
      plans={tabs ? {
        id: tabSelection,
        detail: showingRevision ? null : selectedItem?.record.planId ?? null,
        tabs,
        select: id => {
          if (id === REVISION_ITEM) {
            if (currentRevision) openRevision(currentRevision);
            return;
          }
          const plan = collection.find(item => item.record.planId === id)?.content;
          if (plan) choose(plan);
        },
      } : undefined}>
      {projectEntry && !failed && !shown && !shownRevision && (waiting || (!collection.length && !latestRevision && !knownVersionMissing)) && <p role="status">{waiting
        ? (zh ? "正在读取方案…" : "Reading proposals…") : (zh ? "此会话暂无方案。" : "No proposals in this conversation.")}</p>}
      {diagnostics}
      {updated && <small role="status">{zh ? "方案已更新" : "Proposal updated"}</small>}
      {shownRevision && shownRevision.payload.kind === "definitionRevision" && shownRevision.payload.arguments.proposalRevision === currentRevisionNumber && revisionRecovery}
      {shownRevision ? readOnly ? <section><p>{zh ? "子会话中的修订只供阅读。" : "Revisions in this child conversation are read only."}</p><DefinitionRevisionContent projectId={shownRevision.projectId} proposal={shownRevision.definitionProposal} locale={locale} hideTitle />{shownRevision.processed && <InteractionHistory request={shownRevision} locale={locale} showDescription={false} />}</section> : <AgentInteractionView reader={revisions} locale={locale} surface="revision" filter={item => item.requestId === shownRevision.requestId} /> : shown ? <DefinitionReview projectId={revisionSource?.projectId} review={shown.review} locale={locale} projection={shown.projection} hideStatus
        proposalEventId={shown.proposalEventId} viewIdentity={`${identity}:${selectedItem?.record.planId ?? "revision"}`} hideTitle
        currentSpecs={shown.currentSpecs} currentSpecsError={shown.currentSpecsError}
        currentContexts={shown.currentContexts} currentContextsError={shown.currentContextsError}
        actions={renderActions(shown.proposalEventId, shown.review,
          readOnly || shown.readOnly ? "readOnly" : "positioned", selectedItem ? abandonAction(selectedItem.record) : null)} />
        : null}
    </DefinitionPlanDialog>}
    {activeInitiative && <InitiativeReviewDialog projectId={revisionSource?.projectId} entries={initiativeEntries} materials={initiativeMaterials}
      entry={selectedInitiative} selection={activeInitiative} locale={locale} identity={identity}
      onSelect={initiativeId => {
        rememberDefinitionPlan(owner, initiativeSelectionKey, initiativeId);
        setOpenedInitiative({ identity, initiativeId, fixed: true });
      }}
      onClose={() => {
        if (selectedInitiative) {
          rememberDefinitionPlan(owner, initiativeSelectionKey, selectedInitiative.initiativeId);
        }
        setOpenedInitiative(null);
      }}
      onConfirm={confirmInitiative} onReadProgress={onReadInitiativeProgress}
      confirmOperations={initiativeConfirm}
      onOpenCanvas={initiativeId => {
        rememberDefinitionPlan(owner, initiativeSelectionKey, initiativeId);
        setOpenedInitiative(null);
        setCanvas({ initiativeId, open: true });
      }}
      error={initiativeError} reading={materialRead?.loading} refresh={retryInitiative} />}
    {canvas && <InitiativeWorkspace key={canvas.initiativeId}
      initial={initiativeMaterials?.initiatives.find(item => item.initiativeId === canvas.initiativeId)}
      initiativeId={canvas.initiativeId} projectId={readOnly ? undefined : revisionSource?.projectId}
      locale={locale} open={active && canvas.open} onClose={() => setCanvas({ ...canvas, open: false })}
      onOpenChange={onOpenInitiativeMember ? id => {
        setCanvas({ ...canvas, open: false });
        onOpenInitiativeMember(id);
      } : undefined} />}
  </DefinitionPlanContext.Provider>;
}
