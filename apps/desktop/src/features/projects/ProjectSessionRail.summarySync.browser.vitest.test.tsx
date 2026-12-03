import { afterEach, expect, test, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { ReactNode } from "react";
import { cleanup, renderHook } from "vitest-browser-react/pure";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import type { BoardCard } from "../../types/projection";
import { useRailChangePage, type RailChangePage } from "./useRailChangePage";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

type SyncRow = { projectId: string; revision: number };

function railPage(projectId: string, title: string): RailChangePage {
  return {
    items: [{ change: { id: `change:${projectId}`, title, stage: "Running", revision: 1,
      createdAtMs: 1, stageEnteredAtMs: 1 }, workRound: null }],
    nextCursor: null,
    sessions: [],
  };
}

function summaryCard(projectId: string, title: string, revision: number): BoardCard {
  return { change: { id: `change:${projectId}`, projectId, title, stage: "Running", revision,
    createdAtMs: 1, stageEnteredAtMs: 1, hasDescription: false }, workRound: null };
}

function setup() {
  const titles = new Map<string, string>([["A", "A title"], ["B", "B title"]]);
  const pageReads = new Map<string, number>();
  const held: ((rows: SyncRow[]) => void)[] = [];
  let projectACalls = 0;
  mockIPC((command, payload) => {
    const args = payload as Record<string, unknown>;
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_session_rail_changes") {
      const project = String(args.projectId);
      pageReads.set(project, (pageReads.get(project) ?? 0) + 1);
      return railPage(project, titles.get(project)!);
    }
    if (command === "get_change_summary_sync_revisions") {
      return Promise.all((args.projectIds as string[]).map(projectId => {
        if (projectId === "A" && ++projectACalls > 1) {
          return new Promise<SyncRow[]>(resolve => held.push(resolve));
        }
        return [{ projectId, revision: 1 }];
      })).then(rows => rows.flat());
    }
    throw new Error(`Unexpected Host IPC: ${command}`);
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore();
  workspace.selectProject("A");
  const wrapper = ({ children }: { children: ReactNode }) =>
    <WorkspaceStoreContext.Provider value={workspace}>{children}</WorkspaceStoreContext.Provider>;
  return { titles, pageReads, held, wrapper };
}

const signal = (projectId: string, revision: number, card: BoardCard) => ({
  projectId, revision, changeId: card.change.id, membership: false, metadata: false,
  total: false, previousStage: null, removed: false, unresolved: false, summary: card,
});

test("项目切换后迟到的旧项目同步版本不吞掉新项目的摘要", async () => {
  const fixture = setup();
  const view = await renderHook(({ projectId }: { projectId: string } = { projectId: "A" }) => useRailChangePage(projectId, true), {
    wrapper: fixture.wrapper, initialProps: { projectId: "A" },
  });
  await vi.waitFor(() => expect(view.result.current.page?.items[0]?.change.title).toBe("A title"));

  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitFor(() => expect(fixture.held).toHaveLength(1));

  await view.rerender({ projectId: "B" });
  await vi.waitFor(() => expect(view.result.current.page?.items[0]?.change.title).toBe("B title"));

  fixture.held[0]!([{ projectId: "A", revision: 99 }]);
  await emit("sdable-change-summaries-changed", signal("B", 2, summaryCard("B", "B updated", 2)));
  await vi.waitFor(() => expect(view.result.current.page?.items[0]?.change.title).toBe("B updated"));
  expect(fixture.pageReads.get("B")).toBe(1);
});

test("订阅先读取同步版本，缺口只对账一次", async () => {
  const fixture = setup();
  const view = await renderHook(({ projectId }: { projectId: string } = { projectId: "A" }) => useRailChangePage(projectId, true), {
    wrapper: fixture.wrapper, initialProps: { projectId: "A" },
  });
  await vi.waitFor(() => expect(fixture.pageReads.get("A")).toBe(1));

  fixture.titles.set("A", "A reloaded");
  await emit("sdable-change-summaries-changed", signal("A", 3, summaryCard("A", "A gap", 2)));
  await vi.waitFor(() => expect(view.result.current.page?.items[0]?.change.title).toBe("A reloaded"));
  expect(fixture.pageReads.get("A")).toBe(2);
});
