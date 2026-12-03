import { useEffect, useRef, useState } from "react";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { expect, test, vi } from "vitest";
import { createProjectStore } from "../../state/project/projectStore";
import { locales } from "../../i18n/locales";
import { changeRuntimeFixture, acceptPreflightFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ActionExecution } from "../../types/action";
import type { AcceptObservation } from "../../types/acceptObservation";
import { AcceptanceSummary } from "./AcceptanceSummary";
import { ActionExecutionDialog } from "../actions/ActionExecutionDialog";
import { useAcceptObservations } from "./useAcceptObservations";
import { AcceptInteractionOwner } from "./AcceptInteraction";

const mocked = vi.hoisted(() => ({ scope: null as any }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => mocked.scope }));

test("interrupted closed request releases mounted pending and reopens qualification", async () => {
  const scope = createProjectStore("project"); mocked.scope = scope;
  const target = { projectId: "project", id: "change", revision: 1 };
  const pending = { projectId: "project", changeId: "change", commandId: "request", diagnostic: null };
  const action: ActionExecution = { id: "action", sourceCommandId: "request", projectId: "project", changeId: "change", domain: "acceptance", actor: { kind: "human" }, kind: "acceptChange", title: "Accept", presentation: "dialog", status: "failed", blocker: "actionExecution.interrupted", resultSummary: { acceptCommandId: "receipt" }, startedAtMs: 1, updatedAtMs: 2, deadlineAtMs: 3, resultSourceTurnId: null, steps: [], outputs: [], recoverable: true, revision: 1 };
  const view: AcceptObservation = { requestCommandId: "request", observationRevision: 2, closingState: "closed", closingObservation: null, actionExecution: action, progress: { projectId: "project", changeId: "change", commandId: "receipt", revision: 1, failed: false, done: false, failure: null, steps: [] } };
  let hook!: ReturnType<typeof useAcceptObservations>; let interaction!: AcceptInteractionOwner; let reads = 0; let dispatches = 0;
  function Harness() {
    hook = useAcceptObservations("project", false);
    const [, rerender] = useState(0); const latest = useRef(hook); latest.current = hook;
    const ref = useRef<AcceptInteractionOwner | null>(null);
    if (!ref.current) ref.current = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "project", operations: {}, executionFor: () => null, observationPhaseFor: () => Object.keys(latest.current.pendingAcceptCommands).length ? "commandPending" : "qualification", begin: () => true, finish: () => {}, dispatch: async () => { dispatches++; } }), () => rerender(x => x + 1), async () => { reads++; return acceptPreflightFixture({ projectId: "project", changeId: "change", revision: 1, eligible: true, operation: "recover", acceptanceBasis: "basis" }); });
    interaction = ref.current;
    useEffect(() => interaction.enter(target), []);
    useEffect(() => interaction.synchronize(), [hook.pendingAcceptCommands]);
    const observed = hook.acceptObservations.find(item => item.requestCommandId === "request");
    const runtime = changeRuntimeFixture({ state: { stage: "ready", acceptance: { kind: "integrating", commandId: "request" } }, acceptExecution: null, acceptProgress: observed?.progress ?? null });
    return <div data-pending={Object.keys(hook.pendingAcceptCommands).length} data-eligible={String(interaction.decision(target).eligible)}>
      <AcceptanceSummary runtime={runtime} actions={observed?.actionExecution ? [observed.actionExecution] : []} t={locales["zh-CN"]} onViewDetails={() => {}} />
      {observed && <ActionExecutionDialog inspection={{ projectId: "project", changeId: "change", commandId: "receipt" }} executions={observed.actionExecution ? [observed.actionExecution] : []} locale="zh-CN" onOpenDiagnostics={() => {}} acceptObservations={[observed]} acceptRequestFor={() => "request"} acceptExecutionFor={() => null} renderAcceptRecovery={() => <span>明确恢复入口</span>} />}
    </div>;
  }
  const container = document.body.appendChild(document.createElement("div"));
  try {
    await renderReact(<Harness />, { container });
    await vi.waitFor(() => expect(interaction.decision(target).eligible).toBe(true));
    flushSync(() => { hook.captureAcceptRequest(pending); hook.observePendingAccept(pending); });
    expect(Object.keys(hook.pendingAcceptCommands).length).toBe(1);
    const { blocker: _blocker, ...activeAction } = action;
    flushSync(() => hook.applyAcceptObservation({ ...view, observationRevision: 3, actionExecution: { ...activeAction, status: "active" } }, "request"));

    flushSync(() => hook.applyAcceptObservation({ ...view, requestCommandId: "other" }, "request"));
    flushSync(() => hook.applyAcceptObservation(view, "request"));
    expect(Object.keys(hook.pendingAcceptCommands).length).toBe(1);
    flushSync(() => hook.applyAcceptObservation({ ...view, observationRevision: 4 }, "request"));
    await vi.waitFor(() => { expect(Object.keys(hook.pendingAcceptCommands).length).toBe(0); expect(interaction.decision(target).eligible).toBe(true); });
    expect(container.querySelector(".acceptance-summary__action")).not.toBeNull(); expect(document.body.textContent).toContain("明确恢复入口");
    expect(reads).toBeGreaterThan(1);
    expect(dispatches).toBe(0);
  } finally { await cleanupReact();  }
});
