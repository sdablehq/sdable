import { assert } from "vitest";
import { act, createElement, type ReactNode } from "react";
import { cleanup, render as renderComponent } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import type { ReviewDraft } from "../../lib/desktop";
import { DefinitionRevisionPanel } from "./DefinitionRevisionPanel";
import { ChangeReviewEditor } from "./ChangeReviewEditor";

const hooks = vi.hoisted(() => ({
  projects: new Map<string, ProjectStore>(),
}));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: (id: string) => hooks.projects.get(id) }));
vi.mock("../chat/useAgentInteractions", async original => ({ ...await original<typeof import("../chat/useAgentInteractions")>(), useAgentInteractions: () => ({ requests: [], error: null }) }));
beforeEach(() => { hooks.projects.clear(); localStorage.setItem("sdable.locale", "zh-CN"); });
afterEach(async () => { await cleanup(); clearMocks(); });
const t = locales["zh-CN"];
function mount(run: () => ReactNode) {
  const container = document.body.appendChild(document.createElement("div"));
  return () => renderComponent(run(), { container });
}
test("修订保存捕获原基准与命令，切换Change后迟到成功不清空新编辑器", async () => {
  const project = createProjectStore("P"); hooks.projects.set("P", project);
  let change = changeFixture({ id: "A", projectId: "P", stage: "Running", revision: 4, description: "A description" });
  let resolve!: (value: unknown) => void;
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    assert.equal(command, "revise_running_definition"); calls.push(args);
    return new Promise(done => { resolve = done; });
  });
  const render = mount(() => createElement(DefinitionRevisionPanel, { change, t, mode: "edit" }));
  await render(); await userEvent.click(page.getByRole("button", { name: t.definitionEdit, exact: true }));
  await userEvent.fill(page.getByRole("textbox", { name: t.changeDescription }), "original A edit");
  await userEvent.click(page.getByRole("button", { name: t.definitionSave, exact: true }));
  const original = project.store.getState().sessions.definitionRevisions.A!;
  assert.equal(original.busy, true);
  assert.ok(JSON.stringify(calls[0]).includes('"expectedRevision":4'));
  change = changeFixture({ id: "B", projectId: "P", stage: "Running", revision: 8, description: "B description" });
  await render(); await userEvent.click(page.getByRole("button", { name: t.definitionEdit, exact: true }));
  await userEvent.fill(page.getByRole("textbox", { name: t.changeDescription }), "keep B edit");
  await act(async () => { resolve(changeFixture({ id: "A", projectId: "P", stage: "Running", revision: 5 })); });
  assert.equal((page.getByRole("textbox", { name: t.changeDescription }).element() as HTMLTextAreaElement).value, "keep B edit");
  assert.equal(project.store.getState().sessions.definitionRevisions.A!.busy, false);
  assert.equal(project.store.getState().sessions.definitionRevisions.A!.id, original.id);
});

test("返工意见保存与原Candidate结算，迟到完成不关闭或改写后来Candidate的编辑", async () => {
  const project = createProjectStore("P"); hooks.projects.set("P", project);
  let change = changeFixture({ id: "C", projectId: "P", stage: "Ready", candidateBasis: "basis-A", revision: 7 });
  const draft = (basis: string, overall: string, revision = 7): ReviewDraft => ({ candidateBasis: basis, revision, comments: { overall, requirements: {} } });
  let resolve!: (value: ReviewDraft) => void;
  const reworks: unknown[] = [], closes: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "get_change_review") return draft(change.candidateBasis!, "saved " + change.candidateBasis);
    assert.equal(command, "save_change_review");
    assert.equal((args as Record<string, unknown>).projectId, "P");
    return new Promise<ReviewDraft>(done => { resolve = done; });
  });
  const render = mount(() => createElement(ChangeReviewEditor, { change, t, dialogOpen: true, renderRequirement: () => null,
    onRework: async value => { reworks.push(value); }, onCloseDialog: () => { closes.push("close"); } }));
  await render();
  await userEvent.fill(page.getByRole("textbox", { name: t.reviewOverall }), "submit A comments");
  await userEvent.click(page.getByRole("button", { name: t.reviewSubmitRework, exact: true }));
  change = { ...change, candidateBasis: "basis-B", revision: 12 };
  await render();
  await userEvent.fill(page.getByRole("textbox", { name: t.reviewOverall }), "keep B comments");
  await render();
  await act(async () => { resolve(draft("basis-A", "submit A comments", 8)); });
  assert.equal((page.getByRole("textbox", { name: t.reviewOverall }).element() as HTMLTextAreaElement).value, "keep B comments");
  assert.deepEqual(reworks, []);
  assert.deepEqual(closes, []);
  const saved = Object.values(project.store.getState().sessions.reviewDrafts).map(read => read.value);
  assert.ok(saved.some(value => value?.candidateBasis === "basis-A" && value.comments.overall === "submit A comments"));
  assert.ok(saved.some(value => value?.candidateBasis === "basis-B" && value.comments.overall === "saved basis-B"));
});

