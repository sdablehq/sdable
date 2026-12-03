import assert from "node:assert/strict";
import { afterEach, onTestFinished, test, vi } from "vitest";
import { setImmediate } from "node:timers/promises";
import { createProjectStore } from "../../../apps/desktop/src/state/project/projectStore";
import { readSessionTurns, retainSessionTurnRead } from "../../../apps/desktop/src/state/project/sessionState";
import { readContent, retainContent } from "../../../apps/desktop/src/state/project/contentReads";
import { createProjectionRead } from "../../../apps/desktop/src/state/projectionRead";
import { ProjectGitCollection } from "../../../apps/desktop/src/actions/projectGitCollection";
import { readServiceCatalog } from "../../../apps/desktop/src/state/project/serviceConfiguration";
import { readAttemptServiceCatalog, readPreviewRuntime, retainPreviewRuntime, invalidatePreviewRuntime } from "../../../apps/desktop/src/state/project/runtimeReads";
import { previewRuntimeIdentity } from "../../../apps/desktop/src/state/project/runtimeData";
import { setProjectionExitPaused } from "../../../apps/desktop/src/actions/readAdmission";
import * as host from "../../../apps/desktop/src/lib/desktop";
import type { AgentTurn } from "../../../apps/desktop/src/types/session";
import type { EvidenceReviewPage } from "../../../apps/desktop/src/types/evidenceReview";
import type { AttemptServiceBinding, ProjectServiceDefinition } from "../../../apps/desktop/src/types/runtime";
import type { PreviewRuntimeStatus } from "../../../apps/desktop/src/lib/desktop";
import { agentTurnFixture } from "../../fixtures/data/domain-data";

vi.mock("../../../apps/desktop/src/lib/desktop", () => ({
  listProjectServices: vi.fn(), getPreviewRuntimeStatus: vi.fn(), listAttemptServices: vi.fn(),
}));
afterEach(() => { vi.resetAllMocks(); setProjectionExitPaused(false); });
function source<T>(value: (revision: number) => T) {
  const requests: { resolve: (value: T) => void; reject: (error: unknown) => void }[] = [];
  return { requests, value, read: () => new Promise<T>((resolve, reject) => requests.push({ resolve, reject })),
    finish: (outcome: "success" | "failure", revision: number) => {
      const request = requests[revision - 1]!;
      if (outcome === "success") request.resolve(value(revision)); else request.reject(new Error(`read ${revision} failed`));
    } };
}
const binding = (revision: number): AttemptServiceBinding => ({ projectId: "P", changeId: "C", attemptId: "attempt", serviceId: "web",
  runtimeRevision: revision, runtimeBasisDigest: "basis", runtimeInstanceName: "instance", worktreePath: "workspace",
  state: "stopped", observations: [], preview: null });
const target = { changeId: "C", attemptId: "attempt", basisDigest: "basis" };
type Probe = { requests: unknown[]; finish: (outcome: "success" | "failure", revision: number) => void;
  read: () => Promise<unknown>; update: () => Promise<unknown>; observed: () => number | undefined };
