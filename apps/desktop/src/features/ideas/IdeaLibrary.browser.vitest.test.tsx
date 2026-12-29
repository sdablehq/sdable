import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { cleanup, render } from "vitest-browser-react/pure";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { ProjectIdeas } from "./IdeaLibrary";
import type { Library } from "./data";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

function sample(): Library {
  return {
    points: ["暂时不开放配色", "保留其他建议", "允许自定义模型"].map((body, i) => ({
      id: "p" + i,
      session: i === 2 ? "other" : "s",
      sessionTitle: "方案讨论",
      body,
      revision: 1,
      created: 10000,
      prior: [],
      sources: [{ event: "m", speaker: "user", revision: 1 }],
      recorder: "Human",
      topics: i === 0 ? ["t"] : [],
      related: [],
    })),
    topics: [
      {
        id: "t",
        title: "外部扩展",
        summary: "保持兼容",
        revision: 2,
        prior: [{ title: "配色", summary: "早期设想" }],
        members: ["p0"],
      },
    ],
    work: [{ kind: "experiment", id: "e", title: "配色原型" }],
    discrete: ["p1"],
    status: [],
    independent: false,
  };
}

function mock(data: Library) {
  const writes = vi.fn();
  mockIPC(
    (command, payload) => {
      const args = payload as { kind?: string; action?: unknown };
      if (command === "read_project_ideas") {
        if (args.kind === "messages")
          return { messages: [{ event: "m", revision: 1, speaker: "user", text: "今天暂时不开放配色" }], next: null };
        return structuredClone(data);
      }
      if (command === "update_project_ideas" || command === "retry_observe") {
        writes(payload);
        return null;
      }
      throw new Error(command);
    },
    { shouldMockEvents: true },
  );
  return writes;
}

const button = (name: string) => page.getByRole("button", { name, exact: true });
const ideaAnimations = () =>
  document
    .querySelector(".idea-tree")!
    .getAnimations({ subtree: true })
    .filter((a) => a.id.startsWith("idea-"));

function workspace(width = "970px") {
  return render(
    <div style={{ width, height: "620px" }}>
      <ChatWorkspace
        embedded
        scope="global"
        changeContext={null}
        title="计划"
        chatLabel="对话"
        backNavigation={null}
        viewTabs={null}
        lifecycle="established"
        sessionViews={["definition-plan", "ideas"]}
        ideaScope={{ project: "test", session: "s", zh: true }}
        archiveDisabled={false}
        archiveLabel="归档"
        onArchive={() => {}}
      >
        <input aria-label="草稿" />
      </ChatWorkspace>
    </div>,
  );
}

test("idea tabs preserve the composer, scope ideas to this conversation and keep point details compact", async () => {
  const library = sample();
  const writes = mock(library);
  await workspace();
  const ideas = page.getByRole("tab", { name: "想法" });
  const work = page.getByRole("tab", { name: "会话与关联" });
  await expect.element(ideas).toHaveAttribute("aria-selected", "true");
  expect(ideas.element().getBoundingClientRect().left).toBeLessThan(work.element().getBoundingClientRect().left);
  await expect.element(page.getByText("保留其他建议")).toBeVisible();
  await work.click();
  await expect.element(page.getByText("配色原型")).toBeVisible();
  const input = page.getByLabelText("草稿");
  await input.fill("正在输入");
  await page.getByRole("tab", { name: "想法" }).click();
  await expect.element(page.getByText("保留其他建议")).toBeVisible();
  expect(document.body.textContent).not.toContain("允许自定义模型");
  await expect.element(button("暂时不开放配色")).toBeVisible();
  await button("外部扩展").click();
  await expect.element(button("暂时不开放配色")).not.toBeInTheDocument();
  await button("外部扩展").click();
  await button("暂时不开放配色").click();
  await expect.element(button("回到原文")).toBeVisible();
  expect(document.querySelector("dialog blockquote, dialog select, dialog textarea")).toBeNull();
  await button("更多操作").click();
  await button("移出方向 · 外部扩展").click();
  await vi.waitFor(() =>
    expect(writes).toHaveBeenCalledWith(
      expect.objectContaining({
        projectId: "test",
        sessionId: "s",
        action: { kind: "membership", members: ["p0"], topic: "t", linked: false },
      }),
    ),
  );
  await input.fill("继续输入");
  library.points[1]!.body = "另一项想法";
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(page.getByText("另一项想法")).toBeVisible();
  expect(document.activeElement).toBe(input.element());
  await page.getByRole("tab", { name: "会话与关联" }).click();
  await expect.element(button("归档")).toBeVisible();
  await expect.element(input).toHaveValue("继续输入");
});

