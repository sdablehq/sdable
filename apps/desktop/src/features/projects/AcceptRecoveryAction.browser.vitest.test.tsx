import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { locales } from "../../i18n/locales";
import { AcceptRecoveryAction } from "./AcceptRecoveryAction";

const fixture = vi.hoisted(() => ({ read: vi.fn(), recover: vi.fn(async () => {}) }));
vi.mock("../../lib/desktopInvoke", () => ({ invoke: fixture.read }));
beforeEach(() => mockIPC(() => undefined, { shouldMockEvents: true }));
vi.mock("./AcceptInteraction", () => ({ useAcceptInteraction: () => ({ acceptFromCard: fixture.recover }) }));
const host = document.createElement("div");
document.body.append(host);
beforeEach(() => { document.body.append(host);  });
const t = locales["zh-CN"];
afterEach(async () => { await cleanupReact(); clearMocks(); vi.resetAllMocks(); });

test("按原验收身份读取，只有点击才校验原恢复依据", async () => {
  const base = { actionExecution: null, receipt: null, active: null, recovery: null, receiptDiagnostic: null };
  const target = { id: "c", projectId: "p", revision: 2, recoveryBasis: "original-basis" };
  fixture.read.mockResolvedValueOnce({ ...base, stage: "Done" })
    .mockResolvedValueOnce({ ...base, stage: "Ready", recovery: target })
    .mockResolvedValue({ ...base, stage: "Ready" });
  const draw = async (executionId: string) => (await renderReact(<AcceptRecoveryAction projectId="p" changeId="c" executionId={executionId} t={t} />, { container: host! }));
  await draw("old");
  await vi.waitFor(() => expect(host.textContent).toContain("原操作结果保持不变"));
  expect(host.textContent).not.toContain(t.recoverAccept);
  await draw("new");
  await vi.waitFor(() => expect(host.textContent).toContain(t.recoverAccept));
  expect(fixture.read).toHaveBeenLastCalledWith("get_accept_operation_observation", { projectId: "p", changeId: "c", executionId: "new", commandId: null }, { reportFailure: false });
  expect(fixture.recover).not.toHaveBeenCalled();
  await userEvent.click(host.querySelector("button")!);
  expect(fixture.recover).toHaveBeenCalledExactlyOnceWith(target, expect.any(Function), expect.any(Function));
  await draw("missing");
  await vi.waitFor(() => expect(host.textContent).toContain("无法确定原操作的恢复资格"));
  await userEvent.click(host.querySelector("button")!);
  await vi.waitFor(() => expect(fixture.read).toHaveBeenCalledTimes(4));
});
