import { beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { useReducer, type ReactNode } from "react";
import { render as renderComponent } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../fixtures/tauri/browser-ipc.ts";
import { acceptPreflightFixture, changeFixture } from "../../fixtures/data/domain-data.ts";
import { EditDecisionGroup } from "../../../apps/desktop/src/components/ui/EditDecisionGroup.tsx";
import { ChangeDeletionDialog } from "../../../apps/desktop/src/features/projects/ChangeDeletionDialog.tsx";
import { AcceptBasisChangeDialog } from "../../../apps/desktop/src/features/projects/AcceptBasisChangeDialog.tsx";
import { AcceptInteractionOwner, type AcceptChangeFlow } from "../../../apps/desktop/src/features/projects/AcceptInteraction.tsx";
import { PlanConfirmationCard, definitionAdjustmentDraft } from "../../../apps/desktop/src/features/chat/PlanConfirmationCard.tsx";
import { PermissionPanel } from "../../../apps/desktop/src/features/chat/PermissionPanel.tsx";
import { WorkspaceStoreContext } from "../../../apps/desktop/src/state/workspace/useWorkspaceStore.ts";
import { createWorkspaceStore } from "../../../apps/desktop/src/state/workspace/workspaceStore.ts";
import { locales } from "../../../apps/desktop/src/i18n/locales.ts";
import type { AcceptPreparation } from "../../../apps/desktop/src/types/change.ts";
import type { AgentInteractionRequest, PermissionResponse } from "../../../apps/desktop/src/types/agentInteraction.ts";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";
import "../../../apps/desktop/src/styles/edit-decision-group.scss";

let host: HTMLDivElement | undefined;
let workspace = createWorkspaceStore();
beforeEach(() => { workspace = createWorkspaceStore(); });
beforeEach(() => () => {
  host = undefined;
});

async function render(content: ReactNode, width = 760) {
  host ??= document.body.appendChild(document.createElement("div"));
  host.style.width = `${width}px`;
  host.style.maxWidth = "100%";
  await renderComponent(<WorkspaceStoreContext.Provider value={workspace}>{content}</WorkspaceStoreContext.Provider>, { container: host });
  return host;
}
function element<T extends HTMLElement = HTMLElement>(selector: string, scope: ParentNode = host ?? document): T {
  const result = scope.querySelector<T>(selector);
  if (!result) throw new Error(`Missing rendered element: ${selector}`);
  return result;
}
function button(label: string, scope: ParentNode): HTMLButtonElement {
  const result = [...scope.querySelectorAll("button")].find(node => (node.getAttribute("aria-label") ?? node.innerText.trim()) === label);
  if (!result) throw new Error(`Missing rendered button: ${label}`);
  return result;
}
function ordered(group: HTMLElement, labels: string[]) {
  const buttons = [...group.querySelectorAll("button")];
  expect(buttons.map(node => node.getAttribute("aria-label") ?? node.innerText.trim())).toEqual(labels);
  const bounds = group.getBoundingClientRect();
  const rectangles = buttons.map(node => node.getBoundingClientRect());
  for (const [index, rect] of rectangles.entries()) {
    expect(rect.width).toBeGreaterThan(0);
    expect(rect.height).toBeGreaterThan(0);
    expect(rect.left).toBeGreaterThanOrEqual(bounds.left - 1);
    expect(rect.right).toBeLessThanOrEqual(bounds.right + 1);
    const previous = rectangles[index - 1];
    if (!previous) continue;
    if (rect.top < previous.bottom - 1 && previous.top < rect.bottom - 1) expect(rect.left).toBeGreaterThanOrEqual(previous.right - 1);
    else expect(rect.top).toBeGreaterThanOrEqual(previous.bottom - 1);
  }
  return buttons;
}
async function tabThrough(nodes: HTMLElement[]) {
  if (!nodes[0]) throw new Error("Tab path must have a starting control");
  nodes[0].focus();
  expect(document.activeElement).toBe(nodes[0]);
  for (const node of nodes.slice(1)) {
    await userEvent.tab();
    expect(document.activeElement).toBe(node);
  }
  for (const node of nodes.slice(0, -1).reverse()) {
    await userEvent.tab({ shift: true });
    expect(document.activeElement).toBe(node);
  }
}
function pending() {
  let resolve!: () => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<void>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}

test.each(["zh-CN", "en-US"] as const)("局部编辑在 %s 保持取消后保存，禁用时 Tab 和回调一致", async locale => {
  const t = locales[locale], confirm = vi.fn(), cancel = vi.fn();
  const draw = (busy = false, disabled = false) => render(<>
    <button data-before>起点</button>
    <EditDecisionGroup cancelLabel={t.cancel} confirmLabel={t.save} onCancel={cancel} onConfirm={confirm} busy={busy} confirmDisabled={disabled} />
    <button data-after>终点</button>
  </>);
  await draw();
  let controls = ordered(element(".edit-decision-group"), [t.cancel, t.save]);
  await tabThrough([element("[data-before]"), ...controls, element("[data-after]")]);
  await userEvent.click(button(t.cancel, host!));
  expect(cancel).toHaveBeenCalledTimes(1);
  expect(confirm).not.toHaveBeenCalled();
  await userEvent.click(button(t.save, host!));
  expect(confirm).toHaveBeenCalledTimes(1);

  await draw(false, true);
  controls = ordered(element(".edit-decision-group"), [t.cancel, t.save]);
  expect(button(t.save, host!).disabled).toBe(true);
  await tabThrough([element("[data-before]"), button(t.cancel, host!), element("[data-after]")]);
  await draw(true, false);
  controls = ordered(element(".edit-decision-group"), [t.cancel, t.save]);
  expect(controls.every(node => node.disabled)).toBe(true);
  await tabThrough([element("[data-before]"), element("[data-after]")]);
  expect(cancel).toHaveBeenCalledTimes(1);
  expect(confirm).toHaveBeenCalledTimes(1);
});

test("删除遇到已交付的 Change 时显示交付已保留并允许关闭", async () => {
  const t = locales["zh-CN"];
  const change = changeFixture({ projectId: "order-project", id: "delivered", stage: "Done" });
  const close = vi.fn();
  await render(<ChangeDeletionDialog state={{ change, status: "failed" }} t={t} english={false} onClose={close} onConfirm={vi.fn()} />);
  const dialog = element('[role="dialog"]', document);
  expect(dialog.textContent).toContain("验收已完成，已保留交付记录。");
  expect(dialog.textContent).not.toContain(t.retry);
  await userEvent.click(button(t.close, dialog));
  expect(close).toHaveBeenCalledOnce();
});

test("删除 modal 使用真实 portal：取消不删除，受控失败后的重试仍在关闭之后", async () => {
  const t = locales["zh-CN"];
  const change = changeFixture({ projectId: "order-project", id: "delete-target", stage: "Draft" });
  let open = true;
  let confirmations = 0;
  let status: "confirming" | "failed" | "deleted" = "confirming";
  const close = vi.fn(() => { open = false; void draw(); });
  const confirm = vi.fn(() => { status = ++confirmations === 1 ? "failed" : "deleted"; void draw(); });
  function draw() {
    return render(open && <ChangeDeletionDialog state={{ change, status, error: "受控删除失败" }} t={t} english={false} onClose={close} onConfirm={confirm} />);
  }
  await draw();
  let dialog = element('[role="dialog"]', document);
  expect(host!.contains(dialog)).toBe(false);
  expect(dialog.closest(".dialog-layer")?.parentElement).toBe(document.body);
  await tabThrough(ordered(element(".confirmation-actions", dialog), [t.cancel, t.confirmDeleteChange]));
  await userEvent.click(button(t.cancel, dialog));
  expect(close).toHaveBeenCalledTimes(1);
  expect(confirm).not.toHaveBeenCalled();
  expect(document.querySelector('[role="dialog"]')).toBeNull();

  open = true; await draw();
  await userEvent.click(button(t.confirmDeleteChange, element('[role="dialog"]', document)));
  dialog = element('[role="dialog"]', document);
  expect(dialog.textContent).toContain("受控删除失败");
  expect(button(t.close, dialog)).toBeDefined();
  await tabThrough(ordered(element(".confirmation-actions", dialog), [t.retry]));
  await userEvent.click(button(t.retry, dialog));
  expect(confirm).toHaveBeenCalledTimes(2);
  dialog = element('[role="dialog"]', document);
  expect(dialog.querySelector(".confirmation-actions")).toBeNull();
  expect(dialog.querySelectorAll('[data-status="success"] > .status-list__mark svg')).toHaveLength(6);
  expect(dialog.querySelector('[data-step-id="finish"] .sr-only')?.textContent).toBe("已完成");
  const actions = [...dialog.querySelectorAll("button")].filter(node => !node.closest(".progress-steps"));
  expect(actions).toEqual([button(t.close, dialog)]);
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(close).toHaveBeenCalledTimes(1);
  await userEvent.click(button(t.close, dialog));
  expect(close).toHaveBeenCalledTimes(2);
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

test("HTML modal 的取消、返工、检查和最终确认维持 DOM、坐标、Tab 与原 owner 回调", async () => {
  const t = locales["zh-CN"];
  const target = { projectId: "order-project", id: "accept-target", revision: 3 };
  const preflightHead = "p".repeat(40);
  const preflight = acceptPreflightFixture({ projectId: target.projectId, changeId: target.id, revision: 3,
    eligible: true, operation: "accept", acceptanceBasis: "order-basis", destinationRef: "main",
    destinationObservation: { branch: "main", head: preflightHead, refs: [], trackedChanges: [], untracked: [], conflicts: [] } });
  const preparation: AcceptPreparation = { projectId: target.projectId, changeId: target.id, revision: 3,
    acceptanceBasis: "order-basis", preparationId: "order-preparation", destinationRef: "main", destinationHead: "fixture-head", currentSpecPaths: [], conflicts: [] };
  const wire: { command: string; args: Record<string, unknown> }[] = [];
  mockIPC((command, payload) => {
    wire.push({ command, args: ipcArguments(payload) });
    if (command === "prepare_accept") return preparation;
    if (command === "discard_accept_preparation") return null;
    throw new Error(`Unexpected IPC: ${command}`);
  });
  const dispatch = vi.fn<AcceptChangeFlow["dispatch"]>(async () => {}), rework = vi.fn(), release = vi.fn();
  let publish = () => {};
  const owner = new AcceptInteractionOwner(() => ({ t, desktop: true, projectId: target.projectId, operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch, canRework: () => true, rework }), () => publish());
  function Surface() {
    const [, redraw] = useReducer(revision => revision + 1, 0);
    publish = redraw;
    return <><button data-trigger>打开确认</button>{owner.flow && <AcceptBasisChangeDialog flow={owner.flow} owner={owner} t={t} execution={null} />}</>;
  }
  function open() {
    const flow: AcceptChangeFlow = { target, preflight, preparation: null, busy: false, accepting: false,
      error: null, canCheck: true, release, dispatch };
    owner.flow = flow;
    element("[data-trigger]").focus();
    flushSync(publish);
    return element<HTMLDialogElement>("dialog", document);
  }
  await render(<Surface />);
  let dialog = open();
  await expect.poll(() => dialog.matches(":modal")).toBe(true);
  expect(dialog.parentElement).toBe(document.body);
  expect(dialog.textContent).toContain("pppppppp");
  expect(dialog.textContent).not.toContain(preflightHead);
  await tabThrough(ordered(element("footer", dialog), [t.cancel, t.reworkChange, t.acceptGitCheck]));
  await userEvent.click(button(t.cancel, dialog));
  expect(dispatch).not.toHaveBeenCalled();
  expect(rework).not.toHaveBeenCalled();
  expect(wire).toEqual([]);
  expect(document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(element("[data-trigger]"));

  dialog = open();
  await userEvent.click(button(t.reworkChange, dialog));
  expect(rework).toHaveBeenCalledTimes(1);
  expect(rework).toHaveBeenCalledWith(target);
  expect(dispatch).not.toHaveBeenCalled();
  expect(wire).toEqual([]);
  dialog = open();
  await userEvent.click(button(t.acceptGitCheck, dialog));
  await expect.poll(() => owner.flow?.preparation?.preparationId).toBe(preparation.preparationId);
  expect(dialog.textContent).toContain("fixture-");
  expect(dialog.textContent).not.toContain("fixture-head");
  expect(wire).toEqual([{ command: "prepare_accept", args: { projectId: target.projectId, changeId: target.id,
    expectedRevision: 3, expectedAcceptanceBasis: "order-basis" } }]);
  await tabThrough(ordered(element("footer", dialog), [t.cancel, t.reworkChange, t.acceptAnyway]));
  expect(dispatch).not.toHaveBeenCalled();
  await userEvent.click(button(t.acceptAnyway, dialog));
  await expect.poll(() => document.querySelector("dialog")).toBeNull();
  expect(dispatch).toHaveBeenCalledTimes(1);
  expect(dispatch).toHaveBeenCalledWith(target, preflight, preparation.preparationId);
  expect(release).toHaveBeenCalledTimes(3);
});

test("方案普通态先调整后确认，编辑态发送最后，受控失败留稿且显式重试", async () => {
  const t = locales["zh-CN"], firstAdjustment = pending();
  const identity = `order-plan:${crypto.randomUUID()}`;
  let adjustments = 0;
  const submit = vi.fn(async (_content: string, approved: boolean) => {
    if (!approved && adjustments++ === 0) await firstAdjustment.promise;
  });
  await render(<PlanConfirmationCard identity={identity} locale="zh-CN" onSubmit={submit} />);
  let panel = element(".plan-confirmation-card");
  await tabThrough(ordered(element("footer", panel), [t.planConfirmationCustomize, t.planConfirmationApprove]));
  await userEvent.click(button(t.planConfirmationApprove, panel));
  await expect.poll(() => button(t.planConfirmationApprove, panel).disabled).toBe(false);
  expect(submit).toHaveBeenNthCalledWith(1, t.planConfirmationApproveMessage, true);
  await userEvent.click(button(t.planConfirmationCustomize, panel));
  const editor = element<HTMLTextAreaElement>("textarea", panel);
  await userEvent.fill(editor, "保留这份修改意见");
  await tabThrough(ordered(element("footer", panel), [t.planConfirmationApprove, t.planConfirmationSendChanges]));
  await userEvent.click(button(t.planConfirmationSendChanges, panel));
  expect(ordered(element("footer", panel), [t.planConfirmationApprove, t.planConfirmationSendChanges]).every(node => node.disabled)).toBe(true);
  firstAdjustment.reject(new Error("受控调整提交失败"));
  await expect.poll(() => panel.querySelector(".error-projection")?.textContent).toContain("受控调整提交失败");
  await expect.poll(() => button(t.planConfirmationSendChanges, panel).disabled).toBe(false);
  expect(editor.value).toBe("保留这份修改意见");
  expect(definitionAdjustmentDraft(identity, workspace)).toBe("保留这份修改意见");
  await tabThrough(ordered(element("footer", panel), [t.planConfirmationApprove, t.planConfirmationSendChanges]));
  expect(submit).toHaveBeenCalledTimes(2);
  await userEvent.click(button(t.planConfirmationSendChanges, panel));
  await expect.poll(() => definitionAdjustmentDraft(identity, workspace)).toBeUndefined();
  expect(submit.mock.calls.slice(1)).toEqual([["保留这份修改意见", false], ["保留这份修改意见", false]]);
  panel = element(".plan-confirmation-card");
  ordered(element("footer", panel), [t.planConfirmationCustomize, t.planConfirmationApprove]);
});

test("权限等价选项保留原始顺序与范围，取消不被改为拒绝或默认授权", async () => {
  const payload: Extract<AgentInteractionRequest["payload"], { kind: "permission" }> = { kind: "permission", arguments: {
    toolCall: { toolCallId: "order-tool", title: "权限顺序测试", command: "fixture-operation" },
    options: [
      { optionId: "session-allow", name: "本会话允许", kind: "allow_always", scope: "session" },
      { optionId: "deny-once", name: "本次拒绝", kind: "reject_once", scope: "once" },
      { optionId: "allow-once", name: "本次允许", kind: "allow_once", scope: "once" },
    ],
  } };
  const original = structuredClone(payload.arguments.options);
  const response = pending();
  const respond = vi.fn(async (_response: PermissionResponse) => { await response.promise; });
  await render(<button data-before>起点</button>);
  element("[data-before]").focus();
  await render(<><button data-before>起点</button><PermissionPanel payload={payload} locale="zh-CN" onRespond={respond} /></>);
  expect(document.activeElement).toBe(element("[data-before]"));
  const group = element(".permission-options");
  const labels = original.map(option => option.name);
  await tabThrough(ordered(group, labels));
  expect(group.textContent).not.toContain('"scope"');
  expect(element<HTMLDetailsElement>("details").open).toBe(false);
  expect(element("details pre").textContent).toContain('"scope": "session"');
  expect(payload.arguments.options).toEqual(original);
  expect(respond).not.toHaveBeenCalled();
  await userEvent.click(button("本次拒绝", group));
  expect(respond).toHaveBeenNthCalledWith(1, { outcome: "selected", optionId: "deny-once" });
  expect(ordered(group, labels).every(node => node.disabled)).toBe(true);
  response.resolve();
  await expect.poll(() => button("取消请求 (Esc)", host!).disabled).toBe(false);
  await userEvent.click(button("取消请求 (Esc)", host!));
  expect(respond).toHaveBeenNthCalledWith(2, { outcome: "cancelled" });
  expect(payload.arguments.options).toEqual(original);
});
