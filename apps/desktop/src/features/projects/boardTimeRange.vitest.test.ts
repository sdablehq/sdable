import assert from "node:assert/strict";
import { onTestFinished, test, vi } from "vitest";
import { boardTimePreset, boardTimeRange } from "./boardTimeRange.ts";

test("presets preserve relative intent until a query samples the clock", () => {
  assert.deepEqual(boardTimePreset("7"), { start: "now-7d", end: "now" });
  assert.deepEqual(boardTimePreset("30"), { start: "now-30d", end: "now" });
  assert.deepEqual(boardTimePreset("today"), { start: "now/d", end: "now" });
  const selection = boardTimePreset("7");
  for (const now of [new Date(2026, 8, 22, 17, 32, 18, 567), new Date(2026, 8, 24, 19, 45, 1, 123)]) {
    const start = new Date(now); start.setDate(start.getDate() - 7);
    assert.deepEqual(boardTimeRange(selection, now), {
      stageEnteredFromMs: start.getTime(), stageEnteredBeforeMs: now.getTime() + 1,
    });
  }
});

test("now includes a Draft committed in the sampled millisecond and excludes the future", () => {
  const now = new Date(2026, 8, 22, 17, 32, 18, 567);
  const range = boardTimeRange(boardTimePreset("7"), now);
  const { stageEnteredFromMs, stageEnteredBeforeMs } = range;
  assert.ok(stageEnteredFromMs !== undefined && stageEnteredBeforeMs !== undefined);
  const matches = (time: number) => time >= stageEnteredFromMs && time < stageEnteredBeforeMs;
  assert.equal(matches(now.getTime()), true);
  assert.equal(matches(now.getTime() - 1), true);
  assert.equal(matches(now.getTime() + 1), false);
  assert.equal(matches(stageEnteredFromMs - 1), false);
});

test("today starts at local midnight and remains valid exactly at midnight", () => {
  const midnight = new Date(2026, 8, 23);
  assert.deepEqual(boardTimeRange(boardTimePreset("today"), midnight), {
    stageEnteredFromMs: midnight.getTime(), stageEnteredBeforeMs: midnight.getTime() + 1,
  });
  const later = new Date(2026, 8, 23, 19, 42, 30, 789);
  assert.deepEqual(boardTimeRange(boardTimePreset("today"), later), {
    stageEnteredFromMs: midnight.getTime(), stageEnteredBeforeMs: later.getTime() + 1,
  });
});

test("absolute bounds never move and a fixed-start-to-now range only advances its end", () => {
  const selection = { start: "2026-09-01T10:15:22", end: "2026-09-20T10:15:22" };
  const first = new Date(2026, 8, 22, 10, 15, 22, 987);
  const later = new Date(2026, 8, 23, 10, 15, 22, 987);
  const expected = { stageEnteredFromMs: new Date(selection.start).getTime(), stageEnteredBeforeMs: new Date(selection.end).getTime() };
  assert.deepEqual(boardTimeRange(selection, first), expected);
  assert.deepEqual(boardTimeRange(selection, later), expected);
  assert.deepEqual(boardTimeRange({ ...selection, end: "now" }, later), {
    stageEnteredFromMs: expected.stageEnteredFromMs, stageEnteredBeforeMs: later.getTime() + 1,
  });
});

test("invalid dates, unsupported expressions and reverse ranges are rejected", () => {
  const now = new Date(2026, 8, 22);
  for (const [start, end] of [
    ["2026-02-30T00:00", "2026-03-01T00:00"], ["2026-03-02T00:00", "2026-03-01T00:00"],
    ["", "now"], ["2026-03-01T00:00", "2026-03-01T00:00"],
    ["2026-09-23T00:00", "now"], ["now-1y", "now"], ["now-7d", "2026-09-22T25:00"],
  ] as const) assert.throws(() => boardTimeRange({ start, end }, now));
  assert.throws(() => boardTimeRange(boardTimePreset("7"), new Date(NaN)));
});

test("relative days and fixed windows preserve local DST boundaries", () => {
  onTestFinished(() => { vi.unstubAllEnvs(); });
  vi.stubEnv("TZ", "America/New_York");
  for (const [start, end, hours] of [["2026-03-08", "2026-03-09", 23], ["2026-11-01", "2026-11-02", 25]] as const) {
    const range = boardTimeRange({ start: `${start}T00:00`, end: `${end}T00:00` });
    assert.ok(range.stageEnteredFromMs !== undefined && range.stageEnteredBeforeMs !== undefined);
    assert.equal(range.stageEnteredBeforeMs - range.stageEnteredFromMs, hours * 3600000);
  }
  for (const [month, day, hours] of [[2, 9, 167], [10, 2, 169]] as const) {
    const now = new Date(2026, month, day, 12, 30, 0, 123);
    const range = boardTimeRange(boardTimePreset("7"), now);
    assert.ok(range.stageEnteredFromMs !== undefined && range.stageEnteredBeforeMs !== undefined);
    assert.equal(range.stageEnteredBeforeMs - range.stageEnteredFromMs, hours * 3600000 + 1);
  }
  assert.throws(() => boardTimeRange({ start: "2026-03-08T02:30", end: "now" }, new Date(2026, 2, 9)));
});
