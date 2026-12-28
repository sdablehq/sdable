import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page } from "vitest/browser";
import { CreationMaterials } from "../projects/CreationMaterials";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { emptyCatalog, ProjectWork, type Work } from "./work";
import { WorkProperties } from "./WorkObject";
import { WorkLinks } from "./WorkLinks";
import { ProjectWorkProvider, workMarkdown } from "./WorkMention";
import "../../styles/app.scss";
import "./work.scss";

afterEach(async () => {
  await cleanup();
});

const space = {
  id: "s",
  title: "首页",
  owner: "p",
  pinned: false,
  archived: false,
  waiting: false,
  needsInput: false,
  created: 1,
  lastHuman: 1,
  lastNote: null,
  assignable: false,
  running: false,
  sessions: 1,
  notes: 0,
};
const variant = { ...space, id: "b", title: "搜索" };
const trial = {
  id: "x",
  title: "双栏",
  source: "t",
  revision: 1,
  created: 1,
  space: "",
  finished: null,
  versions: [
    {
      id: "v",
      artifact: "a",
      number: 2,
      title: "设计",
      kind: "web" as const,
      entry: "index.html",
      source: "t",
      created: 1,
      retained: true,
      final: true,
      available: true,
    },
  ],
};
const target = { id: "change:1", title: "重做搜索", stage: "Draft" as const, pending: false, running: false };
const button = (name: string) => page.getByRole("button", { name, exact: true });
function fixture(): Work {
  return {
    project: "one",
    zh: true,
    loading: false,
    error: false,
    recent: [],
    current: { shelf: "sky" },
    index: {
      spaces: [space, variant, { ...space, id: "past", title: "存档", archived: true }],
      links: [],
      profiles: [],
    },
    catalog: {
      ...emptyCatalog,
      experiments: [trial],
      changes: [target],
      conversations: [{ id: "t", title: "搜索讨论", space: "b", pending: false, running: false }],
      changeSpaces: [{ change: target.id, space: "b" }],
      experimentSpaces: [{ experiment: "x", space: "s" }],
      references: [{ experiment: "x", version: "v", change: target.id }],
      changeSources: [{ change: target.id, session: "t" }],
      priorSpaces: [{ kind: "change", id: target.id, space: "s" }],
    },
    go: vi.fn(),
    open: vi.fn(),
    retry: vi.fn(),
    save: vi.fn().mockResolvedValue("ok"),
  };
}

test("moving a change compares its old space and keeps the source and cross-space original navigable", async () => {
  const work = fixture();
  await render(
    <ProjectWork.Provider value={work}>
      <WorkProperties kind="change" id={target.id} />
      <WorkLinks kind="change" id={target.id} />
    </ProjectWork.Provider>,
  );
  const source = page.getByRole("link", { name: "搜索讨论" });
  const icon = source.element().querySelector("svg")!;
  expect(getComputedStyle(icon).color).not.toBe(getComputedStyle(source.element()).color);
  await source.click();
  await page.getByRole("link", { name: "设计 · V2" }).click();
  expect(work.open).toHaveBeenCalledWith("conversation", "t");
  expect(work.open).toHaveBeenCalledWith("artifact", "v");
  await button("关联").click();
  await button("历史关联").click();
  await button("首页").click();
  expect(work.open).toHaveBeenCalledWith("space", "s");
  expect(work.save).not.toHaveBeenCalled();
  await button("关联").click();
  await button("移至其他空间").click();
  await expect.element(button("存档")).not.toBeInTheDocument();
  await button("首页").click();
  expect(work.save).toHaveBeenCalledExactlyOnceWith({
    kind: "setRelation",
    change: target.id,
    from: "b",
    space: "s",
    linked: true,
  });
});

test("the space picker moves existing work without creating direct change-experiment links", async () => {
  const work = fixture();
  await render(
    <ProjectWork.Provider value={work}>
      <WorkLinks kind="space" id="b" />
    </ProjectWork.Provider>,
  );
  await button("关联").click();
  await button("移入实验").click();
  await page.getByRole("button", { name: /双栏.*移自/ }).click();
  expect(work.save).toHaveBeenCalledExactlyOnceWith({
    kind: "setRelation",
    experiment: "x",
    from: "s",
    space: "b",
    linked: true,
  });
});

test("a document outside a project keeps work labels without navigation", async () => {
  await render(<MarkdownView content="[旧标题](sdable-change:abc)" />);
  expect(document.querySelector(".markdown-content")?.textContent).toBe("旧标题");
  expect(document.querySelector(".markdown-content a, .work-reference")).toBeNull();
});

test("inline references resolve project IDs, never labels or arbitrary URLs", async () => {
  const work = fixture();
  const text =
    workMarkdown({ kind: "change", id: target.id, title: "旧标题" }) +
    " [外部](sdable-change:missing) [无效](sdable-experiment:%FF)";
  await render(
    <ProjectWorkProvider value={work}>
      <MarkdownView content={text} />
    </ProjectWorkProvider>,
  );
  await page.getByRole("link", { name: target.title }).click();
  expect(work.open).toHaveBeenCalledExactlyOnceWith("change", target.id);
  expect(document.querySelectorAll(".work-reference")).toHaveLength(1);
  expect(document.querySelector(".markdown-content")?.textContent).toContain("外部 无效");
  expect(work.save).not.toHaveBeenCalled();
});

test("a version only lists changes using that exact version", async () => {
  const work = fixture();
  const other = { ...target, id: "change:2", title: "重做首页" };
  work.catalog.changes.push(other);
  work.catalog.references.push({ experiment: "x", version: "older", change: other.id });
  await render(
    <ProjectWork.Provider value={work}>
      <WorkProperties kind="experiment" id="x" version="v" />
      <WorkLinks kind="experiment" id="x" version="v" />
    </ProjectWork.Provider>,
  );
  await expect.element(page.getByRole("link", { name: other.title })).not.toBeInTheDocument();
  await button("关联").click();
  await button("查看引用变更").click();
  await expect.element(button(other.title)).not.toBeInTheDocument();
  await button(target.title).click();
  expect(work.open).toHaveBeenCalledExactlyOnceWith("change", target.id);
});

test("the material picker prioritizes the selected space and pins a version from another space without moving it", async () => {
  const work = fixture();
  const remote = { ...trial.versions[0]!, manifest: "remote" };
  const local = { ...remote, title: "本地方案", id: "local", manifest: "local", created: 0 };
  work.catalog.experiments.push({ ...trial, id: "second", versions: [local] });
  work.catalog.experimentSpaces.push({ experiment: "second", space: "b" });
  const update = vi.fn();
  await render(
    <ProjectWork.Provider value={work}>
      <CreationMaterials project={work.project} zh space="b" versions={[remote, local]} value={undefined} update={update} openPicker />
    </ProjectWork.Provider>,
  );
  expect(document.querySelector(".material-picker button")?.textContent).toContain("本地方案");
  await page.getByRole("searchbox", { name: "搜索定稿" }).fill("首页");
  await page.getByRole("button", { name: /设计.*首页/ }).click();
  expect(update).toHaveBeenCalledExactlyOnceWith([{ version: "v", manifest: "remote" }]);
  expect(work.save).not.toHaveBeenCalled();
});
