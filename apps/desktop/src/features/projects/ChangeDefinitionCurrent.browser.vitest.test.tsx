import "./changeWorkspace.scss";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { userEvent } from "vitest/browser";
import { useStore } from "zustand";
import { createProjectStore } from "../../state/project/projectStore";
import { usePrinciplesListRead } from "./usePrinciplesListRead";
import { ChangeDefinitionSection } from "./ChangeDefinitionSection";
import { actionExecutionFixture, changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { orchestrationCopy } from "../orchestration/orchestrationCopy";
import { useActionPresentation, beginActionRequest, clearActionPresentation, markActionUnknown, settleActionRequest } from "../actions/actionPresentation";
import type { ActionExecution } from "../../types/action";
import type { Change } from "../../types/change";
const { prepared: PREPARED_LABEL, preparedHelp: PREPARED_HELP } = orchestrationCopy["zh-CN"];


let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();


  container = undefined;
  clearMocks();
});

test("Running definition shows only authoritative content and never reads the pending revision", async () => {
  const commands: string[] = [];
  mockIPC(async command => {
    commands.push(command);
    if (command === "list_project_services" || command === "get_project_service_readiness") return [];
    if (command === "get_change_runtime_selection") return null;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const t = locales["zh-CN"];
  const change = changeFixture({
    id: "change", projectId: "definition", stage: "Running", revision: 4,
    description: "Current authoritative description",
    definitionDocuments: { proposal: "Current authoritative proposal", design: "Current design", specs: [], tasks: "Current tasks" },
    definitionFingerprint: "current-fingerprint",
    definitionRevision: { revision: 3, baseFrozenRevision: 2, approved: false,
      proposal: { description: "Proposed target", documents: { proposal: "Proposed document", design: "", specs: [], tasks: "" } } },
  });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<ChangeDefinitionSection change={change} locale="zh-CN" t={t}
    editable={false} runtimeSelectionEditable={false}
    description={{ editing: false, value: "", onChange: () => {}, actions: null }}
    target={{ editing: false, value: "main", onChange: () => {}, actions: null, defaultRef: "main", options: ["main"] }}
    principles={{ items: [], saving: false, onChange: () => {} }}
    context={{ actions: null, content: null }}
    refine={{ disabled: true, onRequest: () => {} }}
    servicesRevision={0} onServicesChanged={() => {}} />, { container: container! });

  await vi.waitFor(() => expect(container!.textContent).toContain("Current authoritative description"));
  expect(container!.textContent).toContain("Current authoritative proposal");
  expect(container!.querySelector(".draft-section-title-group")?.textContent).toContain("描述");
  expect(container!.querySelector(".change-plan-flow__action")?.textContent).toBe("调整方案");
  expect(container!.textContent).not.toContain("Proposed target");
  expect(container!.textContent).not.toContain("确认采纳");
  expect(container!.querySelector('[aria-label="编辑描述"]')).not.toBeNull();
  expect(container!.querySelector(".prepared-control")).toBeNull();
  expect(container!.querySelector('input[type="checkbox"]')).toBeNull();
  expect(commands).not.toContain("get_change_interactions");
  expect(commands).not.toContain("get_agent_interaction");
});

test("Draft plan tab keeps the prepared marker beside the description title and explains it on focus and hover", async () => {
  const projectId = crypto.randomUUID();
  let failSave = true;
  mockIPC(async command => {
    if (command === "get_managed_card_markers") return {
      prepared: [{ changeId: "change", marked: true, revision: 1 }], merged: [],
    };
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "set_change_prepared") {
      if (failSave) throw new Error("Could not save prepared marker");
      return { changeId: "change", marked: false, revision: 2 };
    }
    if (command === "list_project_services" || command === "get_project_service_readiness") return [];
    if (command === "get_change_runtime_selection") return null;
    if (command === "get_change_git_graph") throw new Error("git graph unavailable");
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const t = locales["zh-CN"];
  const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 1, description: "Draft description" });
  container = document.body.appendChild(document.createElement("div"));
  container.className = "change-detail-panels";

  await renderReact(<ChangeDefinitionSection change={change} locale="zh-CN" t={t}
    editable runtimeSelectionEditable={false}
    description={{ editing: false, value: "", onChange: () => {}, actions: <button type="button" aria-label={t.edit}>✎</button> }}
    target={{ editing: false, value: "main", onChange: () => {}, actions: null, defaultRef: "main", options: ["main"] }}
    principles={{ items: [], saving: false, onChange: () => {} }}
    context={{ actions: null, content: null }}
    refine={{ disabled: true, onRequest: () => {} }}
    servicesRevision={0} onServicesChanged={() => {}} />, { container: container! });

  const prepared = container.querySelector<HTMLElement>(".prepared-control--detail")!;
  const checkbox = prepared.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
  await expect.poll(() => checkbox.disabled).toBe(false);
  expect(checkbox.checked).toBe(true);
  expect(prepared.querySelector(".prepared-control__text")!.textContent).toBe(PREPARED_LABEL);
  const heading = container.querySelector<HTMLElement>(".draft-plan-heading")!;
  const title = heading.querySelector<HTMLElement>(".draft-section-title-group")!;
  const trigger = heading.querySelector<HTMLElement>(".tooltip-icon")!;
  const expectSameRow = () => {
    const titleRect = title.getBoundingClientRect();
    const helpRect = trigger.getBoundingClientRect();
    const controlRect = prepared.getBoundingClientRect();
    expect(Math.abs(titleRect.top + titleRect.height / 2 - controlRect.top - controlRect.height / 2)).toBeLessThanOrEqual(1);
    expect(titleRect.right).toBeLessThan(controlRect.left);
    expect([helpRect.width, helpRect.height]).toEqual([24, 24]);
    expect(Math.abs(helpRect.top + helpRect.height / 2 - controlRect.top - controlRect.height / 2)).toBeLessThanOrEqual(1);
    expect(helpRect.left - controlRect.right).toBe(8);
    expect(Math.abs(helpRect.right - heading.getBoundingClientRect().right)).toBeLessThanOrEqual(1);
  };
  expectSameRow();
  container.style.width = "240px";
  expectSameRow();

  checkbox.click();
  const error = () => container!.querySelector<HTMLElement>(".prepared-control__error");
  await expect.poll(() => error()?.textContent).toContain("Could not save prepared marker");
  expect(error()!.getBoundingClientRect().top).toBeGreaterThanOrEqual(prepared.getBoundingClientRect().bottom);
  expectSameRow();
  expect(checkbox.checked).toBe(true);
  failSave = false;
  checkbox.click();
  await expect.poll(() => checkbox.checked).toBe(false);
  expect(error()).toBeNull();

  trigger.focus();
  await expect.poll(() => document.querySelector('[role="tooltip"]')?.textContent).toBe(PREPARED_HELP);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector('[role="tooltip"]')).toBeNull();
  await userEvent.hover(trigger);
  await expect.poll(() => document.querySelector('[role="tooltip"]')?.textContent).toBe(PREPARED_HELP);
  await userEvent.unhover(trigger);
});


