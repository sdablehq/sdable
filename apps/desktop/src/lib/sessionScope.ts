import type { AgentSession, SessionSpace, SessionSubject } from "../types/session";

export function canExplore(session: AgentSession, projectId: string): boolean {
  return session.projectId === projectId && !session.parentSessionId && !session.subject
    && session.sessionSpace === "changes" && session.status !== "archived"
    && (session.trigger === "projectAssistant" || session.trigger === "changesNewSession");
}

export function hasBoundChange(session: AgentSession | null | undefined): boolean {
  return session?.subject?.kind === "change";
}

export function sessionChangeId(session: AgentSession): string | null {
  return session.subject?.kind === "change" ? session.subject.changeId : null;
}

export function sessionSubjectKey(subject: SessionSubject | null | undefined): string | null {
  return subject?.kind === "spec" || subject?.kind === "principle" ? subject.key : subject?.kind === "change" ? subject.changeId : null;
}

export function sameSessionSubject(left: SessionSubject | null | undefined, right: SessionSubject | null | undefined): boolean {
  if (!left || !right) return left == null && right == null;
  if (left.kind !== right.kind) return false;
  return sessionSubjectKey(left) === sessionSubjectKey(right);
}

export function sessionBelongsTo(session: AgentSession, sessionSpace: SessionSpace, subject: SessionSubject | null): boolean {
  return session.sessionSpace === sessionSpace && sameSessionSubject(session.subject, subject);
}

export function isLegacySession(session: AgentSession): boolean {
  return session.sessionSpace === null;
}
