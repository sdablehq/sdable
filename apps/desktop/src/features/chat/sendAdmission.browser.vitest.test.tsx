import { assert } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { locales } from "../../i18n/locales";
import { afterEach, test, vi } from "vitest";
import { createElement, type ComponentProps, type ReactNode } from "react";
import { AssistantComposer } from "./AssistantComposer";
import { PlanConfirmationCard } from "./PlanConfirmationCard";
import { AgentModelStatus } from "../../components/agent/AgentModelStatus";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { editDefinitionDraft, readDefinitionDraft } from "../../state/workspace/definitionState";
import { agentModelFixture } from "../../../../../quality/fixtures/data/domain-data";

const send = vi.hoisted(() => vi.fn());
const copyText = vi.hoisted(() => vi.fn(async (_text: string) => {}));
vi.mock("../../lib/clipboard", () => ({ copyText }));
vi.mock("@assistant-ui/react", async () => {
  const { createElement } = await import("react");
  return ({
  useAui: () => ({ composer: { send } }),
  useAuiState: (select: (state: { composer: { canSend: boolean; attachments: unknown[] } }) => unknown) => select({ composer: { canSend: true, attachments: [] } }),
  ComposerAttachmentByIndexProvider: () => null,
  ComposerPrimitive: { Attachments: () => null, Input: ({ submitMode: _submitMode, ...props }: Record<string, unknown>) => createElement("textarea", props) }, AttachmentPrimitive: {},
});
});
let owner = createWorkspaceStore();
afterEach(async () => {
  await cleanup();
  send.mockClear();
  copyText.mockClear();
  owner = createWorkspaceStore();
});
async function mount(node: ReactNode) {
  const { container } = await render(createElement(WorkspaceStoreContext.Provider, { value: owner }, node));
  return container;
}
const t = locales["zh-CN"];
function composer(initializationState: "initializing" | "failed" | "authenticationRequired" | "ready") {
  return createElement(AssistantComposer, {
    locale: "zh-CN",
    inputLabel: "输入消息", inputPlaceholder: "输入", sendLabel: "发送", stopLabel: "停止", attachmentLabel: "附件", removeAttachmentLabel: "移除",
    attachmentsEnabled: false, agentLabel: "Agent", agents: [{ id: "codex", name: "Codex" }], agent: "codex", agentBound: false,
    modelLabel: "模型", models: [agentModelFixture({ id: "model", name: "Model" })], model: "model", reasoningEffort: "", reasoningEffortLabel: "思考",
    speedLabel: "速度", standardSpeedLabel: "标准", fastSpeedLabel: "快", permissionMode: "requestApproval", permissionModes: ["requestApproval"],
    permissionModeLabel: "权限", requestApprovalLabel: "询问", approveForMeLabel: "代批", fullAccessLabel: "完整",
    disabled: false, sending: false, draftText: "保持草稿", onDraftTextChange: () => assert.fail("阻止提交不应修改草稿"),
    onAgentChange() {}, onSelectionChange() {}, onPermissionModeChange() {}, initializationState,
    modelDiscovery: { state: initializationState === "initializing" ? "loading" : initializationState, detail: null },
  } satisfies ComponentProps<typeof AssistantComposer>);
}

for (const initialization of ["initializing", "failed", "authenticationRequired", "ready"] as const) {
  test("普通点击与Enter共享初始化准入并保留未发送草稿：" + initialization, async () => {
    const container = await mount(composer(initialization));
    const button = container.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    assert.equal(button.disabled, initialization !== "ready");
    button.click();
    const input = container.querySelector("textarea")!;
    input.focus(); await userEvent.keyboard("{Enter}");
    assert.equal(send.mock.calls.length, initialization === "ready" ? 2 : 0);
    assert.equal(input.value, "保持草稿");
  });
}

test("方案准备中仍能编辑，发送修改被阻止；确认保存与Agent准入独立", async () => {
  const identity = "project:session:proposal";
  editDefinitionDraft(owner, identity, { content: "保留修改", customizing: true });
  const submit = vi.fn(async () => {});
  const container = await mount(createElement(PlanConfirmationCard, { identity, locale: "zh-CN", revisionDisabled: true, onSubmit: submit }));
  const approve = page.getByRole("button", { name: t.planConfirmationApprove, exact: true }).element() as HTMLButtonElement;
  const revise = page.getByRole("button", { name: t.planConfirmationSendChanges, exact: true }).element() as HTMLButtonElement;
  assert.equal(approve.disabled, false);
  assert.equal(revise.disabled, true);
  assert.equal(container.querySelector("textarea")!.disabled, false);
  revise.click(); assert.equal(submit.mock.calls.length, 0);
  assert.equal(readDefinitionDraft(owner, identity)?.content, "保留修改");
  await userEvent.click(approve);
  assert.equal(submit.mock.calls.length, 1);
});

test("失败的方案修改保留草稿；共享状态提供原始诊断复制与显式重试", async () => {
  const identity = "project:session:proposal";
  const source = { code: 30003, message: "probe failed", data: { errorId: "node-source", module: "node-runtime", scenario: "probe", context: { stage: "spawn" } } };
  editDefinitionDraft(owner, identity, { content: "未发送修改", customizing: true });
  await mount(createElement(PlanConfirmationCard, { identity, locale: "zh-CN", onSubmit: async () => { throw source; } }));
  await userEvent.click(page.getByRole("button", { name: t.planConfirmationSendChanges, exact: true }));
  assert.equal(readDefinitionDraft(owner, identity)?.content, "未发送修改");
  const retry = vi.fn();
  const status = await mount(createElement(AgentModelStatus, { initializationState: "failed", discovery: { state: "failed", detail: "启动失败", diagnostic: source },
    loadingLabel: "准备中", failureLabel: "初始化失败", retryLabel: "重新初始化", onRetry: retry }));
  assert.include(status.textContent, "初始化失败");
  const copy = status.querySelector<HTMLButtonElement>('button[aria-label="复制报错信息"]')!;
  assert.ok(copy); await userEvent.click(copy);
  const copied = JSON.parse(copyText.mock.calls[0]![0]);
  assert.equal(copied.code, source.code);
  assert.equal(copied.errorId, source.data.errorId);
  assert.equal(copied.module, source.data.module);
  assert.deepEqual(JSON.parse(copied.diagnosticData).context, source.data.context);
  await userEvent.click(page.getByRole("button", { name: "重新初始化", exact: true }));
  assert.equal(retry.mock.calls.length, 1);
});

test("认证需求提供重查而非错误诊断", async () => {
  const retry = vi.fn();
  const status = await mount(createElement(AgentModelStatus, { initializationState: "authenticationRequired", discovery: { state: "authenticationRequired", detail: "请登录" },
    loadingLabel: "准备中", failureLabel: "失败", authenticationLabel: "需要登录", retryLabel: "重查", onRetry: retry }));
  assert.ok(status.querySelector('[role="status"]'));
  assert.include(status.textContent, "需要登录");
  assert.equal(status.querySelector('button[aria-label="复制报错信息"]'), null);
  await userEvent.click(page.getByRole("button", { name: "重查", exact: true }));
  assert.equal(retry.mock.calls.length, 1);
});
