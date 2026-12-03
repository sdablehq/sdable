import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { recoverChangeExecution } from "./executionRecovery";

beforeEach(() => { vi.stubGlobal("window", { localStorage: { getItem: () => "zh-CN" } }); });
afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("恢复批准把精确依据和命令身份原样传给 Host", async () => {
  mockIPC((command, args) => {
    expect(command).toBe("recover_change_execution");
    expect(args).toEqual({ projectId: "P", changeId: "C", confirmationBasis: "exact-token", outputLocale: "zh-CN", commandId: "same-command" });
    return { code: 0, data: { sessionId: "S", services: [] }, message: "" };
  });
  const result = await recoverChangeExecution("P", "C", "exact-token", "zh-CN", "same-command");
  expect(result).toMatchObject({ sessionId: "S" });
});
