import { afterEach, beforeEach, expect, test } from "vitest";
import { flushSync } from "react-dom";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useStore } from "zustand";
import { ActionExecutionDialog } from "./ActionExecutionDialog";
import { beginActionRequest, clearActionPresentation, observeActionSignal, presentAction, updateDefinitionPresentation } from "./actionPresentation";
import { projectScopes } from "../../lib/desktop";
import { actionExecutionFixture } from "../../../../../quality/fixtures/data/domain-data";

let host: HTMLDivElement;
beforeEach(() => { host = document.body.appendChild(document.createElement("div")); });
afterEach(async () => { await cleanup(); clearActionPresentation(); clearMocks(); });

const draft = { id: "created", projectId: "p", title: "新草稿", description: "正文", stage: "Draft" };

function draw() {
  return render(<ActionExecutionDialog projectId="p" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}}
    onOpenChange={() => {}} />, { container: host });
}

test("Cancelled 正文被拒绝时显示已创建草稿、原问题和修订入口", async () => {
  const action = actionExecutionFixture({
    id: "draft-creation:command", projectId: "p", changeId: "created", kind: "defineChange", status: "needsInput",
    sourceCommandId: "command", presentation: "inline", steps: [
      { key: "createDraft", status: "completed", dependsOn: [] },
      { key: "validate", status: "failed", dependsOn: ["writeDocuments"], diagnostic: { code: 40030, message: "OpenSpec strict validation rejected the Definition", data: { issues: [{ path: "specs/x/spec.md", message: "missing scenario" }] } } },
    ],
  });
  mockIPC(command => {
    if (command === "get_draft_creation_command") return { commandId: "command", createdChange: draft, action, definition: null, error: null };
    throw new Error(`Unexpected ${command}`);
  });
  const opened: string[] = [];
  flushSync(() => presentAction({ projectId: "p", changeId: null, commandId: "command",
    definition: { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true } }));
  await render(<ActionExecutionDialog projectId="p" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}}
    onOpenChange={id => opened.push(id)} />, { container: host });
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("部分成功");
  const dialog = document.querySelector('[role="dialog"]')!;
  expect(dialog.textContent).toContain("草稿已创建，方案需要修订");
  expect(dialog.textContent).toContain("missing scenario");
  const open = Array.from(dialog.querySelectorAll("button")).find(button => button.textContent === "打开草稿");
  expect(open).not.toBeNull();
  flushSync(() => open!.click());
  expect(opened).toEqual(["created"]);
});

test("表单服务配置保存失败显示部分成功和重试保存配置", async () => {
  const action = actionExecutionFixture({
    id: "draft-creation:form", projectId: "p", changeId: "created", kind: "defineChange", status: "completed",
    sourceCommandId: "form", presentation: "inline", steps: [
      { key: "createDraft", status: "completed", dependsOn: [] },
      { key: "recordDescription", status: "completed", dependsOn: ["createDraft"] },
      { key: "prepareWorkspace", status: "skipped", detail: "No retained Definition body" },
    ],
  });
  mockIPC(command => {
    if (command === "get_draft_creation_command") return { commandId: "form", createdChange: draft, action, definition: null, error: null };
    throw new Error(`Unexpected ${command}`);
  });
  flushSync(() => presentAction({ projectId: "p", changeId: null, commandId: "form",
    definition: { kind: "draftCreation", source: "form", busy: false, readOnOpen: true, error: new Error("服务配置拒绝") } }));
  await draw();
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("部分成功");
  const dialog = document.querySelector('[role="dialog"]')!;
  expect(dialog.textContent).toContain("草稿已创建；服务配置尚未保存");
  expect(dialog.textContent).toContain("重试保存配置");
  expect(dialog.textContent).not.toContain("准备方案工作区");
});