test("Running 描述编辑器以当前生效正文初始化", async () => {
  const project = createProjectStore("P"); hooks.projects.set("P", project);
  let change = changeFixture({ id: "D", projectId: "P", stage: "Running", revision: 4, description: "A description" });
  const render = mount(() => createElement(DefinitionRevisionPanel, { change, t, mode: "current", inlineDescription: true }));
  await render();
  await userEvent.click(page.getByRole("button", { name: t.definitionEdit, exact: true }));
  assert.equal((page.getByRole("textbox", { name: t.changeDescription }).element() as HTMLTextAreaElement).value, "A description");
  await userEvent.click(page.getByRole("button", { name: t.definitionCancelEdit, exact: true }));
  change = changeFixture({ id: "D", projectId: "P", stage: "Running", revision: 5, description: "B description" });
  await render();
  await userEvent.click(page.getByRole("button", { name: t.definitionEdit, exact: true }));
  assert.equal((page.getByRole("textbox", { name: t.changeDescription }).element() as HTMLTextAreaElement).value, "B description");
});

test("confirm 模式在修订提案从空到有再到空时保持 Hook 顺序", async () => {
  const project = createProjectStore("P"); hooks.projects.set("P", project);
  const change = changeFixture({ id: "D", projectId: "P", stage: "Running" });
  const pending = { revision: 2, proposal: {}, approved: false } as NonNullable<typeof change.definitionRevision>;
  const container = document.body.appendChild(document.createElement("div"));
  const view = await renderComponent(createElement(DefinitionRevisionPanel, { change, t, mode: "confirm" }), { container });
  assert.equal(container.querySelector(".definition-revision"), null);
  await view.rerender(createElement(DefinitionRevisionPanel, { change: { ...change, definitionRevision: pending }, t, mode: "confirm" }));
  assert.notEqual(container.querySelector(".definition-revision"), null);
  await view.rerender(createElement(DefinitionRevisionPanel, { change, t, mode: "confirm" }));
  assert.equal(container.querySelector(".definition-revision"), null);
});

test("同一需求的两处偏差随本次候选一次发回，上一版线索不自动带入", async () => {
  const project = createProjectStore("P"); hooks.projects.set("P",project);
  const change=changeFixture({id:"board",projectId:"P",stage:"Ready",candidateBasis:"candidate-2",revision:5,requirementKeys:["layout"]});
  const writes: Array<{comments: ReviewDraft["comments"]; candidateBasis: string}> = [];
  const reworks: number[]=[];
  mockIPC((command,args)=>{
    if (command === "get_change_review") return {candidateBasis:"candidate-2",revision:5,comments:{overall:"",requirements:{}}};
    assert.equal(command,"save_change_review");
    const input=args as typeof writes[number];
    writes.push(input);
    return {...input,revision:6};
  });
  const discuss=vi.fn(), explore=vi.fn();
  await renderComponent(<ChangeReviewEditor change={change} t={t} inline dialogOpen={false} alternatives={{discuss, explore}}
    basis={{projectId:"P",changeId:"board",stage:"Ready",candidateBasis:"candidate-2",revision:5,
      requirementKeys:["layout"],scope:[{id:"layout",content:"Layout",versions:["v21"]}],
      previous:{candidateBasis:"candidate-1",observations:[{id:"old",scene:"Before",comment:"Clue",requirement:"layout"}]}}}
    renderRequirement={()=>null} onRework={async next => {reworks.push(next.revision);}}/>);
  await userEvent.click(page.getByText("想改动约定，或尝试新方向？"));
  const another = page.getByRole("button",{name:"另开探索"});
  await userEvent.click(another);
  await userEvent.click(page.getByRole("button",{name:"讨论本次约定"}));
  assert.equal(discuss.mock.calls.length,1);
  assert.equal(explore.mock.calls.length,1);
  assert.equal(writes.length,0);
  for (const [i,comment] of ["Button disappears late","Draft jumps"].entries()) {
    await userEvent.click(page.getByRole("button",{name:"添加修改点"}));
    await userEvent.fill(page.getByRole("textbox",{name:"场景"}).nth(i),"Open board " + i);
    await userEvent.fill(page.getByRole("textbox",{name:"修改意见"}).nth(i),comment);
  }
  assert.equal((another.element() as HTMLButtonElement).disabled,true);
  await userEvent.click(page.getByRole("button",{name:t.reviewSubmitRework,exact:true}));
  await vi.waitFor(()=>assert.deepEqual(reworks,[6]));
  assert.equal(writes.length,1);
  assert.equal(writes[0]!.candidateBasis,"candidate-2");
  const points = writes[0]!.comments.observations!;
  assert.equal(points.length,2);
  assert.notEqual(points[0]!.id,points[1]!.id);
  assert.ok(points.every(p => p.original==="v21" && p.requirement==="layout"));
  assert.deepEqual(points.map(p=>p.comment),["Button disappears late","Draft jumps"]);
});
