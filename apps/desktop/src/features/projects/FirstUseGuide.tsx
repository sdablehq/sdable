import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { getSetupGuidePreferences, setGlobalSetupGuideCompleted } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { canExplore } from "../../lib/sessionScope";
import type { Project } from "../../types/project";
import { AgentSettingsContent } from "../settings/AgentSettingsContent";
import { conversationIdentity } from "./conversationIdentity";
import { firstUseGuideAgentReady, firstUseGuideCreatedChangeId, firstUseGuideNodeReady, hasSavedLocalePreference, reducedMotionActive } from "./firstUseGuideBasis";
import { FirstUseGuideChat, GuideFollowUp, GuideStarter, type GuideHint } from "./FirstUseGuideChat";
import { FirstUseGuideConfig, type FirstUseGuideStep } from "./FirstUseGuideConfig";
import { WorkspaceTour } from "./FirstUseGuideOverlay";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import "./first-use-guide.scss";

type Phase =
  | { kind: "loading" | "done" | "farewell" }
  | { kind: "error"; error: unknown }
  | { kind: "config"; step: FirstUseGuideStep }
  | { kind: "tour"; previousDraftId: string | undefined }
  | { kind: "chat"; draftId: string; composerKey: string };

type Props = {
  project: Project;
  model: ProjectEntryModel;
  agentActions: ReturnType<typeof useProjectEntryAgentActions>;
  projectActions: ReturnType<typeof useProjectEntryProjectActions>;
  children: ReactNode;
};

