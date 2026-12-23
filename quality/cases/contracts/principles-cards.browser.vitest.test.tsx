import { act, useState, type ComponentProps, type ReactNode } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { ChangePrincipleChoices } from "../../../apps/desktop/src/features/projects/ChangePrincipleChoices";
import { BehaviorWorkspace } from "../../../apps/desktop/src/features/behavior/BehaviorWorkspace";
import { PrincipleSortControl } from "../../../apps/desktop/src/features/behavior/PrincipleSortControl";
import type { PrincipleSort } from "../../../apps/desktop/src/features/behavior/principleSort";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import type { PrincipleRecord } from "../../../apps/desktop/src/types/semantics";

const t = locales["zh-CN"];
let container: HTMLDivElement;

beforeEach(() => {
  container = document.body.appendChild(document.createElement("div"));
});

function principle(key: string, title: string, scope: "global" | "project", application: "base" | "optional"): PrincipleRecord {
  return { key, title, content: `${title} content`, revision: 1, application,
    scope: scope === "global" ? { kind: "global" } : { kind: "project", projectId: "A" } };
}

function props(): ComponentProps<typeof BehaviorWorkspace> {
  return {
    panel: "principles", specs: null, principles: [], principleEditorKey: null, principleEditField: null,
    principleTitleDraft: "", principleContentDraft: "", principleScopeDraft: "project",
    principleApplicationDraft: "optional", savingPrinciple: false, deletingPrincipleKey: null,
    onProposeChange: vi.fn(), onOpenPrinciple: vi.fn(), onClosePrinciple: vi.fn(),
    onEditPrincipleField: vi.fn(), onCancelPrincipleEdit: vi.fn(), onSavePrinciple: vi.fn(async () => {}),
    onReclassifyPrinciple: vi.fn(async () => {}), onRemovePrinciple: vi.fn(async () => {}),
    onPrincipleScopeChange: vi.fn(), onPrincipleTitleChange: vi.fn(), onPrincipleContentChange: vi.fn(),
    onPrincipleApplicationChange: vi.fn(), onDeletingPrincipleChange: vi.fn(), t,
  };
}

async function mount(element: ReactNode) {
  await renderReact(element, { container });
}

const settle = () => act(async () => {});

function groupByLabel(label: string): HTMLElement {
  const group = [...document.querySelectorAll<HTMLElement>("[role=group]")]
    .find(candidate => candidate.getAttribute("aria-label") === label);
  if (!group) throw new Error(`Missing group: ${label}`);
  return group;
}

async function clickChoice(groupLabel: string, optionLabel: string) {
  const choice = [...groupByLabel(groupLabel).querySelectorAll("label")]
    .find(candidate => candidate.textContent?.trim() === optionLabel);
  if (!choice) throw new Error(`Missing choice: ${groupLabel} / ${optionLabel}`);
  await userEvent.click(choice);
  await settle();
}

function selectedChoice(groupLabel: string): string | undefined {
  return groupByLabel(groupLabel).querySelector('[class*="ant-segmented-item-selected"]')?.textContent?.trim();
}

function cardTitles() {
  return [...document.querySelectorAll(".principle-card__body strong")].map(node => node.textContent);
}

const catalogue = [
  principle("project-optional", "项目按需", "project", "optional"),
  principle("global-optional", "全局按需", "global", "optional"),
  principle("project-base", "项目始终", "project", "base"),
  principle("global-base", "全局始终", "global", "base"),
];

test.each([
  [{ scopeFirst: "global", applicationFirst: "base" }, ["全局始终", "全局按需", "项目始终", "项目按需"]],
  [{ scopeFirst: "project", applicationFirst: "base" }, ["项目始终", "项目按需", "全局始终", "全局按需"]],
  [{ scopeFirst: "global", applicationFirst: "optional" }, ["全局按需", "全局始终", "项目按需", "项目始终"]],
  [{ scopeFirst: "project", applicationFirst: "optional" }, ["项目按需", "项目始终", "全局按需", "全局始终"]],
] as [PrincipleSort, string[]][])("同屏卡片按已选两级的先后稳定排序", async (sort, expected) => {
  await mount(<BehaviorWorkspace {...props()} principles={catalogue} principleSort={sort} />);
  expect(cardTitles()).toEqual(expected);
  expect(document.querySelector(".principle-list__summary")?.textContent).toContain(`${t.crossProjectPrinciples} 2`);
  expect(document.querySelector(".principle-list__summary")?.textContent).toContain(`${t.currentProjectPrinciples} 2`);
  expect(document.querySelector(".principle-list__summary")?.textContent).toContain(`${t.allPrinciples} 4`);
});

