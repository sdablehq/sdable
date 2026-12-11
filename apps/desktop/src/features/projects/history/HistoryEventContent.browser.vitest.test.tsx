import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { ExecutionDecisions } from "../ExecutionDecisions";
import { settledEvent, settledNode } from "./HistoryEventContent.fixture";
import { changeFixture } from "../../../../../../quality/fixtures/data/domain-data";
import { projectScopes } from "../../../lib/desktop";
import { HistoryEventContent } from "./HistoryEventContent";
import type { EvidenceOrigin } from "../../../types/evidence";
import type { HistoryEvent } from "../../../types/history";


let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
    container = undefined;
  clearMocks();
});

test("主线与原始事件通过真实读取 owner 展示正式 v1 结算正文，失败可原身份重读", async () => {
  const { projectId, changeId, historyVersion, eventId } = settledEvent;
  const scope = projectScopes.scope(projectId);
  const calls: string[] = [];
  let detailReads = 0;
  const metadata = { projectId, changeId, historyVersion, completeFromSequence: 1,
    hasEarlierGap: false, observedLastSequence: settledEvent.sequence, hasRawEvents: true,
    currentRevision: 1, currentDefinitionRevision: 1, currentCandidateBasis: null,
    nextCursor: null, endCursor: null };
  mockIPC((command, args) => {
    calls.push(command);
    expect(args).toMatchObject({ projectId, changeId });
    switch (command) {
      case "get_change_history_nodes": return { ...metadata, items: [settledNode] };
      case "get_change_history": return { ...metadata, items: [settledEvent] };
      case "get_change_history_steps":
      case "get_change_history_members": return { ...metadata, items: [] };
      case "get_change_history_detail":
        expect(args).toEqual({ projectId, changeId, historyVersion, eventId });
        if (++detailReads === 1) throw new Error("原正文读取失败");
        return settledEvent;
      default: throw new Error(`Unexpected command ${command}`);
    }
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<ExecutionDecisions change={changeFixture({ id: changeId, projectId, stage: "Running", revision: 1 })} locale="zh-CN" active />, { container: container! });
  const button = (text: string) => [...container!.querySelectorAll("button")].find(item => item.textContent === text)!;
  await vi.waitFor(() => expect(button("查看过程与原件")).toBeDefined());
  await userEvent.click(button("查看过程与原件"));
  await vi.waitFor(() => expect(button("重试正文")).toBeDefined());
  expect(container.textContent).toContain("原正文读取失败");
  await userEvent.click(button("重试正文"));
  await vi.waitFor(() => expect(container!.querySelector(".execution-decisions__record-body")?.textContent).toContain("仅含结算摘要"));
  const body = container.querySelector(".execution-decisions__record-body")!;
  expect(body.textContent).toContain(settledEvent.source.executionId);
  expect(body.textContent).toContain("completed");
  expect(container.textContent).not.toContain("原正文读取失败");
  expect(container.textContent).not.toContain("不支持的历史事件");
  await userEvent.click(button("原始事件"));
  await vi.waitFor(() => expect(container!.querySelector(".execution-decisions__raw-event button")).not.toBeNull());
  await userEvent.click(container.querySelector(".execution-decisions__raw-event button")!);
  await vi.waitFor(() => expect(container!.querySelector(".execution-decisions__raw-body .execution-decisions__record-body")?.textContent).toBe(body.textContent));
  expect(detailReads).toBe(2);
  expect(calls.every(command => command.startsWith("get_change_history"))).toBe(true);
  await cleanupReact();
  expect(scope.canRelease()).toBe(true);
});


function historicalEvidenceEvent(record: { kind: string; content: string; summary: string | null; origin?: EvidenceOrigin | { type: string } }): HistoryEvent {
  return {
    eventId: "event:evidence", projectId: "project", changeId: "change", sequence: 1, kind: "evidenceRecorded",
    schemaVersion: 1, source: { kind: "evidence", evidenceId: "evidence:1" }, occurredAtMs: 1, recordedAtMs: 1,
    historyVersion: 1, applicability: "historical",
    data: { kind: "evidenceRecorded", record: { id: "evidence:1", projectId: "project", changeId: "change", contentHash: "hash:1", ...record } },
  };
}

function renderHistorical(event: HistoryEvent) {
  return renderReact(<HistoryEventContent event={event} locale="zh-CN" onRetry={() => undefined} />,
    { container: document.body.appendChild(document.createElement("div")) });
}

test("历史代码证据保留已保存的来源路径、真实行号与短提交号", async () => {
  const commit = "a".repeat(40);
  await renderHistorical(historicalEvidenceEvent({
    kind: "code", content: "const answer = 42;\n  next();", summary: "实现片段",
    origin: { type: "commitFile", path: "src/answer.ts", commit, range: { startLine: 10, endLine: 11 } },
  }));
  expect(document.querySelector(".code-view__path")?.textContent).toBe("src/answer.ts");
  expect(document.querySelector(".evidence-content__origin")?.textContent).toContain("commit aaaaaaaa");
  expect(document.body.textContent).toContain("实现片段");
  expect(document.body.textContent).toContain("hash:1");
  expect(document.body.textContent).not.toContain(commit);
  await expect.poll(() => [...document.querySelectorAll(".code-view__number")].map(node => node.textContent)).toEqual(["10", "11"]);
});

test("历史工作区来源短显 HEAD 并保留文件哈希", async () => {
  const head = "b".repeat(40);
  await renderHistorical(historicalEvidenceEvent({
    kind: "code", content: "first\nsecond", summary: null,
    origin: { type: "worktreeFile", path: "src/work.ts", fileHash: "file-hash:full", head, range: { startLine: 1, endLine: 2 } },
  }));
  expect(document.body.textContent).toContain("bbbbbbbb");
  expect(document.body.textContent).not.toContain(head);
  expect(document.body.textContent).toContain("file-hash:full");
});

test("缺少来源的历史代码片段采用片段内行号", async () => {
  await renderHistorical(historicalEvidenceEvent({ kind: "code", content: "first\nsecond", summary: null }));
  await expect.poll(() => [...document.querySelectorAll(".code-view__number")].map(node => node.textContent)).toEqual(["1", "2"]);
  expect(document.querySelector(".code-view__path")).toBeNull();
  expect(document.body.textContent).toContain("未记录作者摘要");
});

test("无法核对的历史来源保持未知，不虚构路径", async () => {
  await renderHistorical(historicalEvidenceEvent({
    kind: "code", content: "first\nsecond", summary: null,
    origin: { type: "commitFile" } as { type: string },
  }));
  await expect.poll(() => [...document.querySelectorAll(".code-view__number")].map(node => node.textContent)).toEqual(["1", "2"]);
  expect(document.querySelector(".code-view__path")).toBeNull();
});
