import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import type { ReactNode } from "react";
import { MarkdownView } from "./MarkdownView";
import { AssistantThread } from "../../features/chat/AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { SessionEvent } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/spec-impacts.scss";

afterEach(async () => {
  await cleanupReact();
  clearMocks();
  document.documentElement.removeAttribute("data-theme");
});

const SHORT_HEADERS = ["名称", "状态", "所有者", "更新时间", "说明", "编号", "优先级", "来源"];
const SHORT_ROW = [
  "数据库迁移", "进行中", "平台组", "2026-10-31",
  "这是一段较长的中文说明，用来验证单元格内的长正文会在列宽上限内正常换行，而不会把表格无限撑宽。",
  "MD-001", "这是一段同样较长的优先级说明，用来让八列表格在 760px 容器内也保持自身内容宽度。", "项目维护人员提交的手工迁移清单与上线核对记录",
];

function tableMarkdown(headers: string[], rows: string[][]) {
  return [
    `| ${headers.join(" | ")} |`,
    `| ${headers.map(() => "---").join(" | ")} |`,
    ...rows.map(row => `| ${row.join(" | ")} |`),
  ].join("\n");
}

const WIDE_TABLE = tableMarkdown(SHORT_HEADERS, [SHORT_ROW]);

async function render(node: ReactNode, width: number) {
  const host = document.createElement("div");
  host.style.width = `${width}px`;
  host.style.maxWidth = `${width}px`;
  host.style.minWidth = "0";
  document.body.append(host);
  await renderReact(node, { container: host });
  return host;
}

function lineCount(element: Element) {
  const range = document.createRange();
  range.selectNodeContents(element);
  return range.getClientRects().length;
}

async function waitForRegion(host: HTMLElement) {
  return vi.waitFor(() => {
    const element = host.querySelector<HTMLElement>(".markdown-table")!;
    expect(element.getAttribute("role")).toBe("region");
    return element;
  });
}

async function settleLayout() {
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
}

test("宽表格保持短表头单行且只在表格内横向溢出", async () => {
  const host = await render(<MarkdownView content={WIDE_TABLE} />, 760);
  const scroll = await waitForRegion(host);

  expect(scroll.scrollWidth).toBeGreaterThan(scroll.clientWidth + 1);
  const content = host.querySelector<HTMLElement>(".markdown-content")!;
  expect(content.scrollWidth).toBeLessThanOrEqual(content.clientWidth + 1);

  expect(scroll.querySelectorAll("table > thead > tr > th")).toHaveLength(8);
  expect(scroll.querySelectorAll("table > tbody > tr > td")).toHaveLength(8);
  for (const header of scroll.querySelectorAll<HTMLElement>("thead .markdown-table__cell")) {
    expect(lineCount(header)).toBe(1);
  }
  const cells = [...scroll.querySelectorAll<HTMLElement>("tbody .markdown-table__cell")];
  expect(cells.map(cell => cell.textContent)).toEqual(SHORT_ROW);
  const longCell = cells[4]!;
  expect(lineCount(longCell)).toBeGreaterThan(1);
  expect(longCell.clientWidth).toBeLessThanOrEqual(parseFloat(getComputedStyle(longCell).fontSize) * 18 + 1);
  expect(getComputedStyle(scroll).scrollbarWidth).toBe("none");
});

test("八列表格随 UI 字号切换实际溢出状态和键盘入口", async () => {
  const host = await render(<MarkdownView content={tableMarkdown(SHORT_HEADERS, [[...SHORT_ROW.slice(0, -1), "manual"]])} />, 760);
  const scroll = host.querySelector<HTMLElement>(".markdown-table")!;
  const root = document.documentElement.style;
  const previous = root.getPropertyValue("--appearance-ui-size");
  try {
    await settleLayout();
    expect(scroll.scrollWidth).toBeLessThanOrEqual(scroll.clientWidth + 1);
    expect(scroll.hasAttribute("tabindex")).toBe(false);
    root.setProperty("--appearance-ui-size", "14px");
    await waitForRegion(host);
    expect(scroll.scrollWidth).toBeGreaterThan(scroll.clientWidth + 1);
    expect(scroll.tabIndex).toBe(0);
  } finally {
    root.setProperty("--appearance-ui-size", previous);
  }
  await vi.waitFor(() => expect(scroll.hasAttribute("role")).toBe(false));
  expect(scroll.hasAttribute("tabindex")).toBe(false);
});

