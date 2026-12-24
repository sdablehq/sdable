import { expect, test } from "vitest";
import { completeBrowserSet } from "../../material-inputs/browser-chromium.ts";

test("browser staging and reopening require exactly one native copy of each input", () => {
  const base = ["chromium-100", "chromium_headless_shell-100", "ffmpeg-1"];
  const windows = ["winldd-1007", ...base];
  expect(completeBrowserSet(base, "darwin")).toBe(true);
  expect(completeBrowserSet(windows, "win32")).toBe(true);
  expect(completeBrowserSet(base, "win32")).toBe(false);
  expect(completeBrowserSet(windows, "darwin")).toBe(false);
  for (const name of ["chromium-101", "../winldd-1007", "winldd", "unknown-5", null]) {
    expect(completeBrowserSet([...base, name], "win32")).toBe(false);
  }
});
