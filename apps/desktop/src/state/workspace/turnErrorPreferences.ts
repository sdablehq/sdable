const prefix = "sdable:turn-error-dismissed:";
const part = (value: string) => `${encodeURIComponent(value)}:`;
const projectPrefix = (projectId: string) => prefix + part(projectId);
const sessionPrefix = (projectId: string, sessionId: string) => projectPrefix(projectId) + part(sessionId);
export const turnErrorKey = (projectId: string, sessionId: string, turnId: string) => sessionPrefix(projectId, sessionId) + encodeURIComponent(turnId);

export function readTurnErrorDismissed(projectId: string, sessionId: string, turnId: string) {
  return localStorage.getItem(turnErrorKey(projectId, sessionId, turnId)) === "1";
}
export function dismissTurnError(projectId: string, sessionId: string, turnId: string) {
  localStorage.setItem(turnErrorKey(projectId, sessionId, turnId), "1");
}
export function clearTurnErrorPreferences(projectId: string, sessionId?: string) {
  const target = sessionId === undefined ? projectPrefix(projectId) : sessionPrefix(projectId, sessionId);
  const keys: string[] = [];
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key?.startsWith(target)) keys.push(key);
  }
  keys.forEach(key => localStorage.removeItem(key));
}