export function FirstUseGuide({ project, model, agentActions, projectActions, children }: Props) {
  const { desktop, locale, setLocale, t, runtime, runtimeHistorical, runtimeRefreshing, runtimeBusy, runtimeSettingsError, intentState } = model.application;
  const { settingsOpen, workspaceView, pendingSessionRequest: draft, chatSurface } = model.navigation;
  const { selectedChatSession: session, definitionPlans, latestAgentTurn } = model.conversation;
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [dismissed, setDismissed] = useState<GuideHint | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<unknown>(null);
  const completionStarted = useRef(false);
  const applyLocale = useRef(setLocale);
  useEffect(() => { applyLocale.current = setLocale; }, [setLocale]);
  const enabled = desktop && project.available;
  const loading = phase.kind === "loading";

  useEffect(() => {
    if (!enabled || !loading) return;
    let active = true;
    getSetupGuidePreferences()
      .then(preference => {
        if (!active) return;
        if (preference.setupGuideCompleted) {
          setPhase({ kind: "done" });
          return;
        }
        if (!hasSavedLocalePreference()) applyLocale.current("en-US");
        setPhase({ kind: "config", step: "language" });
      })
      .catch((error: unknown) => { if (active) setPhase({ kind: "error", error }); });
    return () => { active = false; };
  }, [enabled, loading, project.id]);

  const finish = useCallback(async (farewell: boolean) => {
    if (completionStarted.current) return;
    completionStarted.current = true;
    setSaving(true);
    setSaveError(null);
    if (phase.kind !== "config") setPhase({ kind: "done" });
    try {
      await setGlobalSetupGuideCompleted(true);
      setPhase({ kind: farewell ? "farewell" : "done" });
    } catch (reason: unknown) {
      completionStarted.current = false;
      setSaveError(toAppResponseError(reason, t.unknownError));
    } finally {
      setSaving(false);
    }
  }, [phase.kind, t.unknownError]);
  const skip = useCallback(() => void finish(false), [finish]);

  const eligible = draft?.sessionSpace === "changes" && draft.trigger === "changesNewSession"
    && !draft.subject && !draft.contextChangeIds?.length;
  useEffect(() => {
    if (phase.kind !== "tour" || !eligible || draft.instanceId === phase.previousDraftId) return;
    setPhase({ kind: "chat", draftId: draft.instanceId, composerKey: conversationIdentity(model.project.projectScope, null, draft) });
  }, [phase, eligible, draft, model.project.projectScope]);

  // Only the submission of this draft can establish the guided conversation.
  // The session list is paged and cannot tell us which conversations are new.
  const submission = phase.kind === "chat"
    ? model.project.projectScope.store.getState().sessions.draftSubmissions[phase.draftId] : undefined;
  const inChat = enabled && phase.kind === "chat" && workspaceView === "chat" && !settingsOpen;
  const inDraft = inChat && draft?.instanceId === phase.draftId;
  const inSession = inChat && chatSurface.kind === "established" && submission?.session?.id === chatSurface.sessionId;
  const leaving = phase.kind === "chat" && !inDraft && !inSession;
  const sent = Boolean(submission?.session);
  useEffect(() => {
    if (!leaving) return;
    const timer = window.setTimeout(() => void finish(sent), 350);
    return () => window.clearTimeout(timer);
  }, [leaving, sent, finish]);

  useEffect(() => {
    if (phase.kind !== "farewell") return;
    const reduced = reducedMotionActive(document.documentElement.dataset.reducedMotion,
      Boolean(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches));
    const timer = window.setTimeout(() => setPhase({ kind: "done" }), reduced ? 1800 : 3200);
    return () => window.clearTimeout(timer);
  }, [phase.kind]);

  function configure(step: FirstUseGuideStep) {
    setPhase({ kind: "config", step });
  }
  function next() {
    if (phase.kind !== "config") return;
    if (phase.step === "agent") setPhase({ kind: "tour", previousDraftId: draft?.instanceId });
    else configure(phase.step === "language" ? "node" : "agent");
  }

  let hint: GuideHint | null = null;
  const change = firstUseGuideCreatedChangeId(definitionPlans, project.id);
  if (inSession && !chatSurface.subagent && session && session.id === chatSurface.sessionId && canExplore(session, project.id)) {
    if (change) hint = "board";
    else if (definitionPlans?.some(plan => !plan.abandoned && !plan.terminal && !plan.createdChange && plan.review
      && plan.currentProposalEventId && plan.currentProposalEventId === plan.latestProposalEventId)) hint = "plan";
    else if (latestAgentTurn?.sessionId === session.id && latestAgentTurn.outcome === "completed") {
      hint = "reply";
    }
  }
  const guide = (inDraft || inSession) ? {
    composerKey: phase.composerKey,
    starter: inDraft ? <GuideStarter projectId={project.id} composerKey={phase.composerKey} t={t} onSkip={skip} /> : null,
    hint: hint && hint !== dismissed && session && <GuideFollowUp t={t} sessionId={session.id} hint={hint} onDismiss={() => setDismissed(hint)} />,
  } : null;
  const readFailed = phase.kind === "error";
  return <FirstUseGuideChat.Provider value={guide}>
    {children}
    {enabled && phase.kind === "config" && <FirstUseGuideConfig
      step={phase.step} locale={locale} setLocale={setLocale} t={t}
      node={{
        runtime, historical: runtimeHistorical, refreshing: runtimeRefreshing, busy: runtimeBusy, error: runtimeSettingsError,
        onRefresh: () => void projectActions.refreshNodeRuntime(),
        onSelect: (command) => void projectActions.changeNodeRuntime(command),
        onChoose: () => void projectActions.pickNodeRuntime(),
      }}
      nodeReady={firstUseGuideNodeReady(runtime)}
      agent={<AgentSettingsContent model={model} agentActions={agentActions} projectId={project.id} onOpenRuntimeSettings={() => configure("node")} />}
      agentReady={firstUseGuideAgentReady(intentState.projection)}
      saving={saving}
      error={saveError}
      onNext={next}
      onBack={() => configure(phase.step === "agent" ? "node" : "language")}
      onSkip={skip} />}
    {enabled && phase.kind === "tour" && createPortal(<WorkspaceTour t={t} onSkip={skip} />, document.body)}
    {enabled && phase.kind === "farewell" && <div className="first-use-guide-toast" role="status">{t.firstUseGuideFarewell}</div>}
    {enabled && (readFailed || (phase.kind !== "config" && saveError != null)) && createPortal(
      <div className="first-use-guide-notice" role="alert">
        <p>{readFailed ? t.firstUseGuideReadFailed : t.firstUseGuideSaveFailed}</p>
        <ErrorProjection error={readFailed ? phase.error : saveError} fallback={t.unknownError} compact />
        <ActionButton purpose="assist" disabled={saving} onClick={readFailed ? () => setPhase({ kind: "loading" }) : skip}>{t.retry}</ActionButton>
      </div>, document.body)}
  </FirstUseGuideChat.Provider>;
}