test("session tree keeps independent ideas first and searchable even after folding a topic", async () => {
  const data = sample();
  const texts = [
    "以后可以开放第三方扩展",
    "用引用次数观察想法的后续进展",
    "直接执行也可以自动创建独立工作区",
    "让用户在设置中选择默认执行方式",
    "严格模式保留完整的交付流程",
    "想法可以独立存在",
    "一个想法可以关联多个讨论方向",
    "标题与摘要随讨论更新，保留历史版本",
    "主 Agent 在下一轮补漏",
    "仅观察讨论与草拟会话",
  ];
  data.points = texts.map((body, i) => ({
    ...data.points[0]!,
    body,
    id: "item" + i,
    topics: i < 2 ? [] : [i < 5 ? "a" : i < 8 ? "b" : "c"],
  }));
  data.topics = ["Agent 执行模式", "Topic 与 Point 建模", "独立观察"].map((title, i) => {
    const id = ["a", "b", "c"][i]!;
    return {
      ...data.topics[0]!,
      id,
      title,
      members: data.points.filter((p) => p.topics.includes(id)).map((p) => p.id),
    };
  });
  mock(data);
  await workspace();
  const loose = button(texts[0]!);
  const heading = button(data.topics[0]!.title);
  const child = button(texts[2]!);
  await expect.element(child).toBeVisible();
  const bounds = (row: ReturnType<typeof button>) => row.element().querySelector("span")!.getBoundingClientRect();
  expect(bounds(loose).top).toBeLessThan(bounds(heading).top);
  expect(bounds(loose).left).toBeLessThan(bounds(child).left);
  expect(bounds(child).top - bounds(heading).top).toBeLessThanOrEqual(30);
  const rail = document.querySelector(".idea-side")!;
  expect(rail.scrollWidth).toBeLessThanOrEqual(rail.clientWidth);
  expect(rail.textContent).not.toMatch(/本次讨论|整个项目|尚未归组|当前 Agent 记录|待主 Agent 补漏/);
  await heading.click();
  await button("搜索想法与方向").click();
  await page.getByRole("searchbox").fill("工作区");
  await expect.element(child).toBeVisible();
  await expect.element(loose).not.toBeInTheDocument();
  await heading.click();
  await page.getByRole("searchbox").fill("严格模式");
  await expect.element(button(texts[4]!)).toBeVisible();
  await page.getByRole("searchbox").fill("");
  await expect.element(heading).toHaveAttribute("aria-expanded", "false");
  await expect.element(loose).toBeVisible();
  await heading.click();
  await button("编辑与历史 · Agent 执行模式").click();
  await expect.element(page.getByLabelText("方向名称")).toHaveValue("Agent 执行模式");
});

