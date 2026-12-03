import { page } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup, render } from "vitest-browser-react/pure";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { createProjectStore } from "../../state/project/projectStore";
import { useCardPreparation } from "./useCardPreparation";
import { CardActionBlockedDialog } from "./CardActionBlockedDialog";
import { locales } from "../../i18n/locales";
import { useProjectEntryLifecycleActions } from "./useProjectEntryLifecycleActions";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import type { CheckItem } from "../../types/checks";

let host: HTMLDivElement;
beforeEach(() => { host = document.body.appendChild(document.createElement("div")); });
afterEach(async () => { await cleanup(); vi.resetAllMocks(); clearMocks(); });

test("同一卡片只进入一次 owner，离开后迟到结果不会继续操作", async () => {
  const scope = createProjectStore("p");
  const change = changeFixture({ id: "c", projectId: "p", stage: "Draft", revision: 1 });
  const ipc = vi.fn((command: string) => { throw new Error(command); });
  mockIPC(ipc);
  let finish!: () => void;
  const gate = new Promise<void>(resolve => { finish = resolve; });
  const execute = vi.fn();
  const run = vi.fn<import("./useCardPreparation").CardActionRun>(async (_target, stillNeeded) => {
    await gate;
    if (stillNeeded()) execute();
  });
  let owner!: ReturnType<typeof useCardPreparation>;
  function Page({ identity }: { identity: string }) { owner = useCardPreparation(scope, identity); return null; }
  await render(<Page identity="board" />, { container: host });
  let first!: Promise<void>;
  flushSync(() => { first = owner.prepare(change, "approveAndRun", run); void owner.prepare(change, "approveAndRun", run); });
  expect(run).toHaveBeenCalledOnce();
  expect(owner.pending.c).toBe("approveAndRun");
  await render(<Page identity="another" />, { container: host });
  finish();
  await first;
  expect(execute).not.toHaveBeenCalled();
  expect(ipc).not.toHaveBeenCalled();
});

test("不同卡片保留各自 owner 返回的阻碍", async () => {
  const scope = createProjectStore("p");
  const a = changeFixture({ id: "a", projectId: "p", stage: "Draft", revision: 1 });
  const b = changeFixture({ id: "b", projectId: "p", stage: "Draft", revision: 1 });
  let owner!: ReturnType<typeof useCardPreparation>;
  function Page() { owner = useCardPreparation(scope, "board"); return null; }
  await render(<Page />, { container: host });
  await owner.prepare(a, "approveAndRun", (_target, _current, feedback) => feedback({ kind: "failure", reason: new Error("failure a") }));
  await owner.prepare(b, "approveAndRun", (_target, _current, feedback) => feedback({ kind: "failure", reason: new Error("failure b") }));
  await vi.waitFor(() => expect(owner.block?.change.id).toBe("a"));
  expect(owner.block?.problem).toMatchObject({ kind: "failure", reason: new Error("failure a") });
  flushSync(() => owner.dismissBlock());
  expect(owner.block?.change.id).toBe("b");
  expect(owner.block?.problem).toMatchObject({ kind: "failure", reason: new Error("failure b") });
});

