import { page } from "vitest/browser";
import { workspaceStore } from "../../../apps/desktop/src/state/workspace/workspaceStore";
import { emit } from "@tauri-apps/api/event";
import { beforeEach, vi } from "vitest";
import { applicationStore } from "../../../apps/desktop/src/state/application/applicationStore";
import {
  createProjectScopes,
  projectScopes,
} from "../../../apps/desktop/src/state/project/projectScopes";
import {
  ErrorReporter,
  errorReporter,
} from "../../../apps/desktop/src/lib/errorReporting";

const originalUrl = location.href;

beforeEach(async () => {
  await page.viewport(1280, 720);
  Object.assign(window, { emit });
  localStorage.clear();
  document.documentElement.removeAttribute("style");
  delete document.documentElement.dataset.theme;
  const reporter = new ErrorReporter();
  vi.spyOn(errorReporter, "report").mockImplementation(
    reporter.report.bind(reporter),
  );
  vi.spyOn(errorReporter, "dismiss").mockImplementation(
    reporter.dismiss.bind(reporter),
  );
  vi.spyOn(errorReporter, "subscribe").mockImplementation(
    reporter.subscribe.bind(reporter),
  );
  workspaceStore.store.setState(workspaceStore.store.getInitialState(), true);
  workspaceStore.workRoundReadings.clear();
  applicationStore.setState(applicationStore.getInitialState(), true);
  vi.spyOn(projectScopes, "scope").mockImplementation(
    createProjectScopes().scope,
  );
  return () => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    history.replaceState(null, "", originalUrl);
  };
});