test("only new ideas light up and existing ideas move into a new topic without replaying", async ({
  onTestFinished,
}) => {
  const html = document.documentElement;
  const prior = html.getAttribute("data-reduced-motion");
  onTestFinished(() => {
    if (prior === null) html.removeAttribute("data-reduced-motion");
    else html.setAttribute("data-reduced-motion", prior);
  });
  html.dataset.reducedMotion = "false";
  const data = sample();
  mock(data);
  await workspace();
  await expect.element(button("保留其他建议")).toBeVisible();
  expect(ideaAnimations()).toHaveLength(0);
  await page.getByLabelText("草稿").fill("继续讨论");
  const point = { ...data.points[1]!, id: "fresh", body: "工作区可以独立创建" };
  data.points.unshift(point);
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button(point.body)).toBeInTheDocument();
  expect(ideaAnimations().filter((a) => a.id === "idea-light")).toHaveLength(1);
  ideaAnimations().forEach((a) => a.finish());
  const from = button(point.body).element().getBoundingClientRect();
  point.topics = ["new"];
  data.points[2]!.topics = ["new"];
  data.topics.unshift({ ...data.topics[0]!, id: "new", title: "执行方式", members: ["fresh", "p1"] });
  await emit("sdable-ideas-updated", { projectId: "test" });
  const heading = button("执行方式");
  await expect.element(heading).toBeInTheDocument();
  const animations = ideaAnimations();
  expect(animations.filter((a) => a.id === "idea-star")).toHaveLength(1);
  expect(animations.filter((a) => a.id === "idea-strokes")).toHaveLength(1);
  expect(animations.some((a) => a.id === "idea-light")).toBe(false);
  const leaf = button(point.body).element().closest(".idea-leaf")!;
  const move = leaf.getAnimations().find((a) => a.id === "idea-move")!;
  move.pause();
  move.currentTime = 0;
  expect(button(point.body).element().getBoundingClientRect().left).toBeCloseTo(from.left);
  expect(button(point.body).element().getBoundingClientRect().top).toBeCloseTo(from.top);
  animations.forEach((a) => a.finish());
  expect(button(point.body).element().getBoundingClientRect().left).toBeGreaterThan(from.left);
  expect(document.activeElement).toBe(page.getByLabelText("草稿").element());
  await heading.click();
  await heading.click();
  await button("搜索想法与方向").click();
  await page.getByRole("searchbox").fill("其他");
  await page.getByRole("searchbox").fill("");
  await expect.element(button(point.body)).toBeVisible();
  expect(ideaAnimations()).toHaveLength(0);
  await page.getByRole("tab", { name: "会话与关联" }).click();
  data.points.unshift({ ...point, id: "away", body: "离开时记下", topics: [] });
  await emit("sdable-ideas-updated", { projectId: "test" });
  await vi.waitFor(() => expect(document.querySelector(".idea-tree")?.textContent).toContain("离开时记下"));
  await page.getByRole("tab", { name: "想法" }).click();
  await expect.element(button("离开时记下")).toBeVisible();
  expect(ideaAnimations()).toHaveLength(0);
  const batch = ["回来后新增", "保留原始引用", "按需开启独立观察"];
  data.points.unshift(...batch.map((body, i) => ({ ...point, id: "back-" + i, body, topics: [] })));
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button("回来后新增")).toBeInTheDocument();
  const timing = (body: string, id: string) => {
    const row = button(body).element().closest(".idea-leaf")!;
    return row
      .getAnimations({ subtree: true })
      .find((a) => a.id === id)
      ?.effect?.getTiming().delay;
  };
  expect(batch.map((body) => timing(body, "idea-light"))).toEqual([0, 180, 360]);
  expect(batch.map((body) => timing(body, "idea-text"))).toEqual([65, 65, 65]);
  expect(ideaAnimations().filter((a) => a.id === "idea-light")).toHaveLength(batch.length);
  ideaAnimations().forEach((a) => a.finish());
  html.dataset.reducedMotion = "true";
  data.points.unshift({ ...point, id: "quiet", body: "只记下结果", topics: [] });
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button("只记下结果")).toBeVisible();
  expect(ideaAnimations()).toHaveLength(0);
});

test("standalone points keep their position during selection and move under the new topic after grouping", async () => {
  const data = sample();
  data.topics = [];
  data.points[0]!.topics = [];
  const writes = mock(data);
  await workspace();
  await page.getByRole("tab", { name: "想法" }).click();
  const point = button("暂时不开放配色");
  await expect.element(point).toBeVisible();
  const before = point.element().getBoundingClientRect();
  await page.getByRole("checkbox", { name: "选择 暂时不开放配色" }).click();
  expect(point.element().getBoundingClientRect().top).toBe(before.top);
  await page.getByRole("checkbox", { name: "选择 保留其他建议" }).click();
  await button("整理所选 · 2").click();
  await page.getByLabelText("方向名称").fill("备选方案");
  data.topics = [{ ...sample().topics[0]!, title: "备选方案", members: ["p0", "p1"] }];
  data.points[0]!.topics = ["t"];
  data.points[1]!.topics = ["t"];
  await button("新建方向").click();
  await expect.element(button("备选方案")).toBeVisible();
  expect(writes).toHaveBeenCalledWith(
    expect.objectContaining({
      action: expect.objectContaining({ kind: "topic", title: "备选方案", members: ["p0", "p1"] }),
    }),
  );
  await vi.waitFor(() => expect(point.element().getBoundingClientRect().left).toBeGreaterThan(before.left));
});

test("manual capture opens a single textbox and does not copy a source", async () => {
  const writes = mock(sample());
  await workspace();
  await page.getByRole("tab", { name: "想法" }).click();
  await button("记下想法").click();
  expect(document.querySelectorAll("dialog textarea")).toHaveLength(1);
  await page.getByRole("textbox", { name: "想法", exact: true }).fill("配色暂缓");
  await button("记下").click();
  await vi.waitFor(() =>
    expect(writes).toHaveBeenCalledWith(
      expect.objectContaining({
        action: {
          kind: "capture",
          points: [{ body: "配色暂缓", sources: [], topics: [] }],
        },
      }),
    ),
  );
});

