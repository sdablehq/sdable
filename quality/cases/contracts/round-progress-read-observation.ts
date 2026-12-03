import { projectScopes } from "../../../apps/desktop/src/state/project/projectScopes";

export function observeRoundProgressReads(projectId: string, element: HTMLElement) {
  const records: Array<{ sequence: number; elapsedMs: number; boundary: string; value: unknown }> = [];
  const started = performance.now();
  const record = (boundary: string, value: unknown) => {
    records.push({ sequence: records.length + 1, elapsedMs: performance.now() - started, boundary,
      value: JSON.parse(JSON.stringify(value)) });
  };
  const scope = projectScopes.scope(projectId);
  const snapshot = () => {
    const state = scope.store.getState();
    return { navigation: state.sessions.navigation, reviewLists: state.content.reviewLists };
  };
  let previousStore = "";
  const store = () => {
    const value = snapshot();
    const next = JSON.stringify(value);
    if (next === previousStore) return;
    previousStore = next;
    record("storePublication", value);
  };
  const unsubscribe = scope.store.subscribe(store);
  store();
  let previousDom = "";
  const dom = () => {
    const value = {
      summary: element.querySelector(".chat-change-group__work-round")?.textContent ?? null,
      currentNode: element.querySelector(".live-main [aria-current='step']")?.getAttribute("aria-label") ?? null,
      codeReview: element.querySelector(".change-code-review")?.textContent ?? null,
      errors: [...element.querySelectorAll(".error-projection")].map(item => item.textContent),
    };
    const next = JSON.stringify(value);
    if (next === previousDom) return;
    previousDom = next;
    record("domConsumption", value);
  };
  const observer = new MutationObserver(dom);
  observer.observe(element, { subtree: true, childList: true, characterData: true, attributes: true });
  dom();
  return { record, records, stop() { store(); dom(); unsubscribe(); observer.disconnect(); } };
}
