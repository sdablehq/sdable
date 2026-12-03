import { expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { locales } from "../../i18n/locales";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ReworkReviewDialog } from "./ReworkReviewDialog";

test("返工查看只读取所属评审依据和草稿", async () => {
  const node = document.createElement("div"); document.body.append(node);

  const change = changeFixture({ projectId: "review-control-p", id: "review-control-c", revision: 2, stage: "Ready", candidateBasis: "basis", requirementKeys: ["req"] });
  const calls: string[] = [];
  mockIPC((command, args) => {
    calls.push(command);
    if (command === "get_rework_review_basis") {
      expect(args).toEqual({ projectId: change.projectId, changeId: change.id });
      return { projectId: change.projectId, changeId: change.id, stage: change.stage, revision: change.revision,
        candidateBasis: change.candidateBasis, requirementKeys: change.requirementKeys };
    }
    if (command === "get_change_review") return { candidateBasis: "basis", revision: 2, comments: { overall: "", requirements: { req: "唯一测试评论" } } };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected command: ${command}`);
  }, { shouldMockEvents: true });
  try {
    await renderReact(<ReworkReviewDialog target={{ change, scope: "board" }} t={locales["zh-CN"]} onClose={() => {}} onRework={async () => {}} />, { container: node! });
    await vi.waitFor(() => expect(document.body.textContent).toContain("唯一测试评论"));
    expect(calls.filter(command => command === "get_rework_review_basis")).toHaveLength(1);
    expect(calls).toContain("get_change_review");
    expect(calls).not.toContain("get_change_projection");
  } finally { await cleanupReact(); clearMocks();  }
});