test("project ideas expose other sessions, search and revision history", async () => {
  mock(sample());
  await render(<ProjectIdeas project="p" zh />);
  await expect.element(page.getByText("允许自定义模型")).toBeVisible();
  await page.getByRole("searchbox").fill("外部");
  expect(document.body.textContent).not.toContain("允许自定义模型");
  await page.getByText("外部扩展").click();
  await button("编辑与历史 · v2").click();
  await expect.element(page.getByText("早期设想")).toBeVisible();
  await userEvent.keyboard("{Escape}");
  await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
});

test("an unavailable Observe runtime makes the pause visible and work refreshes independently", async () => {
  const data = sample();
  data.independent = true;
  data.available = false;
  data.status = [{ state: "pending", count: 2 }];
  mock(data);
  await workspace();
  const work = page.getByRole("tab", { name: "会话与关联" });
  const ideas = page.getByRole("tab", { name: "想法" });
  await expect.element(ideas).toHaveAttribute("aria-description", "想法记录已暂停");
  expect(ideas.element().textContent).toBe("");
  await expect.element(page.getByText("请检查 Agent 连接和 Observe 配置。")).not.toBeInTheDocument();
  await ideas.click();
  await expect.element(page.getByText("请检查 Agent 连接和 Observe 配置。")).toBeVisible();
  await work.click();
  data.work[0]!.title = "新的实验";
  await emit("sdable-exploration-updated", { projectId: "test" });
  await expect.element(page.getByText("新的实验")).toBeVisible();
  data.available = true;
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(ideas).toHaveAttribute("data-alert", "false");
  await expect.element(button("继续观察")).not.toBeInTheDocument();
});

test("both tabs share a compact top-right frame that grows without shifting the conversation", async ({
  onTestFinished,
}) => {
  const width = window.innerWidth;
  const height = window.innerHeight;
  onTestFinished(() => page.viewport(width, height));
  await page.viewport(1024, 720);
  const data = sample();
  const source = data.points[1]!;
  data.points = [];
  data.topics = [];
  mock(data);
  await workspace();
  await expect.element(button("记下想法")).toBeVisible();
  await expect.element(button("关联")).not.toBeInTheDocument();
  await expect.element(button("展开想法")).not.toBeInTheDocument();
  await expect.element(page.getByRole("searchbox")).not.toBeInTheDocument();
  const frame = page.getByRole("complementary", { name: "Session actions" }).element();
  const content = document.querySelector(".chat-workspace__content")!;
  const conversation = document.querySelector(".chat-workspace__conversation")!.getBoundingClientRect();
  const original = content.getBoundingClientRect();
  const empty = frame.getBoundingClientRect();
  expect(empty.height).toBeLessThan(48);
  expect(button("记下想法").element().getBoundingClientRect().top).toBeCloseTo(
    page.getByRole("tab", { name: "想法" }).element().getBoundingClientRect().top,
    0,
  );
  expect(empty.width).toBeLessThanOrEqual(170);
  expect(empty.top - conversation.top).toBeLessThanOrEqual(16);
  expect(conversation.right - empty.right).toBeLessThanOrEqual(16);
  expect(original.right).toBeLessThanOrEqual(empty.left);
  expect(original.width).toBeGreaterThan(conversation.width * 0.8);
  data.points = [{ ...source, body: "记录第一条想法" }];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button("记录第一条想法")).toBeVisible();
  await expect.element(button("搜索想法与方向")).toBeVisible();
  await expect.element(button("关联")).toHaveAttribute("aria-pressed", "true");
  const first = frame.getBoundingClientRect();
  expect(first.height).toBeGreaterThan(empty.height);
  expect(first.height).toBeLessThan(130);
  data.points = Array.from({ length: 40 }, (_, i) => ({
    ...source,
    id: "item" + i,
    body: "第" + i + "条想法需要保留完整原文以便以后查找",
  }));
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button(data.points[0]!.body)).toBeVisible();
  const full = frame.getBoundingClientRect();
  expect(full.height).toBeGreaterThan(first.height);
  expect(full.height).toBeLessThan(conversation.height * 0.7);
  const panel = page.getByRole("tabpanel").element();
  expect(panel.scrollHeight).toBeGreaterThan(panel.clientHeight);
  expect(panel.scrollWidth).toBeLessThanOrEqual(panel.clientWidth);
  const tabs = page.getByRole("tablist").element();
  const top = tabs.getBoundingClientRect().top;
  panel.scrollTop = panel.scrollHeight;
  expect(panel.scrollTop).toBeGreaterThan(0);
  expect(tabs.getBoundingClientRect().top).toBe(top);
  await page.getByRole("tab", { name: "会话与关联" }).click();
  await expect.element(button("归档")).toBeVisible();
  const work = frame.getBoundingClientRect();
  for (const rect of [first, full, work]) {
    expect(rect.left).toBe(empty.left);
    expect(rect.top).toBe(empty.top);
    expect(rect.width).toBe(empty.width);
  }
  expect(work.height).toBeLessThan(full.height);
  expect(content.getBoundingClientRect().width).toBe(original.width);
  expect(content.getBoundingClientRect().left).toBe(original.left);
});