function renderDraft(change: Change, operations: ActionExecution[] = []) {
  const t = locales["zh-CN"];
  function Surface() {
    const presentation = useActionPresentation();
    return <>
      <output data-testid="presentation">{presentation?.commandId ?? ""}</output>
      <ChangeDefinitionSection change={change} locale="zh-CN" t={t} editable runtimeSelectionEditable={false}
        description={{ editing: false, value: "", onChange: () => {}, actions: null }}
        target={{ editing: false, value: "main", onChange: () => {}, actions: null, defaultRef: "main", options: ["main"] }}
        principles={{ items: [], saving: false, onChange: () => {} }}
        context={{ actions: null, content: null }}
        refine={{ disabled: true, onRequest: () => {} }}
        servicesRevision={0} onServicesChanged={() => {}} operations={operations} />;
    </>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.className = "change-detail-panels";
  return renderReact(<Surface />, { container: container! });
}

function mockDraftSectionReads() {
  mockIPC(async command => {
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_project_services" || command === "get_project_service_readiness") return [];
    if (command === "get_change_runtime_selection") return null;
    if (command === "get_change_git_graph") return { refName: "main", observationCommit: "a".repeat(40), currentCommit: "a".repeat(40), dirty: false, observationReachable: true, commitsAhead: 0, truncated: false, commits: [{ commit: "a".repeat(40), summary: "fixture", current: true, observed: true }] };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
}

test("无方案的新 Draft 只在确知缺文档时提示生成，并说明保存有效方案后才能启动", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 2, description: "Draft description" });
  await renderDraft(change);
  await vi.waitFor(() => expect(container!.textContent).toContain("尚无完整方案"));
  expect(container!.textContent).toContain("可以基于当前目标分支生成方案。");
  expect(container!.textContent).toContain("保存有效方案后才能启动。");
});