test("卡片的地球与纳入方式各自只提交选定的维度", async () => {
  const base = principle("global-base", "全局始终", "global", "base");
  const reclassify = vi.fn(async () => {});
  await mount(<BehaviorWorkspace {...props()} principles={[base]} onReclassifyPrinciple={reclassify} />);
  await userEvent.click(document.querySelector<HTMLButtonElement>(".principle-card__scope")!);
  expect(reclassify).toHaveBeenLastCalledWith(base, "project", "base");
  await clickChoice(`${t.principleApplication}: 全局始终`, t.optionalPrinciple);
  expect(reclassify).toHaveBeenLastCalledWith(base, "global", "optional");
});

test("卡片保存期间禁用两项，失败时显示实际错误并恢复交互", async () => {
  const base = principle("global-base", "全局始终", "global", "base");
  await mount(<BehaviorWorkspace {...props()} principles={[base]} isPrinciplePending={() => true}
    principleErrors={{ [base.key]: new Error("保存失败：修订已过期") }} />);
  expect(document.querySelector<HTMLButtonElement>(".principle-card__scope")?.disabled).toBe(true);
  expect(groupByLabel(`${t.principleApplication}: 全局始终`).querySelectorAll("input:disabled")).toHaveLength(2);
  expect(document.querySelector(".principle-card__error")?.textContent).toContain("保存失败：修订已过期");
});

function CreationHarness({ principles }: { principles: PrincipleRecord[] }) {
  const [key, setKey] = useState<string | null>(null);
  const [field, setField] = useState<"all" | "title" | "content" | null>(null);
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [scope, setScope] = useState<"global" | "project">("project");
  const [application, setApplication] = useState<"base" | "optional">("optional");
  const reset = () => {
    setKey(null); setField(null); setTitle(""); setContent(""); setScope("project"); setApplication("optional");
  };
  return <>
    <button type="button" onClick={() => { setKey("new"); setField("all"); }}>open-new</button>
    <BehaviorWorkspace {...props()} principles={principles} principleEditorKey={key} principleEditField={field}
      principleTitleDraft={title} principleContentDraft={content} principleScopeDraft={scope}
      principleApplicationDraft={application} onClosePrinciple={reset} onCancelPrincipleEdit={reset}
      onPrincipleTitleChange={setTitle} onPrincipleContentChange={setContent}
      onPrincipleScopeChange={setScope} onPrincipleApplicationChange={setApplication} />
  </>;
}

test("创建弹窗以两个独立开关保留草稿，空白输入无 placeholder，取消重开恢复默认", async () => {
  await mount(<CreationHarness principles={[]} />);
  await userEvent.click(document.querySelector<HTMLButtonElement>("button")!);
  await settle();
  const title = document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)!;
  const content = document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${t.principleContent}"]`)!;
  expect(title.value).toBe(""); expect(content.value).toBe("");
  expect(title.hasAttribute("placeholder")).toBe(false); expect(content.hasAttribute("placeholder")).toBe(false);
  expect(selectedChoice(t.principleScope)).toBe(t.currentProjectPrinciples);
  expect(selectedChoice(t.principleApplication)).toBe(t.optionalPrinciple);

  await clickChoice(t.principleScope, t.crossProjectPrinciples);
  await clickChoice(t.principleApplication, t.basePrinciple);
  await userEvent.fill(title, "草稿标题");
  await userEvent.fill(content, "草稿正文");
  await settle();
  expect(selectedChoice(t.principleScope)).toBe(t.crossProjectPrinciples);
  expect(selectedChoice(t.principleApplication)).toBe(t.basePrinciple);
  expect(document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)?.value).toBe("草稿标题");
  expect(document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${t.principleContent}"]`)?.value).toBe("草稿正文");

  const cancel = document.querySelector<HTMLButtonElement>(`button[aria-label="${t.cancel}"]`);
  await userEvent.click(cancel!);
  await settle();
  expect(document.querySelector("[role=dialog]")).toBeNull();
  await userEvent.click(document.querySelector<HTMLButtonElement>("button")!);
  await settle();
  expect(document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)?.value).toBe("");
  expect(document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${t.principleContent}"]`)?.value).toBe("");
  expect(selectedChoice(t.principleScope)).toBe(t.currentProjectPrinciples);
  expect(selectedChoice(t.principleApplication)).toBe(t.optionalPrinciple);
});

function DetailHarness({ principles }: { principles: PrincipleRecord[] }) {
  const [key, setKey] = useState<string | null>(null);
  const [field, setField] = useState<"title" | "content" | null>(null);
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  return <BehaviorWorkspace {...props()} principles={principles} principleEditorKey={key}
    principleEditField={field} principleTitleDraft={title} principleContentDraft={content}
    onOpenPrinciple={next => {
      const principle = principles.find(item => item.key === next);
      setKey(next); setField(null);
      setTitle(principle?.title ?? ""); setContent(principle?.content ?? "");
    }}
    onEditPrincipleField={setField} onCancelPrincipleEdit={() => setField(null)}
    onPrincipleTitleChange={setTitle} onPrincipleContentChange={setContent} />;
}