test("Accept owner 返回的真实准入拒绝显示 Change 和原因", async () => {
  const scope = createProjectStore("p");
  const change = changeFixture({ id: "c", title: "Reviewable Change", projectId: "p", stage: "Ready", revision: 1 });
  let finish!: () => void;
  const gate = new Promise<void>(resolve => { finish = resolve; });
  const t = locales["en-US"];
  const run = vi.fn<import("./useCardPreparation").CardActionRun>(async (_target, _current, feedback) => {
    await gate;
    feedback({ kind: "capability", decision: { status: "blocked", reason: "cleanupPending" } });
  });
  function Page() {
    const owner = useCardPreparation(scope, "board");
    return <><button type="button" disabled={Boolean(owner.pending.c)} onClick={() => { void owner.prepare(change, "accept", run); }}>
      {owner.pending.c ? t.acceptCheckingLabel : t.acceptChange}
    </button>{owner.block && <CardActionBlockedDialog block={owner.block} t={t} locale="en-US" onClose={owner.dismissBlock}
      onOpenDefinition={() => {}} onOpenSettings={() => {}} />}</>;
  }
  await render(<Page />, { container: host });
  expect(run).not.toHaveBeenCalled();
  await page.getByRole("button", { name: t.acceptChange }).click();
  await expect.element(page.getByRole("button", { name: t.acceptCheckingLabel })).toBeDisabled();
  expect(run).toHaveBeenCalledOnce();
  finish();
  const dialog = page.getByRole("dialog", { name: t.acceptChange });
  await expect.element(dialog).toBeVisible();
  await expect.element(dialog.getByText(change.title)).toBeVisible();
  await expect.element(dialog.getByText("Cleanup is still pending for this Change.")).toBeVisible();
  await dialog.getByRole("button", { name: t.close }).click();
  await expect.element(dialog).not.toBeInTheDocument();
});

test("Recover Startup IPC 返回真实阻碍时，未选中 Change 的 Board 仍显示检查弹窗", async () => {
  const scope = createProjectStore("p");
  const workspace = createWorkspaceStore();
  workspace.selectProject("p");
  const change = changeFixture({ id: "c", title: "Recoverable Change", projectId: "p", stage: "Draft", revision: 1 });
  const t = locales["en-US"];
  const check: CheckItem = { id: "node", title: "Node runtime", state: { status: "settled", conclusion: {
    kind: "blocked", reason: { code: "runtimeMissing", message: "The required Node runtime is missing.", details: [] },
  } } };
  const recover = vi.fn((_payload: unknown) => ({ unready: { components: [], checks: [check] } }));
  mockIPC((command, payload) => {
    if (command === "get_startup_recovery_operation") {
      expect(payload).toEqual({ projectId: "p", changeId: "c" });
      return { id: "action-startup", projectId: "p", changeId: "c", sourceCommandId: "original-startup", revision: 2 };
    }
    if (command === "recover_startup") return recover(payload);
    throw new Error("Unexpected IPC: " + command);
  });
  const noop = () => {};
  function Page() {
    const owner = useCardPreparation(scope, "board");
    const lifecycle = useProjectEntryLifecycleActions({
      projectScope: scope, selectedProject: { id: "p", name: "Project", sourcePath: "/project", sdablePath: "/project/.sdable",
        managementPath: "/project/.sdable", gitStatus: "existing", available: true },
      selectedChange: null, selectedAttempt: null, selectedAttemptService: null, changeRuntimeById: {}, acceptProgress: null,
      locale: "en-US", t, activeSessionSpace: "changes",
      selectedProjectIdRef: { current: "p" }, selectedChatSessionIdRef: { current: null }, setSelectedChangeId: noop,
      setSessionActivationError: noop, setChatSurface: noop, setWorkspaceView: noop,
      setError: noop, navigatePage: noop,
    });
    return <><button type="button" onClick={() => { void lifecycle.recoverStartupFor(change, problem => owner.showBlock(change, "resume", problem)); }}>{t.resumeChange}</button>
      {owner.block && <CardActionBlockedDialog block={owner.block} t={t} locale="en-US" onClose={owner.dismissBlock}
        onOpenDefinition={noop} onOpenSettings={noop} />}</>;
  }
  await render(<WorkspaceStoreContext.Provider value={workspace}><Page /></WorkspaceStoreContext.Provider>, { container: host });
  await page.getByRole("button", { name: t.resumeChange }).click();
  const dialog = page.getByRole("dialog", { name: t.startChange });
  await expect.element(dialog.getByText(change.title)).toBeVisible();
  await expect.element(dialog.getByText("The required Node runtime is missing.")).toBeInTheDocument();
  expect(recover).toHaveBeenCalledExactlyOnceWith({ projectId: "p", changeId: "c", outputLocale: "en-US", commandId: "original-startup", play: false });
});
