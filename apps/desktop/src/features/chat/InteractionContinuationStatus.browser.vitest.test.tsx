import { afterEach, expect, test, vi } from "vitest";
import type { ReactNode } from "react";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks } from "@tauri-apps/api/mocks";
import { mockSessionRealtimeHost } from "../../../../../quality/fixtures/tauri/session-realtime-host";
import { refreshSessionRealtime } from "../../state/project/sessionRealtime";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import type { SessionMessageQueue } from "../../lib/desktop";
import { InteractionContinuationStatus } from "./InteractionContinuationStatus";
import { AgentInteractionView } from "./AgentInteraction";
import type { InteractionReader } from "./useAgentInteractions";
import type { AgentInteractionRequest } from "../../types/agentInteraction";

const scope = vi.hoisted(() => ({ project: null as ProjectStore | null }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => scope.project }));
const orchestration = vi.hoisted(() => ({ read: vi.fn(() => ({ error: new Error("项目托管读取故障") })) }));
vi.mock("../orchestration/store", () => ({ useOrchestration: orchestration.read }));

let host: HTMLElement;
let ipc: ReturnType<typeof mockSessionRealtimeHost>;
let readFailure: Error | undefined;
afterEach(async () => {
  await cleanup();
  clearMocks();
  readFailure = undefined;
  orchestration.read.mockClear();
});
const request: AgentInteractionRequest = {
  requestId: "answer", projectId: "project", sessionId: "source", turnId: "original", revision: 1,
  processed: true, presentation: "blocker", historyText: "决定已保存",
  continuation: { commandId: "continue", turnId: "continuation", error: null },
  payload: { kind: "url", arguments: {message: "原事项\n\n说明\n\n决定", url: "https://example.com/verify"} },
};
async function mount(view: ReactNode) {
  scope.project = createProjectStore("project");
  ipc = mockSessionRealtimeHost(() => {
    if (readFailure) throw readFailure;
    return {};
  });
  host = (await render(view)).container;
}
async function update(state: SessionMessageQueue["messages"][number]["state"]) {
  await ipc.publish(scope.project!, { sessionId: "source" }, "queue", { paused: state === "suspended", error: null, messages: [
    { turnId: "other", revision: 1, state: "dispatched", input: { model: "model", reasoningEffort: null, serviceTier: null, content: "", images: [], outputLocale: "zh-CN", permissionMode: "requestApproval" } },
    { turnId: "continuation", revision: 1, state, input: { model: "model", reasoningEffort: null, serviceTier: null, content: "继续", images: [], outputLocale: "zh-CN", permissionMode: "requestApproval" } },
  ] });
}

test("已保存事项的接续按来源队列推进，托管读取故障不混入", async () => {
  const reader = { requests: [request], error: null, loaded: true, draft: () => ({}), saved: () => undefined,
    failure: () => null, busy: () => false, respond: vi.fn() } as unknown as InteractionReader;
  await mount(<AgentInteractionView reader={reader} locale="zh-CN" surface="chat" sessionId="source" />);
  expect(host!.textContent).toContain("接续状态尚未确认");
  await update("pending");
  const status = host!.querySelector(".runtime-interaction p[role=status]")!;
  expect(status.textContent).toContain("处理结果已保存；接续待派发");
  expect(getComputedStyle(status).display).not.toBe("none");
  await update("dispatching");
  expect(status.textContent).toContain("受理结果待确认");
  await update("dispatched");
  expect(status.textContent).toContain("接续已派发");
  expect(status.textContent).not.toContain("工作中");
  expect(host!.textContent).not.toContain("项目托管读取故障");
  expect(orchestration.read).not.toHaveBeenCalled();
});

test("暂停、未知和队列读取失败保留真实未确认状态", async () => {
  await mount(<InteractionContinuationStatus request={request} locale="zh-CN" />);
  await ipc.publish(scope.project!, { sessionId: "source" }, "queue", { paused: false, error: null, messages: [] });
  expect(host!.textContent).toContain("接续状态尚未确认");
  await update("suspended");
  expect(host!.textContent).toContain("接续已暂停，等待明确恢复");
  await update("uncertain");
  expect(host!.textContent).toContain("接续派发结果未知");
  readFailure = new Error("来源队列读取失败");
  await refreshSessionRealtime(scope.project!, { sessionId: "source" });
  expect(host!.textContent).toContain("处理结果已保存；接续状态尚未确认");
  expect(host!.textContent).toContain("来源队列读取失败");
  expect(host!.textContent).not.toContain("接续已派发");
});