test("详情直接显示标题正文与已保存分类，编辑图标紧邻各自字段", async () => {
  const base = principle("global-base", "全局始终", "global", "base");
  await mount(<DetailHarness principles={[base]} />);
  await userEvent.click(document.querySelector<HTMLButtonElement>(".principle-card__body")!);
  const dialog = document.querySelector<HTMLElement>("[role=dialog]")!;
  expect(dialog.querySelector("h2")?.textContent).toBe("全局始终");
  expect(dialog.querySelector(".principle-dialog__classification")?.textContent).toContain(t.crossProjectPrinciples);
  expect(dialog.querySelector(".principle-dialog__classification")?.textContent).toContain(t.basePrinciple);
  expect(dialog.textContent).not.toContain(t.principleTitle);
  expect(dialog.textContent).not.toContain(t.principleContent);
  expect(dialog.querySelector(`button[aria-label="${t.editPrinciple}: ${t.principleTitle}"]`)).not.toBeNull();
  expect(dialog.querySelector(`button[aria-label="${t.editPrinciple}: ${t.principleContent}"]`)).not.toBeNull();

  await userEvent.click(dialog.querySelector<HTMLButtonElement>(`button[aria-label="${t.editPrinciple}: ${t.principleTitle}"]`)!);
  await settle();
  expect(document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)?.value).toBe("全局始终");
  expect(document.querySelector(`textarea[aria-label="${t.principleContent}"]`)).toBeNull();
  await userEvent.click(document.querySelector<HTMLButtonElement>(`button[aria-label="${t.cancel}"]`)!);
  await settle();
  expect(document.querySelector("[role=dialog] h2")?.textContent).toBe("全局始终");
  expect(document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)).toBeNull();

  await userEvent.click(document.querySelector<HTMLButtonElement>(`button[aria-label="${t.editPrinciple}: ${t.principleContent}"]`)!);
  await settle();
  expect(document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${t.principleContent}"]`)?.value).toBe("全局始终 content");
  expect(document.querySelector<HTMLInputElement>(`input[aria-label="${t.principleTitle}"]`)).toBeNull();
});

function SortHarness({ onChange }: { onChange: (sort: PrincipleSort) => void }) {
  const [sort, setSort] = useState<PrincipleSort>({ scopeFirst: "global", applicationFirst: "base" });
  return <PrincipleSortControl sort={sort} onChange={value => { setSort(value); onChange(value); }} t={t} />;
}

test("排序浮层立即生效且保持打开", async () => {
  const onChange = vi.fn();
  await mount(<SortHarness onChange={onChange} />);
  await userEvent.click(document.querySelector<HTMLButtonElement>(".principle-sort__trigger")!);
  expect(document.querySelector(".principle-sort__menu")).not.toBeNull();
  await clickChoice(t.principleSortScope, t.currentProjectPrinciples);
  expect(onChange).toHaveBeenLastCalledWith({ scopeFirst: "project", applicationFirst: "base" });
  expect(document.querySelector(".principle-sort__menu")).not.toBeNull();
  await clickChoice(t.principleSortApplication, t.optionalPrinciple);
  expect(onChange).toHaveBeenLastCalledWith({ scopeFirst: "project", applicationFirst: "optional" });
  expect(document.querySelector(".principle-sort__menu")).not.toBeNull();
});

test("冻结定义按旧标识读取原原则，草稿编辑只提交新标识", async () => {
  const original = { ...principle("new-a", "原原则", "global", "optional"), legacyKey: "principle:7" };
  const added = principle("new-b", "新增原则", "project", "optional");
  const save = vi.fn();
  const props = { principles: [original, added], selectedKeys: ["principle:7"], t };
  await mount(<>
    <ChangePrincipleChoices {...props} effectiveKeys={["principle:7"]} />
    <ChangePrincipleChoices {...props} onChange={save} />
  </>);
  const [frozen, draft] = container.querySelectorAll("fieldset");
  expect(frozen!.textContent).toContain("原原则");
  expect(frozen!.textContent).not.toContain("新增原则");
  const inputs = draft!.querySelectorAll("input");
  expect(inputs[0]!.checked).toBe(true);
  await userEvent.click(inputs[1]!);
  expect(save).toHaveBeenCalledWith(["new-a", "new-b"]);
  await userEvent.click(inputs[0]!);
  expect(save).toHaveBeenLastCalledWith([]);
});