test("compact conversation keeps the tab targets inside the rail and Escape restores focus", async () => {
  mock(sample());
  await workspace("510px");
  const open = button("Session actions");
  await expect.element(open).toBeVisible();
  if (open.element().getAttribute("aria-expanded") === "false") await open.click();
  const tab = page.getByRole("tab", { name: "想法" });
  const panel = page.getByRole("complementary", { name: "Session actions" });
  await expect.element(tab).toBeVisible();
  expect(panel.element().clientWidth).toBeLessThanOrEqual(180);
  expect(panel.element().clientHeight).toBeLessThan(260);
  await expect.element(tab).toHaveAttribute("aria-selected", "true");
  await tab.click();
  await expect.element(page.getByText("保留其他建议")).toBeVisible();
  expect(panel.element().scrollWidth).toBeLessThanOrEqual(panel.element().clientWidth);
  await userEvent.keyboard("{Escape}");
  await expect.element(open).toHaveFocus();
  await expect.element(open).toHaveAttribute("aria-expanded", "false");
  await expect.element(tab).not.toBeInTheDocument();
});

test("expanded ideas overlay keeps the chat and draft in place and supports sequential previews", async ({
  onTestFinished,
}) => {
  const width = window.innerWidth;
  const height = window.innerHeight;
  onTestFinished(() => page.viewport(width, height));
  await page.viewport(1024, 720);
  const data = sample();
  const longText = "保留其他建议，即使一条想法在讨论中被推翻，也应该允许用户继续回看它最初的表达。";
  data.points[1]!.body = longText;
  mock(data);
  await workspace();
  const draft = page.getByLabelText("草稿");
  await draft.fill("继续刚才的想法");
  await expect.element(button(longText)).toBeVisible();
  const frame = page.getByRole("complementary", { name: "Session actions" }).element();
  const rect = () => frame.getBoundingClientRect();
  const chat = () => document.querySelector(".chat-workspace__content")!.getBoundingClientRect().toJSON();
  const before = rect();
  const oldChat = chat();
  await button("展开想法").click();
  await vi.waitFor(() => expect(rect().width).toBeCloseTo(308, 0));
  expect(rect().right).toBe(before.right);
  expect(rect().left).toBeLessThan(before.left);
  expect(chat()).toEqual(oldChat);
  const first = button(longText);
  await first.hover();
  const tip = page.getByRole("tooltip");
  await expect.element(tip).toHaveTextContent(longText);
  await tip.hover();
  await userEvent.keyboard("{Escape}");
  await expect.element(tip).not.toBeInTheDocument();
  (first.element() as HTMLElement).focus();
  await userEvent.keyboard(" ");
  await expect.element(tip).toBeVisible();
  await userEvent.keyboard("{ArrowDown}");
  await expect.element(tip).toHaveTextContent("暂时不开放配色");
  await userEvent.keyboard("{Escape}{Escape}");
  await expect.element(button("展开想法")).toBeVisible();
  await button("展开想法").click();
  await draft.click();
  await vi.waitFor(() => expect(rect().width).toBeCloseTo(before.width, 0));
  await expect.element(draft).toHaveValue("继续刚才的想法");
  await expect.element(draft).toHaveFocus();
});

