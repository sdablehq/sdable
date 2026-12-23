import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ExplorationPage } from "./ExplorationPage";
import { FromConversation } from "./FromConversation";
import { arrange, partition } from "./attention";
import { type Space, type DirectionIndex, type Detail, type Write } from "./data";
import "../../styles/app.scss";
import "./exploration.scss";

const { read } = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktopInvoke", () => ({ invoke: read }));
afterEach(async () => {
  await cleanup();
  vi.resetAllMocks();
});
const now = Date.now();
const day = 86_400_000;
function direction(title: string, days: number, patch: Partial<Space> = {}): Space {
  return {
    id: title,
    title,
    owner: "Nova",
    created: now - day * days,
    archived: false,
    pinned: false,
    waiting: false,
    assignable: true,
    lastHuman: now - day * days,
    lastNote: null,
    running: false,
    needsInput: false,
    sessions: 1,
    notes: 1,
    ...patch,
  };
}
const spaces = [
  direction("语音输入", 2, { waiting: true }),
  direction("搜索与离线索引", 0, { running: true, lastNote: now }),
  direction("工作区隔离", 18, { pinned: true, owner: "Alex" }),
  direction("还原阅读位置", 2, { owner: "Alex" }),
  direction("离线安装", 6),
  direction("旧版迁移", 90),
  direction("旧版导出", 20, { archived: true }),
];
const index: DirectionIndex = {
  spaces,
  profiles: [
    { id: "Nova", name: "Nova", retired: false },
    { id: "Alex", name: "Alex", retired: false },
  ],
  links: spaces.map((s) => ({ space: s.id, session: "s" + s.id, title: s.title, archived: false })),
};
const detail: Detail = {
  notes: [
    {
      id: "n1",
      recorder: "Nova",
      proposer: "human",
      category: "agreement",
      text: "先保留说话中断前的内容，确认后再发送。",
      source: "a",
      created: now,
      replaces: null,
      supersededBy: null,
      cited: true,
    },
    {
      id: "n2",
      recorder: "Nova",
      proposer: "Nova",
      category: "finding",
      text: "长录音被切到后台后，回到前台的第一秒会丢失。",
      source: "a",
      created: now - day,
      replaces: null,
      supersededBy: null,
      cited: false,
    },
    {
      id: "n3",
      recorder: "human",
      proposer: "human",
      category: "idea",
      text: "试一下按空格开始录音。",
      source: null,
      created: now - day * 2,
      replaces: null,
      supersededBy: null,
      cited: false,
    },
  ],
  sessions: [
    { id: "a", title: "首次讨论", source: null, inherited: 0, archived: false, gap: false },
    { id: "b", title: "中断后的恢复", source: "a", inherited: 76, archived: false, gap: true },
  ],
  consultations: [],
};
const chat = vi.fn(async (_id: string) => {});
const save = vi.fn<Write>(async () => "a");
const change = vi.fn();
function Board({
  zh = true,
  width = 960,
  height = 610,
  revision = 0,
}: {
  zh?: boolean;
  width?: number;
  height?: number;
  revision?: number;
}) {
  const [open, show] = useState<string | null>(null);
  return (
    <div style={{ width, height }} data-test-frame>
      <ExplorationPage
        project="p"
        index={index}
        open={open}
        show={show}
        save={save}
        chat={chat}
        change={change}
        pending={false}
        error={false}
        retry={() => {}}
        revision={revision}
        zh={zh}
      />
    </div>
  );
}

test("the same directions pack deterministically without overlap, attention is independent of archival", () => {
  for (const count of [5, 20, 100]) {
    const rows = Array.from({ length: count }, (_, i) => direction("s" + i, i % 12));
    const items = partition(rows, 0, now).onBoard;
    for (const width of [380, 1120, 1610]) {
      const { circles, height } = arrange(items, width, 510);
      expect(circles.length).toBe(count);
      expect(circles).toEqual(arrange(items, width, 510).circles);
      for (const [i, c] of circles.entries()) {
        expect(c.x - c.radius >= 0 && c.x + c.radius <= width && c.y >= c.radius && height >= c.y + c.radius).toBe(
          true,
        );
        const overlaps = circles.slice(0, i).some((o) => Math.hypot(o.x - c.x, o.y - c.y) < o.radius + c.radius);
        expect(overlaps).toBe(false);
      }
    }
  }
  const hidden = partition([...spaces, direction("manual", 300, { needsInput: true })], 80, now + 365 * day);
  expect(hidden.onBoard.map((x) => x.space.id).sort()).toEqual(["manual", "语音输入", "工作区隔离"].sort());
  expect(hidden.others.some((s) => s.archived)).toBe(false);
  expect(partition(spaces, 0, now).onBoard.length).toBe(6);
});

