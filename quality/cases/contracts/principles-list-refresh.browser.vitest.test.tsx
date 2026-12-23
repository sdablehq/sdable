import { act } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { StrictMode, useEffect, useSyncExternalStore, type ComponentProps, type ReactNode } from "react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { BehaviorWorkspace } from "../../../apps/desktop/src/features/behavior/BehaviorWorkspace";
import { ProjectBoard } from "../../../apps/desktop/src/features/projects/ProjectBoard";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import { createProjectStore, type ProjectStore } from "../../../apps/desktop/src/state/project/projectStore";
import { principleCatalogSurface, usePrinciplesListRead } from "../../../apps/desktop/src/features/projects/usePrinciplesListRead";
import { useProjectEditors } from "../../../apps/desktop/src/features/projects/useProjectEditors";
import { useProjectPrinciples } from "../../../apps/desktop/src/features/projects/useProjectPrinciples";
import { useProjectEditIdentity } from "../../../apps/desktop/src/features/projects/useProjectEditIdentity";
import { emptyChangeCreationDraft } from "../../../apps/desktop/src/features/projects/changeCreationDraft";
import type { ProjectActionScope } from "../../../apps/desktop/src/features/projects/projectActionScope";
import { initialProjectPageRoute, navigateProjectPage, projectPageSurfaces, projectPageWithView, type ProjectPageRoute } from "../../../apps/desktop/src/features/projects/projectPageRoute";
import { refreshProjectCatalog } from "../../../apps/desktop/src/features/projects/projectActionReads";
import { setProjectionExitPaused } from "../../../apps/desktop/src/actions/readAdmission";
import type { PrincipleRecord } from "../../../apps/desktop/src/types/semantics";
import { ipcArguments, stringArgument } from "../../fixtures/tauri/browser-ipc";
import { projectEntryModelFixture } from "../application/fixtures/project-entry-model";

