import type { Translation } from "../../i18n/locales";
import { workSectionIcons, workSectionLabels, workSections } from "./workSections";
import "./FirstUseGuideConcepts.scss";

export function FirstUseGuideConcepts({ t }: { t: Translation }) {
  const labels = workSectionLabels(t);
  const prompts = {
    try: { question: t.firstUseGuideExploreQuestion, body: t.firstUseGuideExploreBody },
    ship: { question: t.firstUseGuideDeliverQuestion, body: t.firstUseGuideDeliverBody },
    space: { question: t.firstUseGuideSpaceQuestion, body: t.firstUseGuideSpaceBody },
  };
  return (
    <div className="guide-concepts">
      {workSections.map(key => {
        const Icon = workSectionIcons[key];
        const { question, body } = prompts[key];
        return (
          <section key={key}>
            <strong><Icon size={28} aria-hidden="true" />{labels[key]}</strong>
            <div>
              <h2>{question}</h2>
              <p>{body}</p>
            </div>
          </section>
        );
      })}
    </div>
  );
}
