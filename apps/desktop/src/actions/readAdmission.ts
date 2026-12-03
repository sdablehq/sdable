let exitPaused = false;
let updatePaused = false;
const listeners = new Set<() => void>();
export function ordinaryProjectionReadsPaused() { return exitPaused || updatePaused; }
function publish(previous: boolean) {
  if (previous !== ordinaryProjectionReadsPaused()) for (const listener of listeners) listener();
}
export function setProjectionExitPaused(paused: boolean) {
  const previous = ordinaryProjectionReadsPaused();
  exitPaused = paused;
  publish(previous);
}
export function setProjectionUpdatePhase(phase: string) {
  const previous = ordinaryProjectionReadsPaused();
  updatePaused = ["stopping", "installing", "installationUncertain"].includes(phase);
  publish(previous);
}
export function subscribeReadAdmission(listener: () => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