test("明确被拒绝的方案展示原问题并提供修订入口", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 2, description: "Draft description" });
  const execution = actionExecutionFixture({
    id: "rejected-action", projectId, changeId: "change", kind: "defineChange", status: "failed", sourceCommandId: "rejected-command", startedAtMs: 5,
    steps: [{ key: "validate", status: "failed", diagnostic: { code: 40007, data: { errorId: "rejected" }, message: "方案校验失败" }, detail: "### Requirement: 缺失场景" }],
  });
  await renderDraft(change, [execution]);
  await vi.waitFor(() => expect(container!.textContent).toContain("方案未通过校验，请调整后重新保存。"));
  expect(container!.textContent).toContain("方案校验失败");
  expect(container!.querySelector(".change-plan-flow__action")?.textContent).toBe("生成方案");
});

test("保存未完成时保留原操作入口，结果未知先回读", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 2, description: "Draft description" });
  const execution = actionExecutionFixture({
    id: "active-action", projectId, changeId: "change", kind: "defineChange", status: "active", sourceCommandId: "save-command", startedAtMs: 5,
    steps: [{ key: "validate", status: "active" }],
  });
  await renderDraft(change, [execution]);
  await vi.waitFor(() => expect(container!.textContent).toContain("方案保存未完成，可查看原操作。"));
  const open = container!.querySelector<HTMLButtonElement>(".draft-plan-status button")!;
  expect(open.textContent).toBe("查看原操作");
  await userEvent.click(open);
  await expect.poll(() => document.querySelector<HTMLElement>('[data-testid="presentation"]')?.textContent).toBe("save-command");
});

test("重开时只有旧 NeedsInput 拒绝且已有当前方案，仍正常阅读当前方案", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({
    id: "change", projectId, stage: "Draft", revision: 3, description: "Draft description",
    definitionFingerprint: "current-definition",
    definitionDocuments: { proposal: "current proposal", design: "current design", specs: [], tasks: "current tasks" },
  });
  const olderRejection = actionExecutionFixture({
    id: "older-rejection", projectId, changeId: "change", kind: "defineChange", status: "needsInput", sourceCommandId: "older-command", startedAtMs: 1,
    steps: [{ key: "validate", status: "failed", diagnostic: { code: 40007, data: { errorId: "old" }, message: "旧校验失败" }, detail: "旧问题" }],
  });
  await renderDraft(change, [olderRejection]);
  await vi.waitFor(() => expect(container!.textContent).toContain("current proposal"));
  expect(container!.textContent).not.toContain("方案未通过校验");
  expect(container!.textContent).not.toContain("旧校验失败");
});

test("没有当前方案时，旧 NeedsInput 拒绝仍展示原问题", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 2, description: "Draft description" });
  const rejection = actionExecutionFixture({
    id: "rejection", projectId, changeId: "change", kind: "defineChange", status: "needsInput", sourceCommandId: "rejected-command", startedAtMs: 1,
    steps: [{ key: "validate", status: "failed", diagnostic: { code: 40007, data: { errorId: "rejected" }, message: "方案校验失败" }, detail: "旧问题" }],
  });
  await renderDraft(change, [rejection]);
  await vi.waitFor(() => expect(container!.textContent).toContain("方案未通过校验，请调整后重新保存。"));
  expect(container!.textContent).toContain("方案校验失败");
});

