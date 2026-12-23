import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { InitiativeWorkspace } from "./InitiativeWorkspace";
import { wouldCreateCycle } from "./InitiativeCanvas";
import type { InitiativeChangeMaterial, InitiativeCheckResult, InitiativeRecord } from "../../types/session";
import "../../styles/app.scss";

const member = (id: string, dependsOn: string[] = [], stage = "Draft"): InitiativeChangeMaterial => ({
  changeId: id, title: id, description: null, stage, dependsOn, canCleanup: stage === "Draft",
});
const baseline: InitiativeRecord = {
  initiativeId: "initiative:one", title: "专项 Alpha", description: "专项目标",
  status: "Active", ready: false, canSetPrepared: true,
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

test("拒绝自环与成环连接，允许无环分叉和汇合", () => {
  const members = [member("B"), member("D", ["B"]), member("E", ["D"])];
  expect(wouldCreateCycle(members, "B", "B")).toBe(true);
  expect(wouldCreateCycle(members, "D", "B")).toBe(true);
  expect(wouldCreateCycle(members, "E", "B")).toBe(true);
  expect(wouldCreateCycle(members, "B", "E")).toBe(false);
  expect(wouldCreateCycle(members, "B", "D")).toBe(false);
});

const fixture = (open = true, key = "one") => <InitiativeWorkspace key={key} projectId="p" initiativeId={baseline.initiativeId} locale="zh-CN" open={open} onClose={() => {}} />;

test("首次打开和重开时整图居中，检查结果刷新保留手动缩放", async () => {
  const check = Promise.withResolvers<InitiativeCheckResult>();
  mockIPC(command => {
    if (command === "read_initiative_canvas") return baseline;
    if (command === "check_initiative_canvas") return check.promise;
    throw new Error(command);
  });
  const view = await render(fixture());
  const expectCentered = () => expect.poll(() => {
    const canvas = document.querySelector(".initiative-canvas")?.getBoundingClientRect();
    const nodes = [...document.querySelectorAll(".initiative-node")].map(node => node.getBoundingClientRect());
    if (!canvas || nodes.length !== baseline.members.length) return false;
    const left = Math.min(...nodes.map(node => node.left));
    const right = Math.max(...nodes.map(node => node.right));
    const top = Math.min(...nodes.map(node => node.top));
    const bottom = Math.max(...nodes.map(node => node.bottom));
    return left >= canvas.left && right <= canvas.right && top >= canvas.top && bottom <= canvas.bottom
      && right - left > canvas.width / 2
      && Math.abs(left + right - canvas.left - canvas.right) < 3
      && Math.abs(top + bottom - canvas.top - canvas.bottom) < 3;
  }).toBe(true);

  await expectCentered();
  await view.rerender(fixture(false));
  await view.rerender(fixture());
  await expectCentered();

  const pane = document.querySelector(".react-flow__pane")!;
  const viewport = document.querySelector<HTMLElement>(".react-flow__viewport")!;
  const fitted = viewport.style.transform;
  pane.dispatchEvent(new WheelEvent("wheel", { deltaY: 120, bubbles: true, cancelable: true }));
  await expect.poll(() => viewport.style.transform).not.toBe(fitted);
  const manual = viewport.style.transform;
  check.resolve(checkResult);
  await expect.poll(() => document.querySelector('.initiative-node[data-check="passed"]')).toBeTruthy();
  expect(viewport.style.transform).toBe(manual);
});

test("窄窗长专项标题与画布内容可读，滚动后关闭键仍距两边各 12px", async () => {
  const record = { ...baseline, title: "跨阶段的专项标题".repeat(32), description: "专项说明\n".repeat(60) };
  mockIPC(command => {
    if (command === "read_initiative_canvas") return record;
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  });
  const close = vi.fn();
  const rootStyle = document.documentElement.style;
  const originalSize = rootStyle.getPropertyValue("--appearance-ui-size");
  await page.viewport(560, 360);
  try {
    rootStyle.setProperty("--appearance-ui-size", "20px");
    await render(<InitiativeWorkspace projectId="p" initiativeId={record.initiativeId} locale="zh-CN" open onClose={close} />);
    await expect.poll(() => document.querySelector(".definition-plan-dialog h2")?.textContent).toBe(record.title);
    const surface = document.querySelector<HTMLElement>(".definition-plan-dialog__surface")!;
    const scroll = surface.querySelector<HTMLElement>(".definition-plan-dialog__scroll")!;
    const header = surface.querySelector<HTMLElement>(".definition-plan-dialog__header")!;
    const button = surface.querySelector<HTMLButtonElement>(".dialog-close-button")!;
    const expectFixedClose = () => {
      const bounds = surface.getBoundingClientRect();
      const rect = button.getBoundingClientRect();
      expect(rect.top - bounds.top).toBeCloseTo(12);
      expect(bounds.right - rect.right).toBeCloseTo(12);
      expect(surface.querySelector("h2")!.getBoundingClientRect().right).toBeLessThan(rect.left);
    };
    expectFixedClose();
    expect(scroll.clientHeight).toBeGreaterThan(surface.querySelector(".initiative-workspace__actions")!.clientHeight);
    header.scrollTop = header.scrollHeight;
    expect(header.scrollTop).toBeGreaterThan(0);
    expect(header.querySelector(".prepared-control")!.getBoundingClientRect().bottom).toBeLessThanOrEqual(header.getBoundingClientRect().bottom + 1);
    scroll.scrollTop = scroll.scrollHeight;
    expect(scroll.scrollTop).toBeGreaterThan(0);
    expectFixedClose();
    await userEvent.click(button);
    expect(close).toHaveBeenCalledTimes(1);
  } finally {
    rootStyle.setProperty("--appearance-ui-size", originalSize);
    await page.viewport(1280, 800);
  }
});

test("标题行复选框批量写入准备状态并随权威汇总更新", async () => {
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
  const view = await render(fixture());
  const checkbox = page.getByRole("checkbox", { name: "准备就绪" });
  await expect.element(checkbox).not.toBeChecked();
  await userEvent.click(page.getByText("准备就绪"));
  await expect.element(checkbox).toBeChecked();
  expect(prepare.mock.calls.map(([payload]) => (payload as { marked: boolean }).marked)).toEqual([true]);

  stored = { ...stored, ready: false };
  await view.rerender(fixture(true, "cleared"));
  await expect.element(page.getByRole("checkbox", { name: "准备就绪" })).not.toBeChecked();

  stored = { ...stored, ready: true, canSetPrepared: false };
  await view.rerender(fixture(true, "disabled"));
  await expect.element(page.getByRole("checkbox", { name: "准备就绪" })).toBeChecked();
  await expect.element(page.getByRole("checkbox", { name: "准备就绪" })).toBeDisabled();
});

test("删除连线仅在保存后提交，并在还原后隐藏保存入口", async () => {
  let stored = baseline;
  const save = vi.fn((payload: unknown) => {
    expect(payload).toMatchObject({ initiativeId: baseline.initiativeId, members: [
      { changeId: "B", dependsOn: [] }, { changeId: "D", dependsOn: [] }, { changeId: "E", dependsOn: [] },
    ] });
    stored = { ...baseline, members: [member("B"), member("D"), member("E", [], "Running")] };
    return stored;
  });
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return stored;
    if (command === "update_initiative") return save(payload);
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  });
  await render(fixture());
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).not.toBeInTheDocument();
  const removeEdge = page.getByRole("button", { name: "断开 B → D" });
  await expect.element(removeEdge).toBeInTheDocument();
  const remove = removeEdge.element();
  for (let i = 0; i < 20 && document.activeElement !== remove; i++) await userEvent.tab();
  expect(document.activeElement).toBe(remove);
  await vi.waitFor(() => expect(getComputedStyle(remove.closest(".initiative-edge__toolbar")!).opacity).toBe("1"));
  const bounds = remove.getBoundingClientRect();
  const clip = remove.closest(".initiative-canvas")!.getBoundingClientRect();
  const style = getComputedStyle(remove);
  const clearance = Math.min(bounds.left - clip.left, clip.right - bounds.right, bounds.top - clip.top, clip.bottom - bounds.bottom);
  console.info("initiative focus", remove.className, bounds.width, bounds.height, style.outlineWidth, style.outlineOffset, clearance);
  expect([bounds.width, bounds.height]).toEqual([24, 24]);
  expect([style.outlineStyle, style.outlineWidth, style.outlineOffset]).toEqual(["solid", "2px", "2px"]);
  expect(clearance).toBeGreaterThanOrEqual(4);
  await userEvent.keyboard("{Enter}");
  await userEvent.click(page.getByRole("button", { name: "保存", exact: true }));
  await expect.element(page.getByText("无前序", { exact: false })).toBeVisible();
  expect(save).not.toHaveBeenCalled();
  await userEvent.click(page.getByRole("button", { name: "保存变更" }));
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).not.toBeInTheDocument();
  expect(save).toHaveBeenCalledTimes(1);
  expect(stored.members[1]?.dependsOn).toEqual([]);
});

