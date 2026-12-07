import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { InitiativeWorkspace } from "./InitiativeWorkspace";
import type { InitiativeChangeMaterial, InitiativeCheckResult, InitiativeRecord } from "../../types/session";

const member = (id: string, dependsOn: string[] = [], stage = "Draft"): InitiativeChangeMaterial => ({
  changeId: id, title: id, description: null, stage, dependsOn, canCleanup: stage === "Draft",
});
const baseline: InitiativeRecord = {
  initiativeId: "initiative:one", title: "专项 Alpha", description: "专项目标",
  abandoned: false, ready: false, canSetPrepared: true,
  source: { initiativePlanId: "initiative:one", versionId: "version:one", fingerprint: "fp" },
  members: [member("B"), member("D", ["B"]), member("E", [], "Running")],
  versions: [], currentVersion: null, mappings: [],
};
const checkResult: InitiativeCheckResult = {
  checkId: "check:one", initiativeId: baseline.initiativeId, versionId: baseline.source.versionId,
  targetCommit: "target", destinationRef: "refs/heads/main", workflow: "spec", fingerprint: "checked",
  status: "conflict", progress: { passed: 1, conflict: 1, notExecuted: 1, total: 3, reused: 1 },
  members: [
    { memberKey: "B", basisFingerprint: "b", status: "passed", reused: true },
    { memberKey: "D", basisFingerprint: "d", status: "conflict", reused: false, diagnostics: [{ reason: "incompatible requirement" }] },
    { memberKey: "E", basisFingerprint: "e", status: "notExecuted", reused: false },
  ],
};

afterEach(clearMocks);

test("整项准备操作使用 Core 回读值并可清除全部准备标记", async () => {
  let stored = baseline;
  const prepare = vi.fn((payload: unknown) => {
    expect(payload).toMatchObject({ projectId: "p", initiativeId: baseline.initiativeId, commandId: expect.any(String) });
    stored = { ...stored, ready: (payload as { marked: boolean }).marked };
  });
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return stored;
    if (command === "set_initiative_prepared") return prepare(payload);
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  });
  await render(<InitiativeWorkspace projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open onClose={() => {}} />);
  await expect.element(page.getByRole("status").filter({ hasText: "专项未准备" })).toBeVisible();
  await userEvent.click(page.getByRole("button", { name: "全部标为已准备" }));
  await expect.element(page.getByRole("status").filter({ hasText: "专项已准备" })).toBeVisible();
  await userEvent.click(page.getByRole("button", { name: "清除全部准备标记" }));
  await expect.element(page.getByRole("status").filter({ hasText: "专项未准备" })).toBeVisible();
  expect(prepare.mock.calls.map(([payload]) => (payload as { marked: boolean }).marked)).toEqual([true, false]);
});

async function replaceEdge() {
  await userEvent.click(page.getByRole("button", { name: "移出 B" }));
  await userEvent.click(page.getByRole("button", { name: "选择 E 的输出端" }));
  await userEvent.click(page.getByRole("button", { name: "连接至 D 的输入端" }));
}

test("编辑和保存呈现直接前序，经一次保存发布，冲突时保留候选图", async () => {
  let stored = baseline;
  const save = vi.fn((payload: unknown) => {
    expect(payload).toMatchObject({ initiativeId: baseline.initiativeId, members: [
      { changeId: "D", dependsOn: ["E"] }, { changeId: "E", dependsOn: [] },
    ] });
    if (stored !== baseline) throw new Error("The initiative changed after editing began");
    stored = { ...baseline, members: [member("D", ["E"]), member("E", [], "Running")] };
    return stored;
  });
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return stored;
    if (command === "update_initiative") return save(payload);
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  });
  const view = await render(<InitiativeWorkspace projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open onClose={() => {}} />);
  await replaceEdge();
  expect(save).not.toHaveBeenCalled();
  await userEvent.click(page.getByRole("button", { name: "保存", exact: true }));
  await expect.element(page.getByText("B → E")).toBeVisible();
  await userEvent.click(page.getByRole("button", { name: "保存变更" }));
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).toBeDisabled();
  expect(save).toHaveBeenCalledTimes(1);
  expect(stored.members[0]?.dependsOn).toEqual(["E"]);

  stored = baseline;
  await view.rerender(<InitiativeWorkspace key="other" projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open onClose={() => {}} />);
  await replaceEdge();
  stored = { ...baseline, members: [member("B"), member("D"), member("E", [], "Running")] };
  await userEvent.click(page.getByRole("button", { name: "保存", exact: true }));
  await userEvent.click(page.getByRole("button", { name: "保存变更" }));
  await expect.element(page.getByText("专项已被其他操作更新", { exact: false })).toBeVisible();
  await expect.element(page.getByRole("button", { name: "断开 E → D" })).toBeVisible();
  expect(stored.members[1]?.dependsOn).toEqual([]);
});

