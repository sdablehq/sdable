import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { ApproveAndRunDialog, type ApproveAndRunBasis } from "./ApproveAndRunDialog";

afterEach(async () => {
  await cleanup();
  clearMocks();
});
const commit = "f".repeat(40);
const basis: ApproveAndRunBasis = {
  kind: "draft",
  locale: "zh-CN",
  change: {
    projectId: "p",
    id: "c",
    stage: "Draft",
    title: "Test",
    description: "Run",
    revision: 42,
    definitionFingerprint: "approved",
  },
  graph: {
    currentCommit: commit,
    observationCommit: commit,
    dirty: false,
    refName: "main",
    observationReachable: true,
    commitsAhead: 0,
    truncated: false,
    commits: [],
  },
};
test("missing content blocks the original approval until verified and resumes the same draft", async () => {
  const approve = vi.fn();
  let present = false;
  mockIPC(async (command, args) => {
    if (command !== "project_resources") throw new Error(command);
    const request = (args as { request: { action: string; commit: string } }).request;
    expect(request.commit).toBe(commit);
    if (request.action === "download") present = true;
    return {
      commit,
      remote: "https://example.test/team/repository",
      files: [{ path: "cover.bin", size: 512, state: "pointer", oid: "a".repeat(64), available: present }],
      history: [],
    };
  });
  await render(<ApproveAndRunDialog locale="zh-CN" read={{ status: "ready", basis }} onReturn={() => {}} onApprove={approve} />);
  await expect.element(page.getByText("cover.bin", { exact: true })).toBeVisible();
  await expect.element(page.getByRole("button", { name: "批准并运行" })).toBeDisabled();
  await page.getByRole("button", { name: "下载缺少的文件" }).click();
  expect(approve).not.toHaveBeenCalled();
  await page.getByRole("button", { name: "下载并继续" }).click();
  await expect.poll(() => approve.mock.calls.length).toBe(1);
  expect(approve.mock.calls[0]?.[0]).toBe(basis);
});
test("ordinary project presents no additional confirmation", async () => {
  const approve = vi.fn();
  mockIPC(async () => ({ commit, files: [], history: [], remote: null }));
  await render(<ApproveAndRunDialog locale="zh-CN" read={{ status: "ready", basis }} onReturn={() => {}} onApprove={approve} />);
  const start = page.getByRole("button", { name: "批准并运行" });
  await expect.element(start).toBeEnabled();
  expect(document.querySelector(".project-resources")).toBeNull();
  await start.click();
  expect(approve).toHaveBeenCalledTimes(1);
});