test("a continuation lights the folded root, stays searchable and can be detached from its direct parent", async ({
  onTestFinished,
}) => {
  const old = document.documentElement.dataset.reducedMotion;
  document.documentElement.dataset.reducedMotion = "false";
  onTestFinished(() => {
    if (old === undefined) delete document.documentElement.dataset.reducedMotion;
    else document.documentElement.dataset.reducedMotion = old;
  });
  const data = sample();
  const start = { ...data.points[1]!, body: "同一个想法可以持续推进", position: 1 };
  const child = {
    ...start,
    id: "follow",
    parent: start.id,
    position: 2,
    body: "在原来的灯泡上提示新的进展",
    sources: [{ ...start.sources[0]!, speaker: "agent" as const }],
  };
  const end = { ...start, id: "last", parent: child.id, position: 3, body: "折叠时只点亮最初的想法" };
  data.points = [start];
  data.topics = [];
  const writes = mock(data);
  await workspace();
  const root = button(start.body);
  await expect.element(root).toBeVisible();
  data.points = [end, child, start];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(root).toHaveAttribute("aria-expanded", "false");
  expect(root.element().querySelector("small")?.textContent).toBe("3");
  expect(ideaAnimations().map((a) => a.id)).toEqual(["idea-light"]);
  await expect.element(button(end.body)).not.toBeInTheDocument();
  await button("搜索想法与方向").click();
  await page.getByRole("searchbox").fill("最初");
  await expect.element(button(end.body)).toBeVisible();
  await userEvent.keyboard("{Escape}");
  await expect.element(page.getByRole("searchbox")).not.toBeInTheDocument();
  await expect.element(root).toHaveAttribute("aria-expanded", "false");
  await root.click();
  await expect.element(button(end.body)).toBeVisible();
  expect(button(child.body).element().getBoundingClientRect().left).toBe(
    button(end.body).element().getBoundingClientRect().left,
  );
  const rail = page.getByRole("complementary", { name: "Session actions" });
  expect(rail.element().scrollWidth).toBeLessThanOrEqual(rail.element().clientWidth);
  await expect.element(button("想法与出处 · " + start.body)).toBeInTheDocument();
  await button("全部收起").click();
  await expect.element(button(child.body)).not.toBeInTheDocument();
  await button("平铺").click();
  expect(root.element().getBoundingClientRect().top).toBeLessThan(
    button(child.body).element().getBoundingClientRect().top,
  );
  await button("来源").click();
  await button("Agent 1").click();
  await expect.element(button(child.body)).not.toBeInTheDocument();
  await expect.element(button(end.body)).toBeVisible();
  await button("关联").click();
  await button("全部展开").click();
  await button(end.body).click();
  await page.getByText("前文 · 2").click();
  await expect.element(page.getByRole("dialog").getByRole("button", { name: start.body })).toBeVisible();
  await button("更多操作").click();
  await button("解除接续").click();
  expect(writes).toHaveBeenCalledWith(
    expect.objectContaining({ action: { kind: "reparent", point: end.id, revision: 1, parent: null } }),
  );
});

test("a direct note can join a topic, opens read-only and has no source button", async () => {
  const data = sample();
  const writes = mock(data);
  await workspace();
  await button("记下想法").click();
  await page.getByLabelText("关联方向").selectOptions("外部扩展");
  await page.getByRole("textbox", { name: "想法", exact: true }).fill("手写记录");
  data.points.unshift({ ...data.points[0]!, id: "new", body: "手写记录", sources: [] });
  await button("记下").click();
  await vi.waitFor(() =>
    expect(writes).toHaveBeenCalledWith(
      expect.objectContaining({
        action: { kind: "capture", points: [{ body: "手写记录", sources: [], topics: ["t"] }] },
      }),
    ),
  );
  await button("手写记录").click();
  await expect.element(button("回到原文")).not.toBeInTheDocument();
  expect(document.querySelector("dialog textarea")).toBeNull();
  await button("更多操作").click();
  await button("编辑想法").click();
  await page.getByLabelText("想法正文").fill("修订内容");
  await button("保存修正").click();
  expect(writes).toHaveBeenCalledWith(
    expect.objectContaining({ action: { kind: "correct", body: "修订内容", point: "new", revision: 1 } }),
  );
});

test("flat view saves several manual adjustments in one request and returns to linked view", async () => {
  const data = sample();
  const first = { ...data.points[1]!, position: 1, body: "如果这个想法有了后续，就在原来的灯泡上提示一次" };
  const next = { ...first, id: "next", position: 2, body: "展开后显示原话" };
  const last = { ...first, id: "last", parent: first.id, position: 3, body: "独立讨论搜索" };
  data.points = [last, next, first];
  data.topics = [];
  const writes = mock(data);
  await workspace();
  await button(first.body).hover();
  const tip = page.getByRole("tooltip");
  await expect.element(tip).toHaveTextContent(first.body);
  await button("查看想法").click();
  await expect.element(page.getByRole("dialog")).toBeVisible();
  await button("关闭").click();
  await button("平铺").click();
  await button("调整关联").click();
  const pick = page.getByLabelText("调整关联 · " + next.body);
  (pick.element() as HTMLSelectElement).focus();
  await pick.selectOptions("接续 #1");
  await page.getByLabelText("调整关联 · " + last.body).selectOptions("独立显示");
  await button("保存关联").click();
  await expect.element(button("关联")).toHaveAttribute("aria-pressed", "true");
  expect(writes).toHaveBeenCalledTimes(1);
  expect(writes).toHaveBeenCalledWith(
    expect.objectContaining({
      action: {
        actions: [
          { kind: "reparent", point: next.id, revision: 1, parent: first.id },
          { kind: "reparent", point: last.id, revision: 1, parent: null },
        ],
      },
    }),
  );
});

