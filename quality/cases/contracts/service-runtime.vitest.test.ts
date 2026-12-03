import assert from "node:assert/strict";
import { test } from "vitest";
import { selectPreviewService } from "../../../apps/desktop/src/lib/attemptServices.ts";
import { createProjectStore } from "../../../apps/desktop/src/state/project/projectStore.ts";
import { publishServiceReceipt } from "../../../apps/desktop/src/state/project/serviceProjection.ts";
import type { AttemptServiceBinding } from "../../../apps/desktop/src/types/runtime.ts";

function binding(serviceId: string, preview: boolean, state: AttemptServiceBinding["state"] = "ready"): AttemptServiceBinding {
  return {
    projectId: "project-1",
    changeId: "change-1",
    attemptId: "attempt-1",
    serviceId,
    runtimeRevision: 1,
    runtimeBasisDigest: "basis-1",
    runtimeInstanceName: `runtime-${serviceId}`,
    worktreePath: "/tmp/worktree",
    state,
    endpoint: preview ? "http://127.0.0.1:3000" : null,
    observations: [],
    preview: preview ? { kind: "web", state: "ready", presentation: "embeddedWeb", endpoint: "http://127.0.0.1:3000" } : null,
  };
}

test("one Preview service is selected without a synthetic primary identity", () => {
  const backend = binding("backend", false);
  const web = binding("web", true);
  assert.equal(selectPreviewService([backend, web], "attempt-1", null)?.serviceId, "web");
});

test("multiple Preview services require an explicit service selection", () => {
  const web = binding("web", true);
  const tauri = binding("tauri", true);
  assert.equal(selectPreviewService([web, tauri], "attempt-1", null), null);
  assert.equal(selectPreviewService([web, tauri], "attempt-1", "tauri")?.serviceId, "tauri");
});

test("service updates preserve other bindings", () => {
  const web = binding("web", true);
  const tauri = binding("tauri", true, "starting");
  const scope = createProjectStore("project-1");
  publishServiceReceipt(scope, "change-1", [web, tauri]);
  publishServiceReceipt(scope, "change-1", [{ ...tauri, state: "stopped" }]);
  const next = scope.store.getState().facts.attemptServices;
  assert.equal(next.find((item) => item.serviceId === "web")?.state, "ready");
  assert.equal(next.find((item) => item.serviceId === "tauri")?.state, "stopped");
});
