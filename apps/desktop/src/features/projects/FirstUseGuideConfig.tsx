import type { ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { ApplicationCommandError } from "../../lib/errors";
import type { Locale, Translation } from "../../i18n/locales";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import { GuideNodePage } from "./GuideNodePage";

export type FirstUseGuideStep = "language" | "node" | "agent";

type NodeProps = {
  runtime: OpenSpecRuntimeStatus | null;
  historical: boolean;
  refreshing: boolean;
  busy: boolean;
  error: string | ApplicationCommandError | null;
  onRefresh: () => void;
  onSelect: (command: string | null) => void;
  onChoose: () => void;
};

type Props = {
  step: FirstUseGuideStep;
  projectName: string;
  locale: Locale;
  setLocale: (locale: Locale) => void;
  t: Translation;
  node: NodeProps;
  nodeReady: boolean;
  agent: ReactNode;
  agentReady: boolean;
  saving: boolean;
  error: unknown | null;
  onNext: () => void;
  onSkip: () => void;
};

export function FirstUseGuideConfig({ step, projectName, locale, setLocale, t, node, nodeReady, agent, agentReady, saving, error, onNext, onSkip }: Props) {
  const steps: FirstUseGuideStep[] = ["language", "node", "agent"];
  const labels: Record<FirstUseGuideStep, string> = {
    language: t.firstUseGuideLanguageTitle,
    node: t.firstUseGuideNodeTitle,
    agent: t.firstUseGuideAgentTitle,
  };
  const title = labels[step];
  const nextEnabled = step === "language" || (step === "node" ? nodeReady : agentReady);
  return <Dialog forceModal labelledBy="first-use-guide-title" className="first-use-guide-dialog">
    <div className="first-use-guide">
      <div className="first-use-guide__card">
        <aside className="first-use-guide__brand">
          <img src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" aria-hidden="true" />
          <strong>{t.brand}</strong>
          <span>{projectName}</span>
        </aside>
        <section className="first-use-guide__panel">
          <header className="first-use-guide__header">
            <p className="eyebrow">{t.firstGuide}</p>
            <h1 id="first-use-guide-title">{title}</h1>
            <ol className="first-use-guide__steps" aria-label={t.firstUseGuideProgress(steps.indexOf(step) + 1, steps.length)}>
              {steps.map((item, index) => <li key={item} className={item === step ? "is-current" : index < steps.indexOf(step) ? "is-complete" : ""} aria-current={item === step ? "step" : undefined}><span aria-hidden="true">{index < steps.indexOf(step) ? "✓" : index + 1}</span>{labels[item]}</li>)}
            </ol>
          </header>
          <div className="first-use-guide__content">
            {step === "language" && <section className="first-use-guide-language">
              <p>{t.firstUseGuideLanguageLead}</p>
              <div className="first-use-guide-language__choices" role="group" aria-label={t.language}>
                <button type="button" className={locale === "zh-CN" ? "is-active" : ""} aria-pressed={locale === "zh-CN"} onClick={() => setLocale("zh-CN")}>{t.languageZh}</button>
                <button type="button" className={locale === "en-US" ? "is-active" : ""} aria-pressed={locale === "en-US"} onClick={() => setLocale("en-US")}>{t.languageEn}</button>
              </div>
            </section>}
            {step === "node" && <GuideNodePage {...node} t={t} />}
            {step === "agent" && <section className="first-use-guide-agent">
              <p className="first-use-guide__lead">{t.firstUseGuideAgentLead}</p>
              {agent}
            </section>}
          </div>
          <footer className="first-use-guide__footer">
            <div className="first-use-guide__error">
              {error != null && <><ErrorProjection error={error} fallback={t.unknownError} /><ActionButton purpose="assist" onClick={onSkip} disabled={saving}>{t.retry}</ActionButton></>}
            </div>
            <div className="first-use-guide__actions">
              {step === "agent" && <button type="button" className="first-use-guide__skip" onClick={onSkip} disabled={saving}>{t.firstUseGuideSkip}</button>}
              <ActionButton purpose="advance" onClick={onNext} disabled={!nextEnabled || saving}>{t.nextGuide}</ActionButton>
            </div>
          </footer>
        </section>
      </div>
    </div>
  </Dialog>;
}
