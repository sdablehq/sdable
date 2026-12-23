import { useCallback, useLayoutEffect, useRef, type ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { BrandLockup } from "../../components/ui/BrandLockup";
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
  onBack: () => void;
  onSkip: () => void;
};

export function FirstUseGuideConfig({ step, locale, setLocale, t, node, nodeReady, agent, agentReady, saving, error, onNext, onBack, onSkip }: Props) {
  const steps: FirstUseGuideStep[] = ["language", "node", "agent"];
  const currentIndex = steps.indexOf(step);
  const stepLabels: Record<FirstUseGuideStep, string> = {
    language: t.firstUseGuideStepLanguage,
    node: t.firstUseGuideStepNode,
    agent: t.firstUseGuideStepAgent,
  };
  const titles: Record<FirstUseGuideStep, string> = {
    language: t.firstUseGuideLanguageTitle,
    node: t.firstUseGuideNodeTitle,
    agent: t.firstUseGuideAgentTitle,
  };
  const nextEnabled = step === "language" || (step === "node" ? nodeReady : agentReady);
  const panelRef = useRef<HTMLElement>(null);
  const headerRef = useRef<HTMLElement>(null);
  const footerRef = useRef<HTMLElement>(null);
  const syncInset = useCallback(() => {
    const panel = panelRef.current;
    const header = headerRef.current;
    const footer = footerRef.current;
    if (!panel || !header || !footer) return;
    const inset = Math.max(header.offsetHeight, footer.offsetHeight);
    if (inset > 0) panel.style.setProperty("--first-use-guide-inset", `${inset}px`);
  }, []);
  useLayoutEffect(syncInset);
  useLayoutEffect(() => {
    const header = headerRef.current;
    const footer = footerRef.current;
    if (!header || !footer) return;
    const observer = new ResizeObserver(syncInset);
    observer.observe(header);
    observer.observe(footer);
    return () => observer.disconnect();
  }, [syncInset]);
  return <Dialog forceModal labelledBy="first-use-guide-title" className="first-use-guide-dialog">
    <div className="first-use-guide">
      <div className="first-use-guide__card">
        <aside className="first-use-guide__brand">
          <BrandLockup placement="guide" label={t.brand} />
        </aside>
        <section ref={panelRef} className="first-use-guide__panel">
          <header ref={headerRef} className="first-use-guide__header">
            <ol className="first-use-guide__steps" aria-label={t.firstUseGuideProgress(currentIndex + 1, steps.length)}>
              {steps.map((item, index) => <li key={item} className={item === step ? "is-current" : index < currentIndex ? "is-complete" : ""} aria-current={item === step ? "step" : undefined}>
                <span className="first-use-guide__step-mark" aria-hidden="true">{index < currentIndex ? "✓" : index + 1}</span>
                <span className="first-use-guide__step-label">{stepLabels[item]}</span>
                {index < steps.length - 1 && <span className="first-use-guide__step-line" aria-hidden="true" />}
              </li>)}
            </ol>
          </header>
          <div className="first-use-guide__content">
            <div key={step} className={`first-use-guide__body is-${step}`}>
              <div>
                <h1 id="first-use-guide-title">{titles[step]}</h1>
                <p className="first-use-guide__lead">{step === "language" ? t.firstUseGuideLanguageLead
                  : step === "node" ? t.firstUseGuideNodeLead : t.firstUseGuideAgentLead}</p>
              </div>
              {step === "language" && <fieldset className="first-use-guide-language">
                <legend className="sr-only">{t.language}</legend>
                <label className={`first-use-guide-language__option${locale === "zh-CN" ? " is-active" : ""}`}>
                  <input type="radio" name="first-use-guide-language" value="zh-CN" checked={locale === "zh-CN"} onChange={() => setLocale("zh-CN")} />
                  {t.languageZh}
                </label>
                <label className={`first-use-guide-language__option${locale === "en-US" ? " is-active" : ""}`}>
                  <input type="radio" name="first-use-guide-language" value="en-US" checked={locale === "en-US"} onChange={() => setLocale("en-US")} />
                  {t.languageEn}
                </label>
              </fieldset>}
              {step === "node" && <GuideNodePage {...node} t={t} />}
              {step === "agent" && <section className="first-use-guide-agent">{agent}</section>}
            </div>
          </div>
          <footer ref={footerRef} className="first-use-guide__footer">
            <div className="first-use-guide__error">
              {error != null && <>
                <div className="first-use-guide__error-scroll"><ErrorProjection error={error} fallback={t.unknownError} /></div>
                <ActionButton purpose="assist" onClick={onSkip} disabled={saving}>{t.retry}</ActionButton>
              </>}
            </div>
            <div className="first-use-guide__actions">
              {step !== "language" && <button type="button" className="first-use-guide__back" onClick={onBack} disabled={saving}>{t.firstUseGuideBack}</button>}
              <button type="button" className="first-use-guide__skip" onClick={onSkip} disabled={saving}>{t.firstUseGuideSkip}</button>
              <ActionButton purpose="advance" onClick={onNext} disabled={!nextEnabled || saving}>{step === "agent" ? t.firstUseGuideEnter : t.nextGuide}</ActionButton>
            </div>
          </footer>
        </section>
      </div>
    </div>
  </Dialog>;
}