test("检查确认只启动一次当前候选图，收起重开恢复同一进度与成员原因", async () => {
  const pending = Promise.withResolvers<InitiativeCheckResult>();
  let stored: InitiativeCheckResult | null = null;
  const check = vi.fn((_payload: unknown) => pending.promise.then(result => { stored = result; return result; }));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return baseline;
    if (command === "check_initiative_canvas" && payload && typeof payload === "object" && "readOnly" in payload && payload.readOnly) return stored;
    if (command === "check_initiative_canvas") return check(payload);
    throw new Error(command);
  });
  const view = await render(fixture());
  const removeEdge = page.getByRole("button", { name: "断开 B → D" });
  await expect.element(removeEdge).toBeInTheDocument();
  removeEdge.element().focus();
  await userEvent.keyboard("{Enter}");
  await userEvent.click(page.getByRole("button", { name: "检查 Spec" }));
  const confirmation = page.getByRole("dialog", { name: "检查当前依赖图？" });
  await expect.element(confirmation.getByText("将按当前连线检查成员的 Spec，包含尚未保存的修改。")).toBeVisible();
  await userEvent.click(confirmation.getByRole("button", { name: "取消" }));
  expect(check).not.toHaveBeenCalled();
  await userEvent.click(page.getByRole("button", { name: "检查 Spec" }));
  await userEvent.click(page.getByRole("dialog", { name: "检查当前依赖图？" }).getByRole("button", { name: "开始检查" }));
  await expect.element(page.getByText("正在检查候选依赖图")).toBeVisible();
  await view.rerender(fixture(false));
  await view.rerender(fixture(true));
  const progress = page.getByRole("dialog", { name: "专项 Spec 检查" });
  await expect.element(progress.getByText("正在检查候选依赖图")).toBeVisible();
  expect(check).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    members: [expect.anything(), { changeId: "D", dependsOn: [] }, expect.anything()],
  }));
  pending.resolve(checkResult);
  await expect.element(progress.getByText("已通过 / 冲突 / 未执行 1 / 1 / 1")).toBeVisible();
  await expect.element(progress.getByText("同依据已通过")).toBeVisible();
  await expect.element(progress.getByText("存在冲突")).toBeVisible();
  await expect.element(progress.getByText("incompatible requirement")).toBeVisible();
  await expect.element(progress.getByText("未执行：前序或材料阻断")).toBeVisible();
  await userEvent.click(progress.getByRole("button", { name: "关闭" }));
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).toBeEnabled();
});

test("清理仅发送已展示候选，使用原回执标明确认期间开工的成员", async () => {
  const abandon = vi.fn((_payload: unknown) => ({ status: "Abandoned", cleanup: [
    { changeId: "B", status: "retained", reason: "Change has started" },
    { changeId: "D", status: "deleted" },
  ] }));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return baseline;
    if (command === "check_initiative_canvas") return null;
    if (command === "abandon_initiative") return abandon(payload);
    throw new Error(command);
  });
  await render(fixture());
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

test("专项完成后详情显示终态并隐藏编辑与放弃入口", async () => {
  const done: InitiativeRecord = {
    ...baseline, status: "Done", ready: false, canSetPrepared: false,
    members: [member("B", [], "Done"), member("D", ["B"], "Done")],
  };
  mockIPC(command => {
    if (command === "read_initiative_canvas") return done;
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  });
  await render(fixture());
  await expect.element(page.getByText("专项已完成")).toBeVisible();
  await expect.element(page.getByRole("button", { name: "放弃专项", exact: true })).not.toBeInTheDocument();
  await expect.element(page.getByRole("button", { name: "保存", exact: true })).not.toBeInTheDocument();
});