test("创建前失败显示终止结果和重试，不停在进行中", async () => {
  const action = actionExecutionFixture({
    id: "draft-creation:early", projectId: "p", kind: "defineChange", status: "failed",
    sourceCommandId: "early", presentation: "inline", errorCode: 40007, blocker: "actionExecution.failed",
    resultSummary: { code: 40007, message: "来源 revision 已过期", data: { technicalDetail: "来源 revision 已过期" } },
    steps: [{ key: "createDraft", status: "failed", dependsOn: [], detail: "来源 revision 已过期",
      diagnostic: { code: 40007, message: "来源 revision 已过期", data: { technicalDetail: "来源 revision 已过期" } } }],
  });
  mockIPC(command => {
    if (command === "get_draft_creation_command") return { commandId: "early", createdChange: null, action, definition: null, error: action.resultSummary };
    throw new Error(`Unexpected ${command}`);
  });
  flushSync(() => presentAction({ projectId: "p", changeId: null, commandId: "early",
    definition: { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true } }));
  await draw();
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("未完成");
  const dialog = document.querySelector('[role="dialog"]')!;
  expect(dialog.getAttribute("aria-busy")).not.toBe("true");
  expect(dialog.textContent).toContain("来源 revision 已过期");
  expect(Array.from(dialog.querySelectorAll("button")).some(button => button.textContent === "重试")).toBe(true);
});

test("阻断后的依赖步骤显示未执行", async () => {
  const action = actionExecutionFixture({
    id: "draft-creation:deps", projectId: "p", changeId: "created", kind: "defineChange", status: "needsInput",
    sourceCommandId: "deps", presentation: "inline", steps: [
      { key: "createDraft", status: "completed", dependsOn: [] },
      { key: "recordDescription", status: "completed", dependsOn: ["createDraft"] },
      { key: "prepareWorkspace", status: "completed", dependsOn: ["recordDescription"] },
      { key: "writeDocuments", status: "completed", dependsOn: ["prepareWorkspace"] },
      { key: "validate", status: "failed", dependsOn: ["writeDocuments"], diagnostic: { code: 40030, message: "拒绝", data: {} } },
      { key: "projectRequirements", status: "pending", dependsOn: ["validate"] },
      { key: "finish", status: "pending", dependsOn: ["projectRequirements"] },
    ],
  });
  mockIPC(command => {
    if (command === "get_draft_creation_command") return { commandId: "deps", createdChange: draft, action, definition: null, error: null };
    throw new Error(`Unexpected ${command}`);
  });
  flushSync(() => presentAction({ projectId: "p", changeId: null, commandId: "deps",
    definition: { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true } }));
  await draw();
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("前置失败，未执行");
});


test("命令返回前显示首份节点，持久化后原位更新", async () => {
  const scope = projectScopes.scope("p");
  const durable = actionExecutionFixture({
    id: "draft-creation:preview", projectId: "p", changeId: "created", kind: "defineChange", status: "completed",
    sourceCommandId: "preview", presentation: "inline", steps: [
      { key: "createDraft", status: "completed", dependsOn: [] },
      { key: "recordDescription", status: "completed", dependsOn: ["createDraft"] },
    ],
  });
  let reads = 0;
  mockIPC(command => {
    if (command === "get_draft_creation_command") {
      reads += 1;
      if (reads === 1) return null;
      return { commandId: "preview", createdChange: draft, action: durable,
        definition: { status: "completed", changeRevision: 1, definitionFingerprint: "fingerprint", requirements: [], valid: true }, error: null };
    }
    throw new Error(`Unexpected ${command}`);
  });
  function Harness() {
    const executions = useStore(scope.store, state => state.facts.executions);
    return <ActionExecutionDialog projectId="p" executions={executions} locale="zh-CN" onOpenDiagnostics={() => {}} onOpenChange={() => {}} />;
  }
  flushSync(() => beginActionRequest(scope, { projectId: "p", changeId: null, commandId: "preview",
    definition: { kind: "draftCreation", source: "cancelled", busy: true, readOnOpen: true } }));
  await render(<Harness />, { container: host });
  const dialog = () => document.querySelector('[role="dialog"]')!;
  expect(dialog().getAttribute("aria-busy")).toBe("true");
  expect(dialog().textContent).toContain("已发出创建请求");
  const preview = actionExecutionFixture({ id: "draft-creation:preview", projectId: "p", kind: "defineChange",
    status: "active", sourceCommandId: "preview", presentation: "inline",
    steps: [{ key: "createDraft", status: "active", dependsOn: [] }] });
  flushSync(() => observeActionSignal("p", preview));
  await expect.poll(() => dialog().textContent).toContain("创建 Draft");
  expect(dialog().textContent).toContain("进行中");
  flushSync(() => observeActionSignal("p", durable));
  flushSync(() => updateDefinitionPresentation("p", "preview",
    { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true }));
  await expect.poll(() => dialog().textContent).toContain("已完成");
});
