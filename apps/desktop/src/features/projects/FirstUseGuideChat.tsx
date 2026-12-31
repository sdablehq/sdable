import { Concept } from "../../components/ui/Concept";
import { createContext, useContext, useState, type ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { TextIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { useProjectPlanEntryFact, useSessionViewIds } from "../chat/ChatWorkspace";
import { sessionExperiment, useWork } from "../exploration/work";

type ChatGuide = { composerKey: string; starter?: ReactNode; hint?: ReactNode };
export const FirstUseGuideChat = createContext<ChatGuide | null>(null);

export function useFirstUseGuideChat(composerKey: string) {
  const guide = useContext(FirstUseGuideChat);
  return guide?.composerKey === composerKey ? guide : null;
}

type GuideExample = "ask" | "try" | "plan";

type StarterProps = {
  t: Translation;
  projectId: string;
  composerKey: string;
  onSkip: () => void;
};

export function GuideStarter({ t, projectId, composerKey, onSkip }: StarterProps) {
  const [selected, select] = useState<GuideExample>("ask");
  const owner = useWorkspaceOwner();
  const hasInput = useWorkspaceValue(projectId, state => !!state.composerDrafts[composerKey]);
  const examples = [
    { id: "ask", label: t.firstUseGuideAsk, concept: "space", text: t.firstUseGuideSample, preview: t.firstUseGuideSpacePreview },
    { id: "try", label: t.firstUseGuideTry, concept: "experiment", text: t.firstUseGuideTrySample, preview: t.firstUseGuideTryPreview },
    { id: "plan", label: t.firstUseGuidePlan, concept: "change", text: t.firstUseGuidePlanSample, preview: t.firstUseGuidePlanPreview },
  ] as const;
  const example = examples.find(item => item.id === selected) ?? examples[0];
  function insert(button: HTMLButtonElement) {
    const input = button.closest(".assistant-thread")?.querySelector<HTMLTextAreaElement>(".assistant-composer textarea");
    if (!input) return;
    owner.editComposerDrafts(projectId, current => current[composerKey] ? current : { ...current, [composerKey]: example.text });
    input.focus({ preventScroll: true });
  }
  return <section className="guide-starter" aria-labelledby="guide-starter-title">
    <img src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" aria-hidden="true" />
    <h2 id="guide-starter-title">{hasInput ? t.firstUseGuideReady : t.firstUseGuideComposerStep}</h2>
    {!hasInput && <>
      <div className="guide-starter__choices" role="group" aria-labelledby="guide-starter-title">
        {examples.map(({ id, label, concept }) => (
          <button type="button" key={id} aria-pressed={selected === id} onClick={() => select(id)}>
            <Concept kind={concept} display="icon" size={17} />{label}
          </button>
        ))}
      </div>
      <div className="guide-starter__preview">
        <p aria-live="polite">{example.text}</p>
        <footer>
          <small>{example.preview}</small>
          <ActionButton type="button" purpose="advance" onClick={event => insert(event.currentTarget)}>
            {t.firstUseGuideInsertExample}
          </ActionButton>
        </footer>
      </div>
    </>}
    <button type="button" className="first-use-guide__skip" onClick={onSkip}>{t.firstUseGuideSkip}</button>
  </section>;
}

export type GuideHint = "reply" | "plan" | "board";

// The selected example ends at the composer. Only point to results the normal
// conversation can display, even if the user completely rewrote the example.
export function GuideFollowUp({ hint, sessionId, t, onDismiss }: {
  hint: GuideHint; sessionId: string; t: Translation; onDismiss: () => void;
}) {
  const work = useWork();
  const plan = useProjectPlanEntryFact();
  const hasPlanEntry = useSessionViewIds().includes("definition-plan") && (hint === "plan" || plan?.available);
  const experiment = work && sessionExperiment(work, sessionId);
  const canCompare = experiment?.workspace?.kind === "web" && work?.catalog.experiments.some(other =>
    other.id !== experiment.id && other.finished === null && other.workspace?.kind === "web"
    && (other.source === sessionId || other.workspace.source === sessionId));
  const result = hint === "board" ? "board"
    : hasPlanEntry ? "plan"
    : experiment ? "experiment"
    : work?.index.links.some(link => link.session === sessionId && work.index.spaces.some(space => space.id === link.space))
      ? "space" : null;
  if (!result) return null;
  const message = ({
    space: t.firstUseGuideSpaceHint,
    experiment: canCompare ? t.firstUseGuideCompareHint : t.firstUseGuideTryHint,
    plan: t.firstUseGuidePlanHint,
    board: t.firstUseGuideBoardHint,
  } as const)[result];
  return <div className="guide-follow-up" role="group" aria-label={t.nextGuide}>
    {result === "plan" ? <TextIcon size={18} aria-hidden="true" /> : <Concept kind={result === "board" ? "delivery" : result} size={18} display="icon" />}
    <span role="status">{message}</span>
    <ActionButton type="button" purpose="assist" onClick={onDismiss}>{t.firstUseGuideDismiss}</ActionButton>
  </div>;
}