const t = locales["zh-CN"];
let container: HTMLDivElement;
const settle = () => act(async () => {});
function deferred<T>() {
  let resolve!: (value: T) => void, reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const requests: ({ projectId: string } & ReturnType<typeof deferred<PrincipleRecord[]>>)[] = [];
const creations: ReturnType<typeof deferred<PrincipleRecord>>[] = [];
beforeEach(() => {
  container = document.body.appendChild(document.createElement("div"));
  requests.length = 0; creations.length = 0;
  mockIPC((command, payload) => {
    if (command === "create_principle") {
      const creation = deferred<PrincipleRecord>(); creations.push(creation); return creation.promise;
    }
    if (command !== "list_project_principles") throw new Error(`Unexpected command: ${command}`);
    const request = { ...deferred<PrincipleRecord[]>(), projectId: stringArgument(ipcArguments(payload), "projectId") };
    requests.push(request); return request.promise;
  });
});
beforeEach(() => async () => {
  for (const request of requests) request.resolve([]);
  for (const creation of creations) creation.resolve(principle("cleanup"));
  await settle(); setProjectionExitPaused(false);
});
async function mount(element: ReactNode) {
  (await renderReact(element, { container: container! }));
}
function props(): ComponentProps<typeof BehaviorWorkspace> {
  return {
    panel: "principles", specs: null, principles: null, principleEditorKey: null, principleEditField: null,
    principleTitleDraft: "", principleContentDraft: "", principleScopeDraft: "project",
    principleApplicationDraft: "optional", savingPrinciple: false, deletingPrincipleKey: null,
    onProposeChange: vi.fn(), onOpenPrinciple: vi.fn(), onClosePrinciple: vi.fn(),
    onEditPrincipleField: vi.fn(), onCancelPrincipleEdit: vi.fn(), onSavePrinciple: vi.fn(async () => {}),
    onReclassifyPrinciple: vi.fn(async () => {}), onRemovePrinciple: vi.fn(async () => {}),
    onPrincipleScopeChange: vi.fn(), onPrincipleTitleChange: vi.fn(), onPrincipleContentChange: vi.fn(),
    onPrincipleApplicationChange: vi.fn(), onDeletingPrincipleChange: vi.fn(), t,
  };
}

function principle(key: string, global = false): PrincipleRecord {
  return { key, title: key, content: `${key} content`, application: "optional", revision: 1,
    scope: global ? { kind: "global" } : { kind: "project", projectId: "A" } };
}
const listRoute = navigateProjectPage(initialProjectPageRoute, { space: "principles" });
const chatRoute = projectPageWithView(listRoute, "chat", "principles");
let current: { editors: ReturnType<typeof useProjectEditors>; read: ReturnType<typeof usePrinciplesListRead> };
function Harness({ scope, route = listRoute, opening = false }: { scope: ProjectStore; route?: ProjectPageRoute; opening?: boolean }) {
  const surfaces = projectPageSurfaces(route);
  const visible = surfaces.behaviorPanel === "principles" && surfaces.workspaceView === "board";
  const saved = useSyncExternalStore(scope.store.subscribe, () => scope.store.getState().principles);
  const editors = useProjectEditors();
  const read = usePrinciplesListRead(scope, principleCatalogSurface(visible, surfaces.workspaceView === "creation"));
  const actionScope: ProjectActionScope = {
    ...projectEntryModelFixture({ ...editors, projectScope: scope, principles: saved,
      selectedProject: { id: scope.projectId, name: scope.projectId, available: true, sourcePath: "/source", managementPath: "/managed", sdablePath: "/managed", gitStatus: "existing" },
      selectedProjectIdRef: { current: scope.projectId },
    }),
    changeCreationDraft: emptyChangeCreationDraft(), resetChangeCreationDraft: vi.fn(), replaceChangeCreationDraft: vi.fn(),
    refreshExecutionReadiness: vi.fn(async () => {}), selectExecutionSession: vi.fn(), setExecutionUnreadyComponents: vi.fn(),
  };
  const principles = useProjectPrinciples(actionScope, useProjectEditIdentity(actionScope));
  current = { editors, read };
  useEffect(() => {
    let active = true;
    if (opening) void refreshProjectCatalog(scope, "principles", () => active).catch(() => {});
    return () => { active = false; };
  }, [scope, opening]);
  return visible ? <BehaviorWorkspace {...props()} principles={saved} readState={read}
    onSavePrinciple={principles.savePrinciple} savingPrinciple={principles.savingPrinciple}
    principleEditorKey={editors.principleEditorKey} principleEditField={editors.principleEditField}
    principleTitleDraft={editors.principleTitleDraft} principleContentDraft={editors.principleContentDraft}
    principleApplicationDraft={editors.principleApplicationDraft} principleScopeDraft={editors.principleScopeDraft}
    onPrincipleTitleChange={editors.setPrincipleTitleDraft} onPrincipleContentChange={editors.setPrincipleContentDraft}
    onPrincipleApplicationChange={editors.setPrincipleApplicationDraft} onPrincipleScopeChange={editors.setPrincipleScopeDraft}
  /> : <p>讨论仍在执行</p>;
}
async function show(scope: ProjectStore, route = listRoute, opening = false) {
  await mount(<StrictMode><Harness scope={scope} route={route} opening={opening} /></StrictMode>);
}
function scopeWithSaved() {
  const scope = createProjectStore("A"); scope.store.setState({ principles: [principle("已保存条目")] }); return scope;
}
function summary() { return container.querySelector(".principle-list__summary")?.textContent ?? ""; }
function button(text: string) {
  const found = [...document.querySelectorAll("button")].find(button => button.textContent === text || button.getAttribute("aria-label") === text);
  if (!found) throw new Error(`Missing button: ${text}`); return found;
}
function beginEditing(key = "new") {
  flushSync(() => { current.editors.setPrincipleEditorKey(key); current.editors.setPrincipleEditField("all"); });
}
async function startPrincipleSave() {
  beginEditing();
  await userEvent.fill(document.querySelector<HTMLInputElement>("#principle-title")!, "暂停期间保存");
  await userEvent.fill(document.querySelector<HTMLTextAreaElement>("#principle-content")!, "已接纳的写入");
  await userEvent.click(button(t.savePrinciple)); await settle(); expect(creations).toHaveLength(1);
  return creations[0]!;
}

test("项目初读与首次显示合并，读取中的业务更新仍要求最新快照", async () => {
  const scope = createProjectStore("A");
  await show(scope, listRoute, true); await settle();
  expect(requests).toHaveLength(1); expect(container.textContent).toContain(t.loading);
  expect(container.textContent).not.toContain(t.principlesEmptyTitle);
  const mutationRead = refreshProjectCatalog(scope, "principles"); await settle();
  requests[0]!.resolve([principle("过时条目")]); await settle();
  expect(requests).toHaveLength(2); expect(container.textContent).not.toContain("过时条目");
  requests[1]!.resolve([principle("最新条目")]); await mutationRead; await settle();
  expect(container.textContent).toContain("最新条目");
  expect(summary()).toContain(`${t.currentProjectPrinciples} 1`);
});

test("列表内操作不读取，从原则选择器返回时刷新当前目录", async () => {
  const scope = scopeWithSaved(); await show(scope); await settle();
  requests[0]!.resolve([principle("已保存条目"), principle("全局条目", true)]); await settle();
  await show(scope, navigateProjectPage(listRoute, { space: "principles" })); await settle();
  const scopeButton = container.querySelector<HTMLButtonElement>(".principle-card__scope");
  if (!scopeButton) throw new Error("Missing Principle scope control");
  await userEvent.click(scopeButton);
  beginEditing(); await userEvent.fill(document.querySelector<HTMLInputElement>("#principle-title")!, "未保存标题");
  await settle(); expect(requests).toHaveLength(1);
  await show(scope, projectPageWithView(listRoute, "creation")); await settle();
  requests[1]!.resolve([principle("已保存条目")]); await settle();
  await show(scope); await settle();
  requests[2]!.resolve([principle("已保存条目"), principle("新条目")]); await settle();
  expect(container.textContent).toContain("新条目");
  expect(document.querySelector<HTMLInputElement>("#principle-title")?.value).toBe("未保存标题");
});

test.each([false, true])("失败保留已有事实=%s，明确重试与重新进入均可恢复且没有自动循环", async cached => {
  const scope = cached ? scopeWithSaved() : createProjectStore("A"); await show(scope); await settle();
  requests[0]!.reject(new Error("principles locked")); await settle();
  const failure = scope.store.getState().operations.tasks["refresh:principles"]?.error;
  expect(failure).toBeTruthy(); expect(current.read.pending).toBe(false);
  expect(container.textContent).toContain("principles locked"); expect(container.textContent).not.toContain(t.loading);
  expect(container.textContent).not.toContain(t.principlesEmptyTitle);
  if (cached) expect(container.textContent).toContain("已保存条目");
  await show(scope); await show(scope); await settle(); expect(requests).toHaveLength(1);
  expect(current.read.error).toBe(failure);
  await userEvent.click(button(t.retry)); await settle(); expect(requests).toHaveLength(2);
  requests[1]!.resolve([principle("重试恢复")]); await settle();
  expect(container.textContent).toContain("重试恢复"); expect(current.read.error).toBeNull();
  await show(scope, chatRoute); await show(scope); await settle(); expect(requests).toHaveLength(3);
  requests[2]!.reject(new Error("second failure")); await settle();
  await show(scope, chatRoute); await show(scope); await settle(); expect(requests).toHaveLength(4);
  requests[3]!.resolve([principle("重新进入恢复")]); await settle();
  expect(container.textContent).toContain("重新进入恢复"); expect(current.read.error).toBeNull();
});

test.each(["success", "failure"])("延迟%s不覆盖范围、标题、正文、分类或关闭正在编辑的记录", async outcome => {
  const scope = scopeWithSaved(); await show(scope); await settle();
  flushSync(() => current.editors.setPrincipleScopeDraft("global"));
  beginEditing(outcome === "success" ? "已保存条目" : "new");
  await userEvent.fill(document.querySelector<HTMLInputElement>("#principle-title")!, "草稿标题");
  await userEvent.fill(document.querySelector<HTMLTextAreaElement>("#principle-content")!, "草稿正文");
  flushSync(() => current.editors.setPrincipleApplicationDraft("base"));
  const editor = document.querySelector("[role=dialog]");
  if (outcome === "success") requests[0]!.resolve([principle("外部最新", true)]);
  else requests[0]!.reject(new Error("read failure"));
  await settle();
  expect(document.querySelector("[role=dialog]")).toBe(editor);
  expect(document.querySelector<HTMLInputElement>("#principle-title")?.value).toBe("草稿标题");
  expect(document.querySelector<HTMLTextAreaElement>("#principle-content")?.value).toBe("草稿正文");
  expect(current.editors.principleApplicationDraft).toBe("base"); expect(current.editors.principleScopeDraft).toBe("global");
});

test.each([true, false])("准入恢复只对仍显示的列表读取，仍显示=%s", async visible => {
  const scope = scopeWithSaved(); setProjectionExitPaused(true); await show(scope); await settle(); expect(requests).toHaveLength(0);
  if (!visible) await show(scope, chatRoute);
  setProjectionExitPaused(false); await settle(); expect(requests).toHaveLength(visible ? 1 : 0);
  if (visible) { requests[0]!.resolve([]); await settle(); }
});

test.each([true, false])("重叠进入后暂停阻止后续物理查询，恢复仍显示=%s", async visible => {
  const scope = scopeWithSaved(); await show(scope); await settle();
  await show(scope, chatRoute); await show(scope); await settle();
  setProjectionExitPaused(true); requests[0]!.resolve([principle("过时") ]); await settle();
  expect(requests).toHaveLength(1); expect(current.read.pending).toBe(false);
  expect(scope.store.getState().principles?.[0]?.title).toBe("已保存条目");
  if (!visible) await show(scope, chatRoute);
  setProjectionExitPaused(false); await settle(); expect(requests).toHaveLength(visible ? 2 : 1);
  if (visible) { requests[1]!.resolve([principle("恢复最新")]); await settle(); expect(container.textContent).toContain("恢复最新"); }
});

test("恢复通知早于未接纳请求结算时仍补读一次", async () => {
  const scope = scopeWithSaved(); await show(scope); await settle();
  setProjectionExitPaused(true); setProjectionExitPaused(false);
  requests[0]!.reject({ kind: "notAdmitted", reason: "applicationClosing" }); await settle();
  expect(requests).toHaveLength(2);
  requests[1]!.resolve([principle("恢复")]); await settle();
  expect(container.textContent).toContain("恢复"); expect(current.read.error).toBeNull();
});

test.each([true, false])("隐藏期间恢复后重新进入，旧请求迟到未接纳时仍显示=%s", async visible => {
  const scope = scopeWithSaved(); await show(scope); await settle();
  requests[0]!.resolve([principle("已保存条目")]); await settle();
  await show(scope, chatRoute); await show(scope); await settle(); expect(requests).toHaveLength(2);
  await show(scope, chatRoute);
  setProjectionExitPaused(true); setProjectionExitPaused(false);
  await show(scope); await settle(); expect(requests).toHaveLength(2);
  if (!visible) await show(scope, chatRoute);
  requests[1]!.reject({ kind: "notAdmitted", reason: "applicationClosing" }); await settle();
  expect(requests).toHaveLength(visible ? 3 : 2);
  expect(scope.store.getState().principles?.[0]?.title).toBe("已保存条目");
  if (!visible) { await show(scope); await settle(); expect(requests).toHaveLength(3); }
  requests[2]!.resolve([principle("已保存条目"), principle("恢复后新增条目")]); await settle();
  expect(container.textContent).toContain("恢复后新增条目");
  expect(summary()).toContain(`${t.currentProjectPrinciples} 2`);
  expect(current.read.pending).toBe(false); expect(current.read.error).toBeNull();
  await show(scope); await settle(); expect(requests).toHaveLength(3);
});

test.each([true, false])("首次进入已完成后保存于暂停期间结算，恢复仍显示=%s时对账且不重放保存", async visible => {
  const scope = createProjectStore("A"); await show(scope); await settle();
  requests[0]!.resolve([]); await settle();
  const saving = await startPrincipleSave();
  setProjectionExitPaused(true);
  const saved = principle("暂停期间保存"); saving.resolve(saved); await settle();
  expect(scope.store.getState().operations.receipts["principle:new"]?.kind).toBe("principle");
  expect(requests).toHaveLength(1); expect(current.read.pending).toBe(false);
  if (!visible) await show(scope, chatRoute);
  setProjectionExitPaused(false); await settle(); expect(requests).toHaveLength(visible ? 2 : 1);
  if (!visible) { await show(scope); await settle(); expect(requests).toHaveLength(2); }
  requests[1]!.resolve([saved]); await settle();
  expect(container.textContent).toContain("暂停期间保存");
  expect(summary()).toContain(`${t.currentProjectPrinciples} 1`);
  expect(current.read.error).toBeNull(); expect(current.read.pending).toBe(false);
  setProjectionExitPaused(true); setProjectionExitPaused(false); await settle();
  expect(requests).toHaveLength(2); expect(creations).toHaveLength(1);
});

test.each([["先到", true, true], ["后到", false, true], ["先到且已隐藏", true, false], ["后到且立即隐藏", false, false]] as const)(
  "业务未接纳结算与恢复通知%s时，只对当前可见列表对账", async (_label, resumeFirst, visible) => {
    const scope = createProjectStore("A"); await show(scope); await settle();
    requests[0]!.resolve([]); await settle();
    const saving = await startPrincipleSave(), saved = principle("暂停期间保存");
    saving.resolve(saved); await settle(); expect(requests).toHaveLength(2);
    setProjectionExitPaused(true);
    if (resumeFirst) setProjectionExitPaused(false);
    if (!visible && resumeFirst) await show(scope, chatRoute);
    requests[1]!.reject({ kind: "notAdmitted", reason: "applicationClosing" }); await settle();
    if (!resumeFirst) {
      await show(scope); await settle(); expect(requests).toHaveLength(2);
      if (!visible) await show(scope, chatRoute);
      setProjectionExitPaused(false);
      await settle();
    }
    expect(requests).toHaveLength(visible ? 3 : 2);
    if (!visible) { await show(scope); await settle(); expect(requests).toHaveLength(3); }
    requests[2]!.resolve([saved]); await settle();
    expect(container.textContent).toContain(saved.title);
    expect(summary()).toContain(`${t.currentProjectPrinciples} 1`);
    expect(current.read.pending).toBe(false); expect(current.read.error).toBeNull(); expect(creations).toHaveLength(1);
  },
);

test("暂停业务恢复发出的查询再次未接纳，早到恢复通知仍可完成对账", async () => {
  const scope = createProjectStore("A"); await show(scope); await settle();
  requests[0]!.resolve([]); await settle();
  const saving = await startPrincipleSave(), saved = principle("暂停期间保存");
  setProjectionExitPaused(true); saving.resolve(saved); await settle(); expect(requests).toHaveLength(1);
  setProjectionExitPaused(false); await settle(); expect(requests).toHaveLength(2);
  setProjectionExitPaused(true); setProjectionExitPaused(false);
  requests[1]!.reject({ kind: "notAdmitted", reason: "applicationClosing" }); await settle();
  expect(requests).toHaveLength(3);
  requests[2]!.resolve([saved]); await settle();
  expect(container.textContent).toContain(saved.title); expect(current.read.error).toBeNull(); expect(creations).toHaveLength(1);
});

test("真实业务读取失败不消费恢复通知自动重试，明确重试仍可恢复", async () => {
  const scope = createProjectStore("A"); await show(scope); await settle();
  requests[0]!.resolve([]); await settle();
  const saving = await startPrincipleSave(), saved = principle("暂停期间保存");
  saving.resolve(saved); await settle(); expect(requests).toHaveLength(2);
  setProjectionExitPaused(true); setProjectionExitPaused(false);
  requests[1]!.reject(new Error("business read failed")); await settle();
  const failure = current.read.error;
  expect(container.textContent).toContain("business read failed"); expect(current.read.pending).toBe(false);
  await show(scope); setProjectionExitPaused(true); setProjectionExitPaused(false); await settle();
  expect(requests).toHaveLength(2); expect(current.read.error).toBe(failure);
  await userEvent.click(button(t.retry)); await settle(); expect(requests).toHaveLength(3);
  requests[2]!.resolve([saved]); await settle();
  expect(container.textContent).toContain(saved.title); expect(current.read.error).toBeNull(); expect(creations).toHaveLength(1);
});

test.each(["success", "failure"])("切换项目后A的迟到%s只结算A，B的选择、错误与草稿不变", async outcome => {
  const a = scopeWithSaved(), b = createProjectStore("B");
  b.store.setState({ principles: [principle("B原条目")] }); await show(a); await settle();
  expect(a.canRelease()).toBe(false);
  await show(b); await settle(); expect(requests.map(request => request.projectId)).toEqual(["A", "B"]);
  requests[1]!.resolve([principle("B最新")]); await settle();
  beginEditing(); await userEvent.fill(document.querySelector<HTMLInputElement>("#principle-title")!, "B草稿");
  const before = b.store.getState();
  if (outcome === "success") requests[0]!.resolve([principle("A最新")]);
  else requests[0]!.reject(new Error("A failure"));
  await settle();
  expect(b.store.getState()).toBe(before); expect(current.read.error).toBeNull();
  expect(container.textContent).toContain("B最新"); expect(document.querySelector<HTMLInputElement>("#principle-title")?.value).toBe("B草稿");
  expect(a.canRelease()).toBe(true); expect(requests).toHaveLength(2);
});

test("首次读取失败后标题数量保持未知并结束加载，成功后显示实际数量", async () => {
  const noop = () => {};
  const board = (count: number | null, pending: boolean) => <ProjectBoard
    project={{ id: "header", name: "header", available: true, sourcePath: "/source", managementPath: "/managed", sdablePath: "/managed", gitStatus: "existing" }}
    loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage}
    onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => false} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={noop} sessionDropChangeId={null} onCreateChange={noop}
    onOpenSettings={noop} activeSessionSpace="principles" onOpenBehavior={noop} onCloseBehavior={noop}
    behaviorPanel="principles" behaviorCount={count} behaviorLoading={pending} behaviorHeaderActions={null}
    behaviorContent={null} chatRail={null} settingsOpen={false} t={t} />;
  await mount(board(null, true)); expect(container.querySelector(".board-main__count")?.textContent).toBe(t.loading);
  await mount(board(null, false)); expect(container.querySelector(".board-main__count")?.textContent).toBe("—");
  await mount(board(2, false)); expect(container.querySelector(".board-main__count")?.textContent).toBe("2");
});