test("an empty ideas tab stays quiet while waiting and reveals recovery only from the bulb", async () => {
  const data = sample();
  data.points = [];
  data.independent = true;
  data.available = true;
  data.status = [{ state: "pending", count: 1 }];
  const calls = mock(data);
  await workspace();
  const work = page.getByRole("tab", { name: "会话与关联" });
  const ideas = page.getByRole("tab", { name: "想法" });
  const panel = page.getByRole("tabpanel", { name: "想法" });
  await expect.element(button("记下想法")).toBeVisible();
  expect(panel.element().textContent).toBe("");
  expect(work.element().hasAttribute("aria-description")).toBe(false);
  const height = page.getByRole("complementary").element().getBoundingClientRect().height;
  data.status = [{ state: "failed", count: 1 }];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(ideas).toHaveAttribute("aria-description", "重新提取想法");
  expect(work.element().hasAttribute("aria-description")).toBe(false);
  await expect.element(button("重新提取想法")).not.toBeInTheDocument();
  expect(panel.element().textContent).toBe("");
  expect(page.getByRole("complementary").element().getBoundingClientRect().height).toBe(height);
  await button("记下想法").click();
  await expect.element(page.getByRole("dialog")).toBeVisible();
  await button("关闭").click();
  await ideas.click();
  await expect.element(button("重新提取想法")).toBeVisible();
  expect(document.querySelector(".idea-recovery")?.textContent).toBe("重新提取想法");
  await userEvent.keyboard("{Escape}");
  await expect.element(button("重新提取想法")).not.toBeInTheDocument();
  await ideas.click();
  await button("重新提取想法").click();
  expect(calls).toHaveBeenCalledWith({ projectId: "test", sessionId: "s" });
  data.status = [];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(ideas).toHaveAttribute("data-alert", "false");
  await expect.element(button("重新提取想法")).not.toBeInTheDocument();
});

test("removing the last point clears the previous search for the next arrival", async () => {
  const data = sample();
  const only = data.points[1]!;
  data.points = [only];
  mock(data);
  await workspace();
  await button("平铺").click();
  await button("搜索想法与方向").click();
  await page.getByRole("searchbox").fill("建议");
  data.points = [];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(page.getByRole("searchbox")).not.toBeInTheDocument();
  data.points = [{ ...only, id: "fresh", body: "采用新的方向" }];
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button("采用新的方向")).toBeVisible();
  await expect.element(button("关联")).toHaveAttribute("aria-pressed", "true");
});

test("the ideas tab shows one update dot away from the tree and clears it on return", async () => {
  const data = sample();
  data.independent = true;
  data.available = true;
  mock(data);
  await workspace();
  const ideas = page.getByRole("tab", { name: "想法" });
  await expect.element(button("保留其他建议")).toBeVisible();
  await page.getByRole("tab", { name: "会话与关联" }).click();
  data.topics[0]!.title = "调整后的方向";
  data.topics[0]!.revision++;
  data.observing = true;
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(ideas).toHaveAttribute("aria-description", "想法有更新");
  expect(ideas.element().textContent).toBe("");
  expect(ideas.element().querySelector(".idea-eye")).toBeNull();
  expect(getComputedStyle(ideas.element(), "::after").width).toBe("5px");
  await ideas.click();
  await expect.element(ideas).toHaveAttribute("data-updated", "false");
  await expect.element(ideas).toHaveAttribute("aria-description", "正在整理想法");
});