test("opens a real overview before entering the requested conversation, exposes quotes and branches", async () => {
  await page.viewport(1100, 740);
  read.mockResolvedValueOnce(detail).mockResolvedValueOnce({ text: "先确认再发", images: 0 });
  await render(<Board />);
  await expect.poll(() => document.querySelectorAll(".explore-orb").length).toBe(5);
  const sky = document.querySelector<HTMLElement>(".explore-sky")!;
  expect(sky.scrollHeight).toBe(sky.clientHeight);
  const frame = document.querySelector<HTMLElement>("[data-test-frame]")!;
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({ element: frame, path: "../../../../../.test-results/exploration-board.png" });
  await page.getByRole("button", { name: /待决定.*语音输入/ }).click();
  await expect.element(page.getByText("公共记录")).toBeVisible();
  expect(chat).not.toHaveBeenCalled();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({ element: frame, path: "../../../../../.test-results/exploration-overview.png" });
  await page.getByRole("button", { name: "原话" }).click();
  await expect.element(page.getByText("先确认再发")).toBeVisible();
  await page.getByRole("button", { name: "调整归属" }).nth(1).click();
  await page.getByLabelText("移入空间").selectOptions("工作区隔离");
  await page.getByRole("button", { name: "连同修订记录移入" }).click();
  expect(save).toHaveBeenCalledWith({ kind: "relocate", note: "n2", space: "工作区隔离", from: "语音输入" });
  await page.getByRole("button", { name: "从这段会话分叉 2" }).click();
  await page.getByLabelText("新会话名称").fill("后台录音");
  await page.getByRole("button", { name: "建立分叉" }).click();
  expect(save).toHaveBeenCalledWith({ kind: "continue", space: "语音输入", title: "后台录音" }, "b");
  await page.getByRole("button", { name: /中断后的恢复/ }).click();
  expect(chat).toHaveBeenCalledWith("b");
});
test("quiet spaces remain in a list and in search at a narrow width", async () => {
  await page.viewport(570, 700);
  await render(<Board width={430} zh={false} />);
  await page.getByRole("button", { name: /Other spaces/ }).click();
  await expect.element(page.getByRole("button", { name: /旧版迁移/ })).toBeVisible();
  await page.getByLabelText("Find spaces").fill("旧版");
  await expect.element(page.getByRole("button", { name: /旧版迁移/ })).toBeVisible();
  await expect.element(page.getByRole("button", { name: /旧版导出/ })).toBeVisible();
  await page.getByRole("button", { name: "Archived", exact: true }).click();
  expect(document.querySelectorAll(".explore-list button").length).toBe(1);
  const root = document.querySelector<HTMLElement>(".exploration")!;
  expect(root.scrollWidth).toBe(root.clientWidth);
});
test("nothing is written on dismissal, saving a different idea keeps the original conversation in focus", async () => {
  const session = agentSessionFixture({
    id: "seed",
    projectId: "p",
    adapter: "codex",
    status: "connected",
    sessionSpace: "changes",
    trigger: "changesNewSession",
  });
  const show = vi.fn();
  await render(<FromConversation session={session} index={index} linked="语音输入" zh show={show} save={save} />);
  await page.getByLabelText("保存到空间").click();
  await userEvent.keyboard("{Escape}");
  expect(save).not.toHaveBeenCalled();
  await page.getByLabelText("保存到空间").click();
  await page.getByLabelText("空间名称").fill("保存测试");
  await page.getByRole("button", { name: "创建空间" }).click();
  expect(save).toHaveBeenCalledWith(
    { kind: "create", title: "保存测试", attach: false, profile: null, idea: null },
    "seed",
  );
  expect(show).not.toHaveBeenCalled();
});

test("one Space read supplies conversations, activity, versions and changes without opening any files", async () => {
  const title = "听写结果先放回输入框";
  const version = {
    id: "v",
    artifact: "doc",
    title: "录音中断与草稿恢复",
    kind: "document" as const,
    number: 3,
    entry: "notes.md",
    source: null,
    created: now - 1800000,
    retained: true,
    final: true,
    available: true,
  };
  const experiment = {
    id: "e",
    space: "语音输入",
    title: "中英文混说",
    source: null,
    created: now - 3600000,
    finished: null,
    revision: 2,
    versions: [version],
  };
  const changes = [
    {
      id: "change",
      title,
      stage: "Ready" as const,
      created: now - 1200000,
      entered: now - 600000,
      initiative: "首次听写",
    },
  ];
  const snapshot: Detail = {
    ...detail,
    experiments: [
      experiment,
      { ...experiment, id: "e2", title: "切换窗口时保留录音", created: now - day, versions: [] },
      { ...experiment, id: "e3", title: "短句与停顿", created: now - 3 * day, finished: now - 2 * day, versions: [] },
    ],
    changes,
  };
  read.mockResolvedValue(snapshot);
  await page.viewport(1260, 860);
  await render(<Board width={1160} height={780} />);
  await page.getByRole("button", { name: /待决定.*语音输入/ }).click();
  await expect.element(page.getByText("公共记录")).toBeVisible();
  const stream = document.querySelector<HTMLElement>(".space-stream")!;
  expect(stream.textContent).toContain("新建实验");
  expect(stream.textContent).toContain("结束实验");
  expect(stream.textContent).toContain("录音中断与草稿恢复 · V3");
  expect(stream.textContent).toContain("变更 · 待验收");
  expect(page.getByLabelText("记录类型").query()).toBeNull();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION) {
    await page.getByRole("heading", { name: "语音输入" }).hover();
    await page.screenshot({
      element: document.querySelector<HTMLElement>("[data-test-frame]")!,
      path: "../../../../../.test-results/space-home.png",
    });
  }
  await page.getByRole("tab", { name: "变更" }).click();
  await page.getByRole("button", { name: new RegExp(title) }).click();
  expect(change).toHaveBeenCalledWith(changes[0]);
  await page.getByRole("tab", { name: "材料" }).click();
  expect(read).toHaveBeenCalledTimes(1);
});

