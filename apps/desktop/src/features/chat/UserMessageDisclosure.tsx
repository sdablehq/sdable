import { useId, useState, type ReactNode } from "react";
import type { SessionEvent } from "../../types/session";
import { responseMetadata } from "./interactionTimeline";

function SdableMessageHeading({ title }: { title: ReactNode }) {
  return <>
    <span className="user-message-disclosure__mark" aria-hidden="true">
      <img className="sdable-brand-mark" src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" />
    </span>
    <span className="user-message-disclosure__title">{title}</span>
  </>;
}

export function SdableMessageStatic({ title }: { title: string }) {
  return <div className="user-message-disclosure user-message-disclosure--static">
    <div className="user-message-disclosure__toggle"><SdableMessageHeading title={title} /></div>
  </div>;
}

export function UserMessageDisclosure({ title, children }: { title: string; children: ReactNode }) {
  const [expanded, setExpanded] = useState(false);
  const id = useId();
  return <div className="user-message-disclosure" data-expanded={expanded}>
    <button type="button" className="user-message-disclosure__toggle" aria-expanded={expanded} aria-controls={id} onClick={() => setExpanded(value => !value)}>
      <SdableMessageHeading title={title} />
    </button>
    <div id={id} className="user-message-disclosure__body" aria-hidden={!expanded} inert={!expanded}>
      <div className="user-message-disclosure__body-inner">{children}</div>
    </div>
  </div>;
}

export function questionAnswersFromEvent(event: SessionEvent, metadata = responseMetadata(event)): { question: string; answer: string }[] | null {
  const part = event.parts[0];
  if (!part || !metadata || !("questionAnswers" in metadata)) return null;
  const pairs = metadata.questionAnswers;
  if (!Array.isArray(pairs) || pairs.length < 1 || pairs.length > 3 || !pairs.every(pair =>
    pair && typeof pair === "object" && typeof pair.question === "string" && pair.question.trim()
      && typeof pair.answer === "string" && pair.answer.trim())) return null;
  if (part.text !== pairs.map(pair => `${pair.question}\n${pair.answer}`).join("\n\n")) return null;
  return pairs.map(pair => ({ question: pair.question, answer: pair.answer }));
}

export function UserMessageQuestionAnswers({ pairs }: { pairs: { question: string; answer: string }[] }) {
  return <div className="user-message-questions">{pairs.map((pair, index) =>
    <div className="user-message-questions__pair" key={index}>
      <span className="user-message-questions__question" title={pair.question}>{pair.question}</span>
      <div className="user-message-questions__answer">{pair.answer}</div>
    </div>)}</div>;
}