test("长 URL 与不可断字符串在列内换行，不把表格无限撑宽", async () => {
  const url = `https://example.com/${"a".repeat(160)}`;
  const host = await render(<MarkdownView content={tableMarkdown(["地址"], [[url]])} />, 760);
  await vi.waitFor(() => expect(host.querySelector(".markdown-table")).not.toBeNull());
  await settleLayout();

  const scroll = host.querySelector<HTMLElement>(".markdown-table")!;
  const cell = scroll.querySelector<HTMLElement>("tbody .markdown-table__cell")!;
  expect(cell.querySelector("a")?.getAttribute("href")).toBe(url);
  expect(lineCount(cell)).toBeGreaterThan(1);
  expect(cell.clientWidth).toBeLessThanOrEqual(parseFloat(getComputedStyle(cell).fontSize) * 18 + 1);
  expect(scroll.scrollWidth).toBeLessThanOrEqual(scroll.clientWidth + 1);
  expect(scroll.hasAttribute("tabindex")).toBe(false);
});

test.each(["light", "dark"] as const)("溢出的表格可键盘聚焦、具有可读名称并用方向键阅读被遮挡列（%s）", async theme => {
  document.documentElement.dataset.theme = theme;
  const host = await render(<MarkdownView content={WIDE_TABLE} />, 360);
  const scroll = await waitForRegion(host);

  expect(scroll.getAttribute("aria-label")).toBeTruthy();
  expect(scroll.tabIndex).toBe(0);
  (document.activeElement as HTMLElement | null)?.blur();
  await userEvent.tab();
  expect(document.activeElement).toBe(scroll);
  expect(getComputedStyle(scroll).outlineStyle).toBe("solid");
  expect(parseFloat(getComputedStyle(scroll).outlineWidth)).toBeGreaterThanOrEqual(2);

  const before = scroll.scrollLeft;
  await userEvent.keyboard("{ArrowRight}");
  await vi.waitFor(() => expect(scroll.scrollLeft).toBeGreaterThan(before));
});

test("不溢出的表格没有额外键盘停靠点", async () => {
  const host = await render(<MarkdownView content={tableMarkdown(["名称", "状态"], [["甲", "乙"]])} />, 360);
  await vi.waitFor(() => expect(host.querySelector(".markdown-table")).not.toBeNull());
  await settleLayout();

  const scroll = host.querySelector<HTMLElement>(".markdown-table")!;
  expect(scroll.scrollWidth).toBeLessThanOrEqual(scroll.clientWidth + 1);
  expect(scroll.hasAttribute("tabindex")).toBe(false);
  expect(scroll.hasAttribute("role")).toBe(false);
  expect(scroll.hasAttribute("aria-label")).toBe(false);
});