test("long activity only mounts a page of entries until more are requested", async () => {
  read.mockResolvedValue({
    ...detail,
    notes: Array.from({ length: 500 }, (_, i) => ({ ...detail.notes[0], id: String(i), created: now - i })),
  });
  await render(<Board />);
  await page.getByRole("button", { name: /待决定.*语音输入/ }).click();
  await expect.element(page.getByRole("button", { name: "更早的记录" })).toBeVisible();
  expect(document.querySelectorAll(".explore-note")).toHaveLength(32);
  const stream = document.querySelector<HTMLElement>(".space-stream")!;
  const distance = () => stream.scrollHeight - stream.clientHeight - stream.scrollTop;
  expect(distance()).toBeLessThan(2);
  expect(stream.querySelector("[data-activity]")?.getAttribute("data-activity")).toBe("n31");
  expect(stream.querySelector(".space-entries")?.lastElementChild?.getAttribute("data-activity")).toBe("n0");
  stream.scrollTop = 0;
  const anchor = stream.querySelector("[data-activity]")!;
  const y = anchor.getBoundingClientRect().top;
  await page.getByRole("button", { name: "更早的记录" }).click();
  expect(Math.abs(anchor.getBoundingClientRect().top - y)).toBeLessThan(2);
  expect(document.querySelectorAll(".explore-note")).toHaveLength(64);
  expect(read).toHaveBeenCalledTimes(1);
});

test("activity follows the latest entry unless reading earlier ones, and posting returns to the end", async () => {
  const notes = Array.from({ length: 48 }, (_, i) => ({ ...detail.notes[0]!, id: String(i), created: now - i }));
  read.mockImplementation(() => Promise.resolve({ ...detail, notes: [...notes] }));
  const view = await render(<Board />);
  await page.getByRole("button", { name: /待决定.*语音输入/ }).click();
  const stream = () => document.querySelector<HTMLElement>(".space-stream")!;
  const bottom = () => stream().scrollHeight - stream().clientHeight - stream().scrollTop;
  await expect.poll(() => document.querySelectorAll(".explore-note").length).toBe(32);
  const append = async (n: number) => {
    notes.unshift({ ...notes[0]!, id: "new" + n, text: "新记录" + n, created: now + n });
    await view.rerender(<Board revision={n} />);
    await expect.element(page.getByText("新记录" + n)).toBeInTheDocument();
  };
  await append(1);
  expect(bottom()).toBeLessThan(2);
  stream().scrollTop = 80;
  stream().dispatchEvent(new Event("scroll"));
  const row = stream().querySelector("[data-activity]")!;
  const y = row.getBoundingClientRect().top;
  await append(2);
  expect(Math.abs(row.getBoundingClientRect().top - y)).toBeLessThan(2);
  expect(bottom()).toBeGreaterThan(120);
  await page.getByLabelText("记录内容").fill("再加一句");
  await page.getByRole("button", { name: "记下", exact: true }).click();
  await expect.poll(bottom).toBeLessThan(2);
});

test("narrow English layout leaves the activity and start control reachable without horizontal scrolling", async () => {
  read.mockResolvedValue(detail);
  await render(<Board zh={false} width={390} />);
  await page.getByRole("button", { name: /语音输入/ }).click();
  await expect.element(page.getByRole("heading", { name: "Shared activity" })).toBeVisible();
  const home = document.querySelector<HTMLElement>(".space-home")!;
  expect(home.scrollWidth).toBe(home.clientWidth);
  const start = page.getByRole("button", { name: "Start experiment" });
  const changes = page.getByRole("tab", { name: "Changes" });
  expect(changes.element().getBoundingClientRect().right).toBeLessThanOrEqual(
    start.element().getBoundingClientRect().left,
  );
  await start.click();
  await expect.element(page.getByLabelText("Experiment title")).toBeVisible();
});