const probes: Record<string, () => Probe> = {
  turns: () => {
    const scope = createProjectStore("P"), input = source<AgentTurn[]>(revision => [agentTurnFixture({
      id: "turn", sessionId: "session", eventId: "event", phase: "terminal", status: "completed", revision,
    })]);
    onTestFinished(retainSessionTurnRead(scope, "session"));
    let observed: number | undefined;
    const read = () => readSessionTurns(scope, "session", input.read).then(turns => { observed = turns[0]?.revision; });
    return { ...input, read, update: read, observed: () => observed };
  },
  content: () => {
    const scope = createProjectStore("P"), input = source<EvidenceReviewPage>(revision => ({
      revision, reviews: [], nextCursor: null, codeReview: null, reviewInProgress: false,
    }));
    onTestFinished(retainContent(scope, "reviewLists", "C"));
    return { ...input, read: () => readContent(scope, "reviewLists", "C", "1", input.read),
      update: () => readContent(scope, "reviewLists", "C", "2", input.read),
      observed: () => scope.store.getState().content.reviewLists.C?.value?.revision };
  },
  application: () => {
    const input = source(revision => revision);
    let observed: number | undefined;
    const reader = createProjectionRead(input.read, value => { observed = value; }, () => {});
    return { ...input, read: reader.refresh, update: reader.refresh, observed: () => observed };
  },
  git: () => {
    const input = source(revision => [String(revision)]);
    const reader = new ProjectGitCollection(input.read);
    onTestFinished(reader.subscribe("P", () => {}));
    return { ...input, read: () => reader.refresh("P"), update: () => { reader.invalidate("P"); return reader.refresh("P"); },
      observed: () => Number(reader.snapshot("P").value?.[0]) };
  },
  configuration: () => {
    const scope = createProjectStore("P"), input = source<ProjectServiceDefinition[]>(revision => [{ id: "web", revision, formatVersion: 1,
      name: "web", bundle: { id: "web", version: "1", digest: "digest" }, configuration: {}, dependsOnServiceIds: [], presentation: "embeddedWeb", timeoutSeconds: 20 }]);
    vi.mocked(host.listProjectServices).mockImplementation(input.read);
    return { ...input, read: () => readServiceCatalog(scope, 1), update: () => readServiceCatalog(scope, 2),
      observed: () => scope.store.getState().configuration.services.value?.[0]?.revision };
  },
  preview: () => {
    const scope = createProjectStore("P"), input = source<PreviewRuntimeStatus>(revision => ({
      services: [binding(revision)], execution: null, operating: false, hasStartTargets: true, configurationChanged: false,
      previewContext: { availability: "unknown", reason: null, diagnostic: null, services: [], projectServices: null,
        selection: { source: "frozen", basisDigest: "basis", selectedServiceIds: ["web"], effectiveServices: [] } },
    }));
    vi.mocked(host.getPreviewRuntimeStatus).mockImplementation(input.read);
    onTestFinished(retainPreviewRuntime(scope, target));
    return { ...input, read: () => readPreviewRuntime(scope, target), update: () => { invalidatePreviewRuntime(scope, target); return readPreviewRuntime(scope, target); },
      observed: () => scope.store.getState().runtime.previews[previewRuntimeIdentity(target)]?.loaded
        ? scope.store.getState().facts.attemptServices[0]?.runtimeRevision : undefined };
  },
  services: () => {
    const scope = createProjectStore("P"), input = source<AttemptServiceBinding[]>(revision => [binding(revision)]);
    vi.mocked(host.listAttemptServices).mockImplementation(input.read);
    return { ...input, read: () => readAttemptServiceCatalog(scope), update: () => readAttemptServiceCatalog(scope),
      observed: () => scope.store.getState().facts.attemptServices[0]?.runtimeRevision };
  },
};

for (const owner of Object.keys(probes)) {
  test.each(["success", "failure"] as const)(`${owner}: an update after the physical %s settles still obtains fresh facts`, async outcome => {
    const probe = probes[owner]!();
    const original = probe.read().catch(() => {});
    await vi.waitUntil(() => probe.requests.length === 1); assert.equal(probe.requests.length, 1);
    probe.finish(outcome, 1);
    let updated: Promise<unknown> | undefined;
    queueMicrotask(() => { updated = probe.update().catch(() => {}); });
    await vi.waitUntil(() => probe.requests.length === 2);
    assert.equal(probe.requests.length, 2, "A settled body cannot retain a pending handle that swallows a later update");
    probe.finish("success", 2);
    await original; await updated;
    assert.equal(probe.observed(), 2);
    assert.equal(probe.requests.length, 2);
  });
  test(`${owner}: failure alone does not authorize another physical read`, async () => {
    const probe = probes[owner]!();
    const pending = probe.read().catch(() => {});
    await vi.waitUntil(() => probe.requests.length === 1); probe.finish("failure", 1); await pending;
    await setImmediate(); await setImmediate();
    assert.equal(probe.requests.length, 1);
  });
}
