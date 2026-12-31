import { Concept } from "../../components/ui/Concept";
import type { Translation } from "../../i18n/locales";
import { sectionConcept, workSections } from "./workSections";
import "./FirstUseGuideConcepts.scss";

export function FirstUseGuideConcepts({ t }: { t: Translation }) {
  const prompts = {
    try: { question: t.firstUseGuideExploreQuestion, body: t.firstUseGuideExploreBody },
    ship: { question: t.firstUseGuideDeliverQuestion, body: t.firstUseGuideDeliverBody },
    space: { question: t.firstUseGuideSpaceQuestion, body: t.firstUseGuideSpaceBody },
  };
  return (
    <div className="guide-concepts">
      {workSections.map(key => {
        const { question, body } = prompts[key];
        return (
          <section key={key}>
            <strong><Concept kind={sectionConcept[key]} size={28} t={t} plural /></strong>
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
