import { describe, expect, test } from "vitest";
import { nextTerminalWrite } from "./terminalTextSync";

describe("terminal text synchronization", () => {
  test("ignores an unchanged source text", () => {
    expect(nextTerminalWrite("one\n", "one\n")).toEqual({ kind: "none" });
  });

  test("appends only new output when the source extends what the terminal shows", () => {
    expect(nextTerminalWrite("one\n", "one\ntwo\n")).toEqual({ kind: "append", text: "two\n" });
  });

  test("resets when pause catch-up or rotation replaces the shown prefix", () => {
    expect(nextTerminalWrite("one\ntwo\n", "[truncated]\ntwo\n")).toEqual({ kind: "reset", text: "[truncated]\ntwo\n" });
  });
});
