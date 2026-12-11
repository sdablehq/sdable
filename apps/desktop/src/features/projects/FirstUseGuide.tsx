import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { getSetupGuidePreferences, setGlobalSetupGuideCompleted } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import type { Project } from "../../types/project";
import { AgentSettingsContent } from "../settings/AgentSettingsContent";
import { conversationIdentity } from "./conversationIdentity";
import { firstUseGuideAgentReady, firstUseGuideCreatedChangeId, firstUseGuideNodeReady, hasSavedLocalePreference } from "./firstUseGuideBasis";
import { FirstUseGuideConfig, type FirstUseGuideStep } from "./FirstUseGuideConfig";
import { GuideBubble, GuideMask, GuideToast, useAnchorRect } from "./FirstUseGuideOverlay";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import "./first-use-guide.scss";

type Phase = "loading" | "config" | "board" | "composer" | "discussion" | "farewell" | "done";
type Gate = { status: "loading" | "ready" | "error"; completed: boolean; error: unknown | null };

type Props = {
  project: Project;
  model: ProjectEntryModel;
  agentActions: ReturnType<typeof useProjectEntryAgentActions>;
  projectActions: ReturnType<typeof useProjectEntryProjectActions>;
};

export function FirstUseGuide({ project, model, agentActions, projectActions }: Props) {
  const owner = useWorkspaceOwner();
  const { desktop, locale, setLocale, t, runtime, runtimeHistorical, runtimeRefreshing, runtimeBusy, runtimeSettingsError, intentState } = model.application;
  const { settingsOpen, workspaceView, selectedChatSessionId, pendingSessionRequest, chatSurface } = model.navigation;
  const selectedSession = model.conversation.selectedChatSession;
  const [phase, setPhase] = useState<Phase>("loading");
  const [step, setStep] = useState<FirstUseGuideStep>("language");
  const [gate, setGate] = useState<Gate>({ status: "loading", completed: false, error: null });
  const [retryToken, setRetryToken] = useState(0);
  const [boundDraftId, setBoundDraftId] = useState<string | null>(null);
  const [boundSessionId, setBoundSessionId] = useState<string | null>(null);
  const [bubbleDismissed, setBubbleDismissed] = useState(false);
  const [boardHintDismissed, setBoardHintDismissed] = useState(false);
  const [farewellVisible, setFarewellVisible] = useState(false);
  const [completed, setCompleted] = useState(false);
  const [savingCompletion, setSavingCompletion] = useState(false);
  const [saveError, setSaveError] = useState<unknown | null>(null);
  const completionStarted = useRef(false);
  const localeDefaulted = useRef(false);
  const knownSessionIds = useRef<Set<string>>(new Set());

  useEffect(() => {
    if (!desktop || !project.available) {
      setGate({ status: "ready", completed: true, error: null });
      return;
    }
    let active = true;
    setGate((current) => current.status === "loading" ? current : { status: "loading", completed: false, error: null });
    getSetupGuidePreferences()
      .then((preference) => { if (active) setGate({ status: "ready", completed: preference.setupGuideCompleted, error: null }); })
      .catch((reason: unknown) => { if (active) setGate({ status: "error", completed: false, error: reason }); });
    return () => { active = false; };
  }, [desktop, project.id, retryToken]);

  useEffect(() => {
    setPhase("loading");
    setStep("language");
    setBoundDraftId(null);
    setBoundSessionId(null);
    setBubbleDismissed(false);
    setBoardHintDismissed(false);
    setFarewellVisible(false);
    setCompleted(false);
    setSaveError(null);
    completionStarted.current = false;
    localeDefaulted.current = false;
    knownSessionIds.current = new Set();
  }, [project.id]);

  useEffect(() => {
    if (gate.status !== "ready" || gate.completed || phase !== "loading") return;
    setStep("language");
    setPhase("config");
  }, [gate, phase]);

  useEffect(() => {
    if (phase !== "config" || step !== "language" || localeDefaulted.current) return;
    localeDefaulted.current = true;
    if (!hasSavedLocalePreference()) setLocale("en-US");
  }, [phase, step, setLocale]);

  useEffect(() => {
    if (phase !== "board" || !pendingSessionRequest) return;
    if (pendingSessionRequest.trigger !== "changesNewSession" || pendingSessionRequest.subject !== null
      || (pendingSessionRequest.contextChangeIds?.length ?? 0) > 0) return;
    knownSessionIds.current = new Set(model.project.agentSessions.map((session) => session.id));
    setBoundDraftId(pendingSessionRequest.instanceId);
    setBubbleDismissed(false);
    setPhase("composer");
  }, [phase, pendingSessionRequest]);

  useEffect(() => {
    if (phase !== "composer" || boundSessionId || !selectedSession || chatSurface.kind !== "established") return;
    if (knownSessionIds.current.has(selectedSession.id)) return;
    if (selectedSession.sessionSpace !== "changes" || selectedSession.subject !== null || selectedSession.trigger !== "changesNewSession") return;
    setBoundSessionId(selectedSession.id);
    setBubbleDismissed(true);
    setPhase("discussion");
  }, [phase, boundSessionId, selectedSession, chatSurface.kind]);

  useEffect(() => {
    if (phase !== "composer" && phase !== "discussion") return;
    const draftOpen = pendingSessionRequest !== null;
    const selectedId = selectedChatSessionId;
    const candidateIsNew = selectedId !== null && !knownSessionIds.current.has(selectedId);
    const candidateMatches = Boolean(selectedSession && candidateIsNew && selectedSession.id === selectedId
      && selectedSession.sessionSpace === "changes" && selectedSession.subject === null && selectedSession.trigger === "changesNewSession");
    const leaving = settingsOpen || workspaceView !== "chat"
      || (boundSessionId !== null && selectedId !== boundSessionId)
      || (boundSessionId === null && !draftOpen && !candidateIsNew)
      || (boundSessionId === null && candidateIsNew && selectedSession !== null && !candidateMatches)
      || (boundSessionId === null && draftOpen && pendingSessionRequest?.instanceId !== boundDraftId);
    if (!leaving) return;
    const timer = window.setTimeout(() => setPhase((current) => current === "composer" || current === "discussion" ? "farewell" : current), 350);
    return () => window.clearTimeout(timer);
  }, [phase, settingsOpen, workspaceView, selectedChatSessionId, boundSessionId, boundDraftId, pendingSessionRequest, chatSurface.kind, selectedSession]);

  const commitCompleted = useCallback(async () => {
    if (completionStarted.current) return;
    completionStarted.current = true;
    setSavingCompletion(true);
    setSaveError(null);
    try {
      await setGlobalSetupGuideCompleted(true);
      setCompleted(true);
      setGate((current) => ({ ...current, completed: true }));
    } catch (reason: unknown) {
      completionStarted.current = false;
      setSaveError(toAppResponseError(reason, t.unknownError));
    } finally {
      setSavingCompletion(false);
    }
  }, [t.unknownError]);

  useEffect(() => {
    if (phase !== "farewell") return;
    setFarewellVisible(true);
    void commitCompleted();
  }, [phase, commitCompleted]);

  useEffect(() => {
    if (phase !== "farewell" || !completed) return;
    const timer = window.setTimeout(() => { setFarewellVisible(false); setPhase("done"); }, 2400);
    return () => window.clearTimeout(timer);
  }, [phase, completed]);

  useEffect(() => {
    if (phase === "config" && gate.completed) setPhase("done");
  }, [gate.completed, phase]);

  const createdChangeId = useMemo(() => firstUseGuideCreatedChangeId(model.conversation.definitionPlans), [model.conversation.definitionPlans]);
  const viewingBoundDiscussion = boundSessionId !== null ? selectedChatSessionId === boundSessionId : pendingSessionRequest !== null;
  const boardStepActive = phase === "board";
  const composerStepActive = phase === "composer" && !bubbleDismissed;
  const boardHintVisible = createdChangeId !== null && viewingBoundDiscussion && !boardHintDismissed
    && (phase === "composer" || phase === "discussion" || phase === "farewell");
  const newSessionRect = useAnchorRect('[data-guide-anchor="new-session"] button', boardStepActive);
  const composerRect = useAnchorRect(".assistant-thread__input-area", composerStepActive);
  const boardRect = useAnchorRect('[data-guide-anchor="board"]', boardHintVisible);

  useEffect(() => {
    if (!boardStepActive || !newSessionRect) return;
    const button = document.querySelector<HTMLButtonElement>('[data-guide-anchor="new-session"] button');
    button?.focus({ preventScroll: true });
    const keepFocus = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      event.preventDefault();
      button?.focus({ preventScroll: true });
    };
    document.addEventListener("keydown", keepFocus, true);
    return () => document.removeEventListener("keydown", keepFocus, true);
  }, [boardStepActive, newSessionRect]);

  function insertExample() {
    const draft = pendingSessionRequest;
    if (!draft) return;
    const key = conversationIdentity(model.project.projectScope, null, draft);
    owner.editComposerDrafts(project.id, (current) => ({ ...current, [key]: t.firstUseGuideSample }));
    setBubbleDismissed(true);
    window.requestAnimationFrame(() => {
      document.querySelector<HTMLTextAreaElement>(".assistant-thread__input-area textarea")?.focus({ preventScroll: true });
    });
  }

  async function skipGuide() {
    if (savingCompletion) return;
    completionStarted.current = false;
    await commitCompleted();
  }

  function next() {
    if (step === "language") setStep("node");
    else if (step === "node") setStep("agent");
    else if (step === "agent") setPhase("board");
  }

  function back() {
    if (step === "agent") setStep("node");
    else if (step === "node") setStep("language");
  }

  if (!project.available || !desktop) return null;
  if (gate.status === "error") return createPortal(<div className="first-use-guide-notice" role="alert">
    <p>{t.firstUseGuideReadFailed}</p>
    <ErrorProjection error={gate.error} fallback={t.unknownError} compact />
    <ActionButton purpose="assist" onClick={() => setRetryToken((value) => value + 1)}>{t.retry}</ActionButton>
  </div>, document.body);
  if (gate.status === "loading" || phase === "done" || (gate.completed && phase === "loading")) return null;

  const nodeReady = firstUseGuideNodeReady(runtime);
  const agentReady = firstUseGuideAgentReady(intentState.projection);
  return <>
    {phase === "config" && <FirstUseGuideConfig
      step={step} locale={locale} setLocale={setLocale} t={t}
      node={{
        runtime, historical: runtimeHistorical, refreshing: runtimeRefreshing, busy: runtimeBusy, error: runtimeSettingsError,
        onRefresh: () => void projectActions.refreshNodeRuntime(),
        onSelect: (command) => void projectActions.changeNodeRuntime(command),
        onChoose: () => void projectActions.pickNodeRuntime(),
      }}
      nodeReady={nodeReady}
      agent={<AgentSettingsContent model={model} agentActions={agentActions} onOpenRuntimeSettings={() => setStep("node")} />}
      agentReady={agentReady}
      saving={savingCompletion}
      error={saveError}
      onNext={next}
      onBack={back}
      onSkip={() => void skipGuide()} />}
    {boardStepActive && <>
      <GuideMask rect={newSessionRect} />
      <GuideBubble rect={newSessionRect}><p>{t.firstUseGuideBoardStep}</p></GuideBubble>
    </>}
    {composerStepActive && <>
      <GuideMask rect={composerRect} padding={10} />
      <GuideBubble rect={composerRect} placement="above">
        <p>{t.firstUseGuideComposerStep}</p>
        <ActionButton purpose="advance" onClick={insertExample}>{t.firstUseGuideInsertExample}</ActionButton>
      </GuideBubble>
    </>}
    {boardHintVisible && <>
      <GuideMask rect={boardRect} />
      <GuideBubble rect={boardRect} placement="above">
        <p>{t.firstUseGuideBoardHint}</p>
        <ActionButton purpose="assist" onClick={() => setBoardHintDismissed(true)}>{t.firstUseGuideDismiss}</ActionButton>
      </GuideBubble>
    </>}
    {farewellVisible && <GuideToast>
      <p>{t.firstUseGuideFarewell}</p>
      {saveError != null && <>
        <ErrorProjection error={saveError} fallback={t.unknownError} compact />
        <ActionButton purpose="assist" disabled={savingCompletion} onClick={() => { completionStarted.current = false; void commitCompleted(); }}>{t.retry}</ActionButton>
      </>}
    </GuideToast>}
  </>;
}
