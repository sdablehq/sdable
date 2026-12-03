import assert from "node:assert/strict";
import { test } from "vitest";
import { formatChangeTime, stageEntryTime } from "../../../apps/desktop/src/features/projects/changeTemporalFacts.ts";

test("time display preserves exact known instants and hides unknown", () => {
  assert.deepEqual(formatChangeTime(null, "detail"), { text: "" });
  assert.deepEqual(formatChangeTime(undefined, "board"), { text: "" });
  assert.deepEqual(formatChangeTime(NaN, "board"), { text: "" });
  const epoch = formatChangeTime(0, "detail");
  assert.equal(epoch.dateTime, "1970-01-01T00:00:00.000Z");
  assert.match(epoch.text, /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/);
});

test("board formatting switches at local midnight and seven calendar days", () => {
  const value = new Date(2026, 8, 4, 9, 5, 7).getTime();
  const at = (day: number, hour: number, minute = 0) => new Date(2026, 8, day, hour, minute).getTime();
  assert.equal(formatChangeTime(value, "board", at(4, 23, 59)).text, "09:05");
  assert.equal(formatChangeTime(at(5, 9), "board", at(4, 23, 59)).text, "09:00");
  assert.equal(formatChangeTime(value, "board", at(5, 0)).text, "1 day ago");
  assert.equal(formatChangeTime(value, "board", at(6, 0)).text, "2 days ago");
  assert.equal(formatChangeTime(value, "board", at(10, 23, 59)).text, "6 days ago");
  assert.equal(formatChangeTime(value, "board", at(11, 0)).text, "2026-09-04 09:05:07");
  assert.equal(formatChangeTime(value, "board", at(12, 0)).text, "2026-09-04 09:05:07");
  assert.equal(formatChangeTime(value, "detail", at(12, 0)).text, "2026-09-04 09:05");
  assert.equal(formatChangeTime(value, "detail", value).text, "2026-09-04 09:05");
});

test("cancelled cards always show the complete local timestamp", () => {
  const value = new Date(2026, 8, 4, 23, 59, 7).getTime();
  for (const now of [new Date(2026, 8, 4, 23, 59).getTime(), new Date(2026, 8, 5, 0).getTime(), new Date(2026, 8, 14, 0).getTime()]) {
    const formatted = formatChangeTime(value, "cancelled", now);
    assert.equal(formatted.text, "2026-09-04 23:59:07");
    assert.equal(formatted.dateTime, new Date(value).toISOString());
  }
});

test("stage nodes consume only known authority entry times", () => {
  const change = { stage: "Running" as const, stageEnteredAtMs: 40, stageEntryTimes: { Draft: 10, Running: 40, Ready: 30 } };
  assert.equal(stageEntryTime(change, "Draft"), 10);
  assert.equal(stageEntryTime(change, "Running"), 40);
  assert.equal(stageEntryTime(change, "Ready"), 30);
  assert.equal(stageEntryTime(change, "Done"), null);
  assert.equal(stageEntryTime({ stage: "Running", stageEnteredAtMs: 20 }, "Draft"), null);
});