test.each(["light", "dark"] as const)("对话表格使用加粗左对齐表头与横向分隔线，不增加外框（%s）", async theme => {
  document.documentElement.dataset.theme = theme;
  const host = await render(<MarkdownView className="assistant-markdown" content={tableMarkdown(["名称", "状态"], [["甲", "乙"], ["丙", "丁"]])} />, 560);
  const table = host.querySelector<HTMLTableElement>(".markdown-table table")!;
  const header = table.querySelector<HTMLTableCellElement>("thead th")!;
  const lastHeader = table.querySelector<HTMLTableCellElement>("thead th:last-child")!;
  const firstRowCell = table.querySelector<HTMLTableCellElement>("tbody tr:first-child td")!;
  const lastRowCell = table.querySelector<HTMLTableCellElement>("tbody tr:last-child td")!;

  expect(getComputedStyle(table).borderCollapse).toBe("separate");
  expect(parseFloat(getComputedStyle(table).borderSpacing)).toBe(0);
  expect(getComputedStyle(header).fontWeight).toBe("650");
  expect(getComputedStyle(header).textAlign).toBe(getComputedStyle(firstRowCell).textAlign);
  expect(getComputedStyle(header).textAlign).not.toBe("center");

  expect(getComputedStyle(header).borderBottomStyle).toBe("solid");
  expect(parseFloat(getComputedStyle(header).borderBottomWidth)).toBe(1);
  expect(getComputedStyle(firstRowCell).borderBottomStyle).toBe("solid");
  expect(parseFloat(getComputedStyle(firstRowCell).borderBottomWidth)).toBe(1);
  expect(getComputedStyle(lastRowCell).borderBottomStyle).toBe("none");

  expect(getComputedStyle(header).paddingTop).toBe("8px");
  expect(getComputedStyle(firstRowCell).paddingRight).toBe("12px");
  expect(getComputedStyle(lastHeader).paddingRight).toBe("0px");
  expect(getComputedStyle(table).borderTopStyle).toBe("none");
  expect(getComputedStyle(header).borderLeftStyle).toBe("none");
});

test.each(["principle-dialog__content", "spec-impact-markdown"] as const)("阅读面 %s 保留既有边框与内边距，并由共享滚动层承担溢出", async className => {
  const host = await render(<MarkdownView className={className} content={WIDE_TABLE} />, 360);
  const scroll = await waitForRegion(host);
  const table = scroll.querySelector<HTMLTableElement>("table")!;
  const header = table.querySelector<HTMLTableCellElement>("th")!;

  expect(getComputedStyle(table).display).toBe("table");
  expect(scroll.scrollWidth).toBeGreaterThan(scroll.clientWidth + 1);
  expect(getComputedStyle(header).borderTopStyle).toBe("solid");
  expect(parseFloat(getComputedStyle(header).borderTopWidth)).toBe(1);
  expect(getComputedStyle(header).paddingLeft).toBe(className === "principle-dialog__content" ? "9px" : "10px");
});

test("普通聊天与 MarkdownView 对同一表格使用相同的呈现与溢出规则", async () => {
  mockIPC(async command => {
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const event: SessionEvent = {
    eventId: "message", sequence: 1, kind: "assistantMessage", content: "",
    parts: [{
      id: "part", kind: "text", text: WIDE_TABLE, status: "complete", toolName: null,
      arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
    }],
  };
  const host = await render(<>
    <div style={{ width: 360 }}><MarkdownView content={WIDE_TABLE} /></div>
    <div style={{ width: 360, height: 500 }}><AssistantThread {...assistantThreadFixtureProps({ events: [event], readOnly: true })} /></div>
  </>, 760);
  const chat = host.lastElementChild as HTMLElement;
  const viewTable = await waitForRegion(host);
  const chatTable = await vi.waitFor(() => {
    const element = chat.querySelector<HTMLElement>(".markdown-table")!;
    expect(element.getAttribute("role")).toBe("region");
    return element;
  });

  for (const wrapper of [viewTable, chatTable]) {
    expect(wrapper.querySelector(".markdown-table__sizer > table")).not.toBeNull();
    expect(wrapper.querySelectorAll("thead th")).toHaveLength(8);
    expect(wrapper.querySelectorAll("tbody td")).toHaveLength(8);
    expect(getComputedStyle(wrapper).overflowX).toBe("auto");
    expect(wrapper.scrollWidth).toBeGreaterThan(wrapper.clientWidth + 1);
  }
  for (const selector of ["th", "td"]) {
    const cells = (table: Element) => [...table.querySelectorAll(selector)].map(cell => cell.textContent);
    expect(cells(chatTable)).toEqual(cells(viewTable));
  }
});
