import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { useLayoutEffect } from "react";
import { planRecord } from "../chat/definitionPlanTestFixtures.ts";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, renderHook } from "vitest-browser-react/pure";
import { createProjectStore } from "../../state/project/projectStore";
import { assert } from "vitest";
import { test, vi } from "vitest";
import type { AgentEventPage, DefinitionMaterialPage, DefinitionSaveCommand } from "../../types/session.ts";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data.ts";
import { useAgentHistory } from "./useAgentHistory.ts";

const hooks = vi.hoisted(() => ({
  read: (): Promise<AgentEventPage> => Promise.reject(new Error("Unconfigured history read")),
  material: (..._args: unknown[]): Promise<DefinitionMaterialPage> => Promise.reject(new Error("Unconfigured material read")),
}));
vi.mock("../../lib/desktop.ts", async original => ({
  ...await original<typeof import("../../lib/desktop.ts")>(),
  listAgentEvents: () => hooks.read(),
  readDefinitionMaterials: (...args: unknown[]) => hooks.material(...args),
  readDefinitionQualification: async (_sessionId: string, proposalEventId: string) => ({
    proposalEventId, fingerprint: "proposal:fixture", state: "eligible", reason: null, basis: "basis", diagnostics: [],
  }),
}));
test("Definition publications read durable save admission and an older material page cannot replace it", async () => {
  let sequence = 0;
  mockIPC(command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot({ sessionId: "session", epoch: "e", sequence }) : undefined, { shouldMockEvents: true });
  const materials: ((value: DefinitionMaterialPage) => void)[] = [];
  const histories: ((value: AgentEventPage) => void)[] = [];
  hooks.read = () => new Promise(resolve => histories.push(resolve));
  hooks.material = (..._args) => new Promise(resolve => materials.push(resolve));
  try {
    const session = agentSessionFixture({ id: "session", projectId: "project", adapter: "codex", status: "connected", providerSessionId: "provider", providerWorkspace: "/workspace" });
    const args = { projectScope: createProjectStore("project"), session, enabled: true, refreshKey: "initial", visibleSessionId: () => session.id, onGovernanceRead: async () => {} };
    const command: DefinitionSaveCommand = {
      commandId: "save", eventId: "human", actionExecutionId: "action", changeId: null,
      lastError: null, basis: { changeRevision: 1, workspaceHead: "head" },
      proposal: { eventId: "proposal", fingerprint: "proposal:fixture",
        review: { version: 1, locale: "en-US", description: "Original proposal", documents: { proposal: "", design: "", tasks: "", specs: [] } } },
    };
    const material = (commands: DefinitionSaveCommand[]): DefinitionMaterialPage => ({
      governanceEvents: [], governanceReadThroughSequence: null, definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })],
      definitionSaveCommands: commands, definitionSaveResults: [],
    });
    const history = (): AgentEventPage => ({
      messages: [], messageRevisions: {}, historySnapshotGeneration: 1, beforeCursor: null, hasMore: false,
      history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
      definitionSaveCommands: [], definitionSaveResults: [],
    });
    const publish = () => emit("sdable-session-realtime", { epoch: "e", sequence: ++sequence, kind: "definition",
      projectId: "project", sessionId: session.id, changeId: null, entityId: null,
      payload: { sessionRevision: sequence, changeRevision: 0, cause: "saveResult", materialRef: "save" } });
    const view = await renderHook(() => {
      const history = useAgentHistory(args);
      useLayoutEffect(history.retainMaterials, [history.retainMaterials]);
      return history;
    });
    await view.act(() => {});
    assert.equal(materials.length + histories.length, 2, "Entry reads material and history separately");
    materials.shift()!(material([])); histories.shift()!(history()); await view.act(() => {});
    await publish(); await view.act(() => {});
    assert.equal(materials.length, 1, "A Definition publication reads material once");
    const older = materials.shift()!;
    await publish(); await view.act(() => {});
    older(material([])); await view.act(() => {});
    assert.equal(materials.length, 1, "A publication during the read drains one follow-up");
    materials.shift()!(material([command])); await view.act(() => {});
    assert.deepEqual(view.result.current.definitionSaveCommands, [command]);
    assert.equal(view.result.current.definitionPlans?.[0]?.currentProposalEventId, "proposal");
  } finally {
    await cleanup();
    clearMocks();
    vi.unstubAllGlobals();
  }
});
