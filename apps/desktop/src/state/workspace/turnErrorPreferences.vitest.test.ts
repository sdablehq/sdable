import { afterEach, expect, test, vi } from "vitest";
import { clearTurnErrorPreferences, dismissTurnError, readTurnErrorDismissed, turnErrorKey } from "./turnErrorPreferences";

afterEach(() => vi.unstubAllGlobals());
test("精确身份保存和定向清理，不依赖诊断内容", () => {
  const entries = new Map<string, string>();
  vi.stubGlobal("localStorage", { get length() { return entries.size; }, key: (i: number) => [...entries.keys()][i] ?? null, getItem: (key: string) => entries.get(key) ?? null, setItem: (key: string, value: string) => entries.set(key, value), removeItem: (key: string) => entries.delete(key) });
  dismissTurnError("p", "s", "t"); dismissTurnError("p", "s2", "t"); dismissTurnError("p2", "s", "t");
  expect(readTurnErrorDismissed("p", "s", "t")).toBe(true);
  expect(readTurnErrorDismissed("p", "s", "t2")).toBe(false);
  expect(turnErrorKey("p", "s:x", "t")).not.toBe(turnErrorKey("p", "s", "x:t"));
  clearTurnErrorPreferences("p", "s");
  expect(readTurnErrorDismissed("p", "s", "t")).toBe(false);
  expect(readTurnErrorDismissed("p", "s2", "t")).toBe(true);
  clearTurnErrorPreferences("p");
  expect(readTurnErrorDismissed("p2", "s", "t")).toBe(true);
});
test("存储故障向调用方传播，不清空其他记录", () => {
  const remove = vi.fn();
  vi.stubGlobal("localStorage", { getItem: () => { throw new Error("read failed"); }, setItem: () => { throw new Error("write failed"); }, removeItem: remove });
  expect(() => readTurnErrorDismissed("p", "s", "t")).toThrow("read failed");
  expect(() => dismissTurnError("p", "s", "t")).toThrow("write failed");
  expect(remove).not.toHaveBeenCalled();
});