test("the eye follows active turns for this session only and never a pending queue", async ({ onTestFinished }) => {
  const data = sample();
  data.points = [];
  data.independent = true;
  data.available = true;
  data.status = [{ state: "pending", count: 1 }];
  mock(data);
  await workspace();
  const ideas = page.getByRole("tab", { name: "想法" });
  const rail = page.getByRole("complementary");
  await expect.element(button("记下想法")).toBeVisible();
  const bounds = rail.element().getBoundingClientRect().toJSON();
  const bulb = () => ideas.element().querySelector("svg")!.getBoundingClientRect().toJSON();
  const original = bulb();
  expect(ideas.element().querySelector(".idea-eye")).toBeNull();
  const activity = (observing: boolean, sessionId = "s", projectId = "test") =>
    emit("sdable-observation-activity", { sessionId, projectId, observing });
  await activity(true, "other");
  await activity(true, "s", "another");
  expect(ideas.element().querySelector(".idea-eye")).toBeNull();
  const input = page.getByLabelText("草稿");
  await input.fill("继续写");
  await activity(true);
  await expect.element(ideas).toHaveAttribute("aria-description", "正在整理想法");
  expect(rail.element().getBoundingClientRect().toJSON()).toEqual(bounds);
  expect(ideas.element().querySelector(".idea-eye")).toBeNull();
  const visibleEye = () =>
    vi.waitFor(() => {
      const eye = ideas.element().querySelector(".idea-eye")!;
      expect(getComputedStyle(eye).opacity).toBe("0.63");
      return eye;
    }, 2500);
  const eye = await visibleEye();
  expect(eye.getBoundingClientRect().width).toBe(11);
  expect(eye.getBoundingClientRect().left).toBeGreaterThan(original.right);
  expect(bulb()).toEqual(original);
  expect(ideas.element().scrollWidth).toBeLessThanOrEqual(ideas.element().clientWidth);
  await activity(false);
  await vi.waitFor(() => expect(ideas.element().querySelector(".idea-eye")).toBeNull());
  expect(bulb()).toEqual(original);
  expect(input.element()).toBe(document.activeElement);
  const html = document.documentElement;
  const previous = html.dataset.reducedMotion;
  onTestFinished(() => {
    if (previous === undefined) delete html.dataset.reducedMotion;
    else html.dataset.reducedMotion = previous;
  });
  html.dataset.reducedMotion = "true";
  data.observing = true;
  data.points = sample().points;
  await emit("sdable-ideas-updated", { projectId: "test" });
  await expect.element(button("保留其他建议")).toBeVisible();
  await expect.element(ideas).toHaveAttribute("aria-description", "正在整理想法");
  expect(ideas.element().textContent).toBe("");
  expect(ideas.element().querySelector(".idea-eye")).toBeNull();
  const staticEye = await visibleEye();
  expect(staticEye.getAnimations()).toHaveLength(0);
  expect(staticEye.getBoundingClientRect().width).toBe(11);
  expect(bulb()).toEqual(original);
  expect(ideas.element().scrollWidth).toBeLessThanOrEqual(ideas.element().clientWidth);
});

for (const topic of [true, false]) {
  test(
    "drop only after sustained hover over a " + (topic ? "topic" : "point"),
    { timeout: 10000 },
    async ({ onTestFinished }) => {
      const { innerWidth, innerHeight } = window;
      onTestFinished(() => page.viewport(innerWidth, innerHeight));
      await page.viewport(1100, 720);
      const writes = mock(sample());
      await workspace();
      const item = button("保留其他建议");
      await expect.element(item).toBeVisible();
      const destination = button(topic ? "外部扩展" : "暂时不开放配色").element();
      const target = destination.closest<HTMLElement>("[data-topic],[data-point]")!;
      const pointer = (type: string, node: Element) => {
        const rect = node.getBoundingClientRect();
        node.dispatchEvent(
          new PointerEvent(type, {
            bubbles: true,
            pointerId: 1,
            button: 0,
            buttons: type === "pointerup" ? 0 : 1,
            isPrimary: true,
            clientX: rect.left + rect.width / 2,
            clientY: rect.top + rect.height / 2,
          }),
        );
      };
      const drag = () => {
        pointer("pointerdown", item.element());
        pointer("pointermove", destination);
        expect(target.dataset.drop).toBe("hold");
      };
      drag();
      pointer("pointerup", destination);
      expect(target.dataset.drop).toBeUndefined();
      drag();
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      expect(target.dataset.drop).toBeUndefined();
      expect(writes).not.toHaveBeenCalled();
      drag();
      await vi.waitFor(() => expect(target.dataset.drop).toBe("ready"), { timeout: 4200 });
      pointer("pointerup", destination);
      await vi.waitFor(() =>
        expect(writes).toHaveBeenCalledExactlyOnceWith(
          expect.objectContaining({
            action: topic
              ? { kind: "membership", topic: "t", members: ["p1"], linked: true }
              : { kind: "link", point: "p1", other: "p0", linked: true },
          }),
        ),
      );
    },
  );
}
