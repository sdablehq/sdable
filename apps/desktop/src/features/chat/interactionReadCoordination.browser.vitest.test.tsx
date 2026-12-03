import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore } from "../../state/project/projectStore";
import { useAgentInteractions } from "./useAgentInteractions";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";

const scope = vi.hoisted(() => ({ project: null as unknown }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => scope.project }));
vi.mock("../../actions/readAdmission", async original => ({ ...await original<typeof import("../../actions/readAdmission")>(), ordinaryProjectionReadsPaused: () => false }));
vi.mock("./permissionAttention", () => ({ refreshPermissionAttention: async () => {}, applyPermissionAttention: () => {} }));

afterEach(async () => { await cleanup(); clearMocks(); });

test("同时挂载 Session 与 Change：各自快照按范围读取，Definition 事件以快照补齐且不建立定时读取", async () => {
  scope.project = createProjectStore("coordinate");
  let finishOld!: (value: unknown) => void;
  let sessionReads = 0, changeReads = 0;
  const request: AgentInteractionRequest = { requestId: "r", projectId: "coordinate", sessionId: "child", parentSessionId: "parent", turnId: "turn", revision: 1, presentation: "blocker", processed: false, payload: { kind: "definitionRevision", arguments: { proposalRevision: 1, proposalFingerprint: "p", submissionFingerprint: "s" } }, definitionProposal: { actionable: true, unavailableReason: null, observedChangeRevision: 4 } };
  mockIPC((command, args) => {
    if (command !== "read_session_realtime_snapshot") throw new Error(`unexpected command ${command}`);
    const scoped = args as { sessionId?: string; changeId?: string };
    if (scoped.changeId) {
      changeReads++;
      return sessionRealtimeSnapshot({ changeId: scoped.changeId, interactions: [{ ...request, definitionProposal: { ...request.definitionProposal!, actionable: false, unavailableReason: "expired", observedChangeRevision: 5 } }] });
    }
    sessionReads++;
    if (sessionReads === 1) return new Promise(resolve => { finishOld = resolve; });
    return sessionRealtimeSnapshot({ sessionId: scoped.sessionId ?? null, interactions: [request], sequence: 1 });
  }, { shouldMockEvents: true });
  function Pair() {
    const session = useAgentInteractions({ projectId: "coordinate", sessionId: "parent", locale: "zh-CN" });
    const change = useAgentInteractions({ projectId: "coordinate", changeId: "change", locale: "zh-CN" });
    return <div><span data-testid="session">{session.requests[0]?.definitionProposal?.unavailableReason}</span><span data-testid="change">{change.requests[0]?.definitionProposal?.unavailableReason}</span></div>;
  }
  const { container: host } = await render(<Pair />);
  await expect.poll(() => host.querySelector('[data-testid="change"]')?.textContent).toBe("expired");
  finishOld(sessionRealtimeSnapshot({ sessionId: "parent", interactions: [request] }));
  await expect.poll(() => sessionReads).toBe(1);
  expect(host.querySelector('[data-testid="session"]')?.textContent).toBe("expired");
  expect(changeReads).toBe(1);
  expect(sessionReads).toBe(1);
});
