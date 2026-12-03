import { cleanup, renderHook } from "vitest-browser-react/pure";
import { afterEach, assert, beforeEach, expect, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { getProjectionSignal } from "../../actions/subscriptions";
import { applicationStore } from "../../state/application/applicationStore";
import type { PermissionAttention } from "../../types/agentInteraction";
import { refreshPermissionAttention, usePermissionAttentionStatus } from "./permissionAttention";

const observeAttention = (enabled = true) => renderHook(usePermissionAttentionStatus, { initialProps: enabled });
const notify = (domain: "session" | "change", resourceId: string, offset = 1) => emit("sdable-projection-invalidated", {
  revision: getProjectionSignal().revision + offset, domain, projectId: "project", resourceId,
});
beforeEach(() => {
  applicationStore.setState({ permissionAttention: { items: [], error: null } });
  localStorage.setItem("sdable.locale", "zh-CN");
});
afterEach(async () => {
  await cleanup();
  clearMocks();
});

const item: PermissionAttention = { requestId: "permission-1", projectId: "project", parentSessionId: "parent", sessionId: "child",
  turnId: "turn", title: "Read source", parentTitle: "Parent", sessionTitle: "Child" };

test.each(["success", "failure"] as const)("权限通知在读取%s结算边界到达时仍取得新待办", async outcome => {
  let resolve!: (value: PermissionAttention[]) => void, reject!: (reason: Error) => void;
  const first = new Promise<PermissionAttention[]>((yes, no) => { resolve = yes; reject = no; });
  const fresh = { ...item, requestId: "fresh" };
  const query = vi.fn().mockReturnValueOnce(first).mockResolvedValue([fresh]);
  mockIPC(command => { assert.equal(command, "get_agent_permission_attention"); return query(); }, { shouldMockEvents: true });
  applicationStore.setState({ permissionAttention: { items: [item], error: null } });
  await observeAttention();
  if (outcome === "success") resolve([item]); else reject(new Error("old attention read failed"));
  await notify("session", "child");
  await vi.waitUntil(() => applicationStore.getState().permissionAttention.items[0]?.requestId === "fresh");
  assert.deepEqual(applicationStore.getState().permissionAttention, { items: [fresh], error: null });
  assert.equal(query.mock.calls.length, 2, "A new notification must outlive the prior read's settlement");
});

test("权限提醒读取失败保留最后成功请求与原错误，重试恢复，权威空结果才清除", async () => {
  let failure = false, next = [item], reads = 0;
  mockIPC(command => {
    assert.equal(command, "get_agent_permission_attention"); reads++;
    if (failure) throw new Error("Permission attention unavailable");
    return next;
  }, { shouldMockEvents: true });
  await refreshPermissionAttention();
  const original = applicationStore.getState().permissionAttention.items;
  failure = true;
  let reported: unknown;
  await expect(refreshPermissionAttention().catch(error => { reported = error; throw error; })).rejects.toThrow();
  const failed = applicationStore.getState().permissionAttention;
  assert.equal(failed.items, original, "A read error is not an authoritative empty collection");
  assert.equal(failed.error, reported);
  assert.equal(failed.items[0]?.requestId, item.requestId, "The original navigation target remains in the published collection");
  failure = false;
  await refreshPermissionAttention();
  assert.deepEqual(applicationStore.getState().permissionAttention, { items: [item], error: null });
  next = [];
  await refreshPermissionAttention();
  assert.deepEqual(applicationStore.getState().permissionAttention, { items: [], error: null });
  assert.equal(reads, 4);
});

test("权限提醒无人挂载但读取在途时继续接收失效，结算后释放订阅", async () => {
  let resolve!: (value: PermissionAttention[]) => void;
  const first = new Promise<PermissionAttention[]>(yes => { resolve = yes; });
  const fresh = { ...item, requestId: "fresh" };
  const query = vi.fn().mockReturnValueOnce(first).mockResolvedValue([fresh]);
  mockIPC(command => { assert.equal(command, "get_agent_permission_attention"); return query(); }, { shouldMockEvents: true });
  const view = await observeAttention();
  await view.unmount();
  await notify("session", "child");
  resolve([item]);
  await vi.waitUntil(() => applicationStore.getState().permissionAttention.items[0]?.requestId === "fresh");
  assert.deepEqual(applicationStore.getState().permissionAttention, { items: [fresh], error: null });
  assert.equal(query.mock.calls.length, 2);
});

test("应用未开放业务前不读取权限提醒，开放后才读取", async () => {
  let reads = 0;
  mockIPC(command => { assert.equal(command, "get_agent_permission_attention"); reads++; return []; }, { shouldMockEvents: true });
  const view = await observeAttention(false);
  assert.equal(reads, 0, "未就绪时不得发起业务读取");
  await view.rerender(true);
  await vi.waitUntil(() => reads > 0);
  assert.ok(reads > 0);
});

test("权限提醒保留窄域过滤，并对范围未知的通知缺口重新读取", async () => {
  let reads = 0;
  mockIPC(command => { assert.equal(command, "get_agent_permission_attention"); reads++; return [item]; }, { shouldMockEvents: true });
  const view = await observeAttention();
  const loadedReads = reads;
  assert.ok(loadedReads > 0);
  await view.act(() => notify("change", "other"));
  assert.equal(reads, loadedReads);
  await notify("change", "other", 2);
  await vi.waitUntil(() => reads > loadedReads);
  assert.equal(reads, loadedReads + 1);
});
