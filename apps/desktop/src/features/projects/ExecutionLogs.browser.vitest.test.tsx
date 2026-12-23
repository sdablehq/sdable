import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { Terminal } from "@xterm/xterm";
import { SearchAddon } from "@xterm/addon-search";
import { ExecutionLogs } from "./ExecutionLogs";
import type { AttemptServiceBinding, LogBatch } from "../../types/runtime";
import "../../styles/app.scss";

const host = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktop", async original => ({ ...await original<typeof import("../../lib/desktop")>(), readAttemptServiceLogs: host.read }));

const service: AttemptServiceBinding = {
  projectId: "project", changeId: "change", attemptId: "attempt", serviceId: "web",
  runtimeRevision: 1, runtimeBasisDigest: "digest", runtimeInstanceName: "web-1", worktreePath: "/workspace",
  state: "ready", observations: [],
};

function batch(content: string, offset: number): LogBatch {
  return { source: "stdout", cursor: { generation: "g1", offset, anchor: [] }, start: offset - content.length, content, discontinuity: false, hasMore: false, error: null };
}

function screen(terminal: Terminal | undefined) {
  if (!terminal) return "";
  const buffer = terminal.buffer.active;
  const lines: string[] = [];
  for (let index = 0; index < buffer.length; index += 1) lines.push(buffer.getLine(index)?.translateToString(true) ?? "");
  return lines.join("\n").trimEnd();
}

afterEach(async () => {
  await cleanupReact();
  vi.restoreAllMocks();
  host.read.mockReset();
});

test("runtime logs append by source, pause keeps reading without updating the view, resume catches up and search and follow stay with the runtime page", async () => {
  const terminals: Terminal[] = [];
  const open = Terminal.prototype.open;
  vi.spyOn(Terminal.prototype, "open").mockImplementation(function (this: Terminal, element: HTMLElement) {
    terminals.push(this);
    open.call(this, element);
  });
  const scrolls = vi.spyOn(Terminal.prototype, "scrollToBottom");
  const finds = vi.spyOn(SearchAddon.prototype, "findNext");
  const first = batch("first output\r\n", 14);
  const second = batch("progress 10%\rprogress 20% \u001b[31mline\u001b[0m\r\n", 55);
  const third = batch("third\r\n", 62);
  const fourth = batch("fourth\r\n", 70);
  let firstDelivered = false;
  let secondDelivered = false;
  let thirdDelivered = false;
  let fourthDelivered = false;
  let allowSecond = false;
  let allowThird = false;
  let allowFourth = false;
  host.read.mockImplementation(async () => {
    if (!firstDelivered) { firstDelivered = true; return [first]; }
    if (allowSecond && !secondDelivered) { secondDelivered = true; return [second]; }
    if (allowThird && !thirdDelivered) { thirdDelivered = true; return [third]; }
    if (allowFourth && !fourthDelivered) { fourthDelivered = true; return [fourth]; }
    return [];
  });
  await renderReact(<ExecutionLogs services={[service]} locale="zh-CN" />, { container: document.body.appendChild(document.createElement("div")) });

  await expect.element(page.getByRole("region", { name: "stdout 运行日志" })).toBeInTheDocument();
  await expect.poll(() => screen(terminals[0])).toContain("first output");

  await page.getByRole("button", { name: "暂停", exact: true }).click();
  allowSecond = true;
  await expect.poll(() => secondDelivered, { timeout: 5000 }).toBe(true);
  expect(screen(terminals[0])).not.toContain("progress 20%");

  await page.getByRole("button", { name: /继续 · \d+ 新字符/ }).click();
  await expect.poll(() => screen(terminals[0])).toContain("progress 20% line");
  expect(screen(terminals[0])).not.toContain("progress 10%");
  expect(screen(terminals[0])).not.toContain("\u001b[31m");

  await page.getByRole("searchbox", { name: "搜索日志" }).fill("third");
  await expect.poll(() => finds.mock.calls.some(([term]) => term === "third")).toBe(true);

  const followedScrolls = scrolls.mock.calls.length;
  allowThird = true;
  await expect.poll(() => screen(terminals[0])).toContain("third");
  expect(scrolls.mock.calls.length).toBeGreaterThan(followedScrolls);

  await page.getByRole("checkbox", { name: "跟随底部" }).click();
  const stillScrolls = scrolls.mock.calls.length;
  allowFourth = true;
  await expect.poll(() => screen(terminals[0])).toContain("fourth");
  expect(scrolls.mock.calls.length).toBe(stillScrolls);

  await page.getByRole("button", { name: "复制", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe("[stdout]\nfirst output\r\nprogress 10%\rprogress 20% \u001b[31mline\u001b[0m\r\nthird\r\nfourth\r\n");
});
