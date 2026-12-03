import { beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../fixtures/tauri/browser-ipc.ts";
import { changeFixture, changeRuntimeFixture } from "../../fixtures/data/domain-data.ts";
import { projectEntryModelFixture } from "../application/fixtures/project-entry-model.ts";
import { DraftVisualResultEntry, useDraftVisualResultEditor } from "../../../apps/desktop/src/features/projects/DraftVisualResultEntry.tsx";
import { useProjectDraftEditors } from "../../../apps/desktop/src/features/projects/useProjectDraftEditors.ts";
import { useProjectEditIdentity } from "../../../apps/desktop/src/features/projects/useProjectEditIdentity.ts";
import { emptyChangeCreationDraft } from "../../../apps/desktop/src/features/projects/changeCreationDraft.ts";
import { projectScopes } from "../../../apps/desktop/src/lib/desktop.ts";
import { runProjectTask } from "../../../apps/desktop/src/state/project/projectOperations.ts";
import { ErrorProjection } from "../../../apps/desktop/src/components/ui/ErrorProjection.tsx";
import { locales } from "../../../apps/desktop/src/i18n/locales.ts";
import type { ProjectActionScope } from "../../../apps/desktop/src/features/projects/projectActionScope.ts";
import type { Change } from "../../../apps/desktop/src/types/change.ts";
import type { Project } from "../../../apps/desktop/src/types/project.ts";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";
import "../../../apps/desktop/src/styles/edit-decision-group.scss";


let container: HTMLDivElement | undefined;
beforeEach(() => () => {
  container = undefined;
});
function deferred<T>() {
  let resolve!: (value: T) => void, reject!: (reason: Error) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function button(label: string) {
  const node = [...container!.querySelectorAll("button")].find(node => (node.getAttribute("aria-label") ?? node.textContent?.trim()) === label);
  if (!node) throw new Error(`Missing button: ${label}`);
  return node;
}
function input() {
  const node = container!.querySelector<HTMLInputElement>(".draft-requirement-editor input");
  if (!node) throw new Error("Missing Draft visual result input");
  return node;
}
async function harness() {
  const t = locales["zh-CN"], projectId = `draft-result:${crypto.randomUUID()}`;
  const target = projectScopes.scope(projectId);
  const project: Project = { id: projectId, name: projectId, available: true, gitStatus: "existing", sourcePath: "/fixture", managementPath: "/fixture", sdablePath: "/fixture" };
  const initial = changeFixture({ id: "draft-A", projectId, stage: "Draft", revision: 4 });
  let latestEditor!: ReturnType<typeof useDraftVisualResultEditor>;
  function Surface({ change, visible }: { change: Change; visible: boolean }) {
    const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
    runtime.capabilities.editDraft = { status: "allowed" };
    const scope: ProjectActionScope = {
      ...projectEntryModelFixture({ projectScope: target, selectedProject: project,
        selectedProjectIdRef: { current: projectId }, selectedChange: change, locale: "zh-CN", t,
        changeRuntimeById: { [change.id]: runtime } }),
      changeCreationDraft: emptyChangeCreationDraft(), resetChangeCreationDraft: vi.fn(), replaceChangeCreationDraft: vi.fn(),
      refreshExecutionReadiness: async () => {}, selectExecutionSession: vi.fn(), setExecutionUnreadyComponents: vi.fn(),
    };
    const actions = useProjectDraftEditors(scope, useProjectEditIdentity(scope));
    latestEditor = useDraftVisualResultEditor(actions.addDraftVisualResult);
    return <>{visible && <DraftVisualResultEntry change={change} editor={latestEditor} busy={actions.savingChange} t={t} />}
      <ErrorProjection error={target.store.getState().operations.tasks[`draft:${change.id}`]?.error} locale="zh-CN" />
    </>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "760px";

  const draw = async (change = initial, visible = true) => (await renderReact(<Surface change={change} visible={visible} />, { container: container! }));
  await draw();
  return { t, projectId, target, initial, draw, editor: () => latestEditor };
}

test("快速新增只有写入成功才清稿，取消零写入，失败留稿并显式重试", async () => {
  const h = await harness(), first = deferred<Change>(), second = deferred<Change>();
  const writes: Record<string, unknown>[] = [];
  mockIPC((command, payload) => {
    if (command === "add_visual_result_requirement") { writes.push(ipcArguments(payload)); return writes.length === 1 ? first.promise : second.promise; }
    if (command === "get_project_projection") throw new Error("受控后续读取失败");
    throw new Error(`Unexpected IPC: ${command}`);
  });
  await userEvent.click(button(h.t.quickVisualResult));
  expect(input().value).toBe("");
  expect(button(h.t.addRequirement).disabled).toBe(true);
  await userEvent.fill(input(), "取消这一项");
  await userEvent.click(button(h.t.cancel));
  expect(container!.querySelector("input")).toBeNull();
  expect(writes).toEqual([]);

  await userEvent.click(button(h.t.quickVisualResult));
  await userEvent.fill(input(), "  保留原稿用于重试  ");
  const controls = [...container!.querySelectorAll(".edit-decision-group button")];
  expect(controls.map(node => node.getAttribute("aria-label"))).toEqual([h.t.cancel, h.t.addRequirement]);
  await userEvent.click(button(h.t.addRequirement));
  await expect.poll(() => writes.length).toBe(1);
  expect(input().value).toBe("  保留原稿用于重试  ");
  expect(input().disabled).toBe(true);
  expect(button(h.t.cancel).disabled).toBe(true);
  expect(button(h.t.addRequirement).disabled).toBe(true);
  expect(h.target.store.getState().operations.receipts["draft:draft-A"]).toBeUndefined();
  first.reject(new Error("受控写入拒绝"));
  await expect.poll(() => input().disabled).toBe(false);
  expect(input().value).toBe("  保留原稿用于重试  ");
  expect(container!.textContent).toContain("受控写入拒绝");
  expect(writes).toHaveLength(1);
  button(h.t.cancel).focus(); await userEvent.tab(); expect(document.activeElement).toBe(button(h.t.addRequirement));
  await userEvent.click(button(h.t.addRequirement));
  await expect.poll(() => writes.length).toBe(2);
  for (const args of writes) expect(args).toMatchObject({ projectId: h.projectId, changeId: h.initial.id, expectedRevision: 4, content: "保留原稿用于重试", outputLocale: "zh-CN" });
  const saved = { ...h.initial, revision: 5 };
  second.resolve(saved);
  await expect.poll(() => container!.querySelector("input")).toBeNull();
  expect(h.target.store.getState().operations.receipts["draft:draft-A"]).toEqual({ kind: "change", value: saved });
  expect(writes).toHaveLength(2);
});

test("同一Draft已有保存时禁用入口，owner拒绝重复提交也不清空当前输入", async () => {
  const h = await harness(), other = deferred<void>(), writes = vi.fn();
  mockIPC((command, payload) => { if (command === "add_visual_result_requirement") writes(ipcArguments(payload)); throw new Error(`Unexpected IPC: ${command}`); });
  const blocking = runProjectTask(h.target, "draft:draft-A", () => other.promise);
  await expect.poll(() => button(h.t.quickVisualResult).disabled).toBe(true);
  flushSync(() => h.editor().open(h.initial));
  flushSync(() => h.editor().update("不能因为忙碌拒绝而丢失"));
  h.editor().submit(h.initial);
  await h.draw();
  expect(input().value).toBe("不能因为忙碌拒绝而丢失");
  expect(input().disabled).toBe(true);
  expect(writes).not.toHaveBeenCalled();
  other.resolve(); await blocking;
  await expect.poll(() => input().disabled).toBe(false);
  expect(input().value).toBe("不能因为忙碌拒绝而丢失");
  await userEvent.click(button(h.t.cancel));
  expect(writes).not.toHaveBeenCalled();
});

test("切换Detail页面保留局部输入，旧目标成功不清除后来打开的另一目标", async () => {
  const h = await harness(), writing = deferred<Change>();
  mockIPC(command => {
    if (command === "add_visual_result_requirement") return writing.promise;
    if (command === "get_project_projection") throw new Error("受控读取失败");
    throw new Error(`Unexpected IPC: ${command}`);
  });
  await userEvent.click(button(h.t.quickVisualResult));
  await userEvent.fill(input(), "原输入");
  await h.draw(h.initial, false); await h.draw();
  expect(input().value).toBe("原输入");
  input().focus(); await userEvent.keyboard("{Enter}");
  await expect.poll(() => input().disabled).toBe(true);
  const next = changeFixture({ id: "draft-B", projectId: h.projectId, stage: "Draft" });
  await h.draw(next);
  await userEvent.click(button(h.t.quickVisualResult));
  await userEvent.fill(input(), "后来打开的输入");
  writing.resolve({ ...h.initial, revision: 5 });
  await expect.poll(() => h.target.store.getState().operations.receipts["draft:draft-A"]?.kind).toBe("change");
  expect(input().value).toBe("后来打开的输入");
  expect(h.target.store.getState().operations.receipts["draft:draft-B"]).toBeUndefined();
});