test("输入变化后旧 NeedsInput 不再覆盖 outdated 提示", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({
    id: "change", projectId, stage: "Draft", revision: 4, description: "Changed draft description",
    definitionFingerprint: null,
    definitionDocuments: { proposal: "old proposal", design: "old design", specs: [], tasks: "old tasks" },
  });
  const oldRejection = actionExecutionFixture({
    id: "old-rejection", projectId, changeId: "change", kind: "defineChange", status: "needsInput", sourceCommandId: "old-command", startedAtMs: 1,
    steps: [{ key: "validate", status: "failed", diagnostic: { code: 40007, data: { errorId: "old" }, message: "旧校验失败" }, detail: "旧问题" }],
  });
  await renderDraft(change, [oldRejection]);
  await vi.waitFor(() => expect(container!.textContent).toContain("这份方案与当前输入不一致，请调整方案。"));
  expect(container!.textContent).toContain("保存有效方案后才能启动。");
  expect(container!.textContent).not.toContain("方案未通过校验");
  expect(container!.textContent).not.toContain("旧校验失败");
});

test("输入变化后仍有进行中的保存时显示保存未完成而不是 outdated", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({
    id: "change", projectId, stage: "Draft", revision: 4, description: "Changed draft description",
    definitionFingerprint: null,
    definitionDocuments: { proposal: "old proposal", design: "old design", specs: [], tasks: "old tasks" },
  });
  const active = actionExecutionFixture({
    id: "active-save", projectId, changeId: "change", kind: "defineChange", status: "active", sourceCommandId: "active-command", startedAtMs: 5,
    steps: [{ key: "validate", status: "active" }],
  });
  await renderDraft(change, [active]);
  await vi.waitFor(() => expect(container!.textContent).toContain("方案保存未完成，可查看原操作。"));
  expect(container!.textContent).not.toContain("这份方案与当前输入不一致");
  expect(container!.querySelector(".draft-plan-status button")?.textContent).toBe("查看原操作");
});

test("输入变化后结果未知的保存保留回读入口", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const scope = createProjectStore(projectId);
  beginActionRequest(scope, { projectId, changeId: "change", commandId: "unknown-save",
    definition: { kind: "save", sessionId: "", busy: false, readOnOpen: true } });
  markActionUnknown(projectId, "unknown-save");
  try {
    const change = changeFixture({
      id: "change", projectId, stage: "Draft", revision: 4, description: "Changed draft description",
      definitionFingerprint: null,
      definitionDocuments: { proposal: "old proposal", design: "old design", specs: [], tasks: "old tasks" },
    });
    await renderDraft(change);
    await vi.waitFor(() => expect(container!.textContent).toContain("方案保存未完成，可查看原操作。"));
    expect(container!.textContent).not.toContain("这份方案与当前输入不一致");
    expect(container!.querySelector(".draft-plan-status button")?.textContent).toBe("查看原操作");
  } finally {
    settleActionRequest(projectId, "unknown-save");
    clearActionPresentation();
  }
});

test("已有当前方案时进行中保存不改变当前阅读", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({
    id: "change", projectId, stage: "Draft", revision: 3, description: "Draft description",
    definitionFingerprint: "current-definition",
    definitionDocuments: { proposal: "current proposal", design: "current design", specs: [], tasks: "current tasks" },
  });
  const active = actionExecutionFixture({
    id: "active-save", projectId, changeId: "change", kind: "defineChange", status: "active", sourceCommandId: "active-command", startedAtMs: 5,
    steps: [{ key: "validate", status: "active" }],
  });
  await renderDraft(change, [active]);
  await vi.waitFor(() => expect(container!.textContent).toContain("current proposal"));
  expect(container!.textContent).not.toContain("方案保存未完成");
});