test("检查未保存连线后关闭重开，恢复同一进度及节点结果", async () => {
  const pending = Promise.withResolvers<InitiativeCheckResult>();
  let stored: InitiativeCheckResult | null = null;
  const check = vi.fn((_payload: unknown) => pending.promise.then(result => { stored = result; return result; }));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return baseline;
    if (command === "check_initiative_canvas" && payload && typeof payload === "object" && "readOnly" in payload && payload.readOnly) return stored;
    if (command === "check_initiative_canvas") return check(payload);
    throw new Error(command);
  });
  const fixture = (open: boolean) => <InitiativeWorkspace projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open={open} onClose={() => {}} />;
  const view = await render(fixture(true));
  await userEvent.click(page.getByRole("button", { name: "选择 E 的输出端" }));
  await userEvent.click(page.getByRole("button", { name: "连接至 D 的输入端" }));
  await userEvent.click(page.getByRole("button", { name: "检查 Spec" }));
  await expect.element(page.getByText("正在检查候选依赖图")).toBeVisible();
  await view.rerender(fixture(false));
  await view.rerender(fixture(true));
  const progress = page.getByRole("dialog", { name: "专项 Spec 检查" });
  await expect.element(progress.getByText("正在检查候选依赖图")).toBeVisible();
  expect(check).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    members: [expect.anything(), { changeId: "D", dependsOn: ["B", "E"] }, expect.anything()],
  }));
  pending.resolve(checkResult);
  await expect.element(progress.getByText("已通过 / 冲突 / 未执行 1 / 1 / 1")).toBeVisible();
  await userEvent.click(progress.getByRole("button", { name: "关闭" }));
  await expect.element(page.getByText("同依据已通过", { exact: false })).toBeVisible();
  await expect.element(page.getByText("存在冲突", { exact: false })).toBeVisible();
  await expect.element(page.getByText("未执行：前序或材料阻断", { exact: false })).toBeVisible();
  await expect.element(page.getByRole("button", { name: "断开 E → D" })).toBeVisible();
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).toBeEnabled();
});

test("清理仅发送已展示候选，使用原回执标明确认期间开工的成员", async () => {
  const abandon = vi.fn(() => ({ cleanup: [
    { changeId: "B", status: "retained", reason: "Change has started" },
    { changeId: "D", status: "deleted" },
  ] }));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return baseline;
    if (command === "check_initiative_canvas") return null;
    if (command === "abandon_initiative") return abandon(payload);
    throw new Error(command);
  });
  await render(<InitiativeWorkspace projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open onClose={() => {}} />);
  await userEvent.click(page.getByRole("button", { name: "放弃专项", exact: true }));
  const confirmation = page.getByRole("dialog", { name: "放弃专项" });
  const buttons = confirmation.getByRole("button").elements().map(button => button.textContent);
  expect(buttons).toEqual(["取消", "放弃专项并删除 2 个未开工的 Change", "放弃专项"]);
  await expect.element(confirmation.getByText("B", { exact: true })).toBeVisible();
  await expect.element(confirmation.getByText("D", { exact: true })).toBeVisible();
  await userEvent.click(confirmation.getByRole("button", { name: "放弃专项并删除 2 个未开工的 Change" }));
  expect(abandon).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ cleanup: ["B", "D"] }));
  const result = page.getByRole("dialog", { name: "专项放弃结果" });
  await expect.element(result.getByText("已保留")).toBeVisible();
  await expect.element(result.getByText("已删除")).toBeVisible();
});