test("原终态 Change 只显示自己的材料，不显示草稿方案状态", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const change = changeFixture({
    id: "change", projectId, stage: "Cancelled", revision: 5,
    definitionDocuments: { proposal: "cancelled own proposal", design: "cancelled own design", specs: [], tasks: "cancelled own tasks" },
    definitionFingerprint: "cancelled-definition",
  });
  await renderDraft(change);
  await vi.waitFor(() => expect(container!.textContent).toContain("cancelled own proposal"));
  expect(container!.querySelector(".draft-plan-status")).toBeNull();
  expect(container!.textContent).not.toContain("尚无完整方案");
});

test("未知保存结果在方案区保留回读入口且不声称缺文档", async () => {
  const projectId = crypto.randomUUID();
  mockDraftSectionReads();
  const scope = createProjectStore(projectId);
  beginActionRequest(scope, { projectId, changeId: "change", commandId: "unknown-save",
    definition: { kind: "save", sessionId: "", busy: false, readOnOpen: true } });
  markActionUnknown(projectId, "unknown-save");
  try {
    const change = changeFixture({ id: "change", projectId, stage: "Draft", revision: 2, description: "Draft description" });
    await renderDraft(change);
    await vi.waitFor(() => expect(container!.textContent).toContain("方案保存未完成，可查看原操作。"));
    expect(container!.textContent).not.toContain("尚无完整方案");
    expect(container!.querySelector(".draft-plan-status button")?.textContent).toBe("查看原操作");
  } finally {
    settleActionRequest(projectId, "unknown-save");
    clearActionPresentation();
  }
});

test("Draft Principle read errors stay in their section and retry only the Principles catalog", async () => {
  const projectId = crypto.randomUUID();
  const scope = createProjectStore(projectId);
  const commands: string[] = [];
  const principle = { key: "rule", title: "Restored Principle", content: "", application: "optional", revision: 1, scope: { kind: "project", projectId } };
  mockIPC(async command => {
    if (command === "list_project_principles" || command === "inspect_project_openspec") {
      commands.push(command);
      if (commands.length === 1) throw new Error("Draft Principles unavailable");
      return [principle];
    }
    if (command === "list_project_services" || command === "get_project_service_readiness") return [];
    if (command === "get_change_runtime_selection") return null;
    if (command === "get_change_git_graph") throw new Error("git graph unavailable");
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const t = locales["zh-CN"];
  const change = changeFixture({ id: "change", projectId, stage: "Draft" });
  function Draft() {
    const items = useStore(scope.store, state => state.principles);
    const read = usePrinciplesListRead(scope, "selection");
    return <ChangeDefinitionSection change={change} locale="zh-CN" t={t} readOnly
      editable runtimeSelectionEditable={false}
      description={{ editing: false, value: "", onChange: () => {}, actions: null }}
      target={{ editing: false, value: "main", onChange: () => {}, actions: null, defaultRef: "main", options: ["main"] }}
      principles={{ items, read, saving: false, onChange: () => {} }}
      context={{ actions: null, content: null }}
      refine={{ disabled: true, onRequest: () => {} }}
      servicesRevision={0} onServicesChanged={() => {}} />;
  }
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<Draft />, { container: container! });
  const choices = container.querySelector(".detail-definition-list.detail-principles")!;
  await vi.waitFor(() => expect(choices.textContent).toContain("Draft Principles unavailable"));
  expect(container.querySelectorAll(".error-projection__summary")).toHaveLength(1);
  const retry = [...choices.querySelectorAll("button")].find(button => button.textContent === t.retry);
  expect(retry).toBeDefined();
  await userEvent.click(retry!);
  await vi.waitFor(() => expect(choices.textContent).toContain("Restored Principle"));
  expect(choices.textContent).not.toContain("Draft Principles unavailable");
  expect(commands).toEqual(["list_project_principles", "list_project_principles"]);
});
