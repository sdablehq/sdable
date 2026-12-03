import assert from "node:assert/strict";
import { test } from "vitest";
import { updateResourceHistory } from "./attemptResourceHistory.ts";
import type { AttemptResourceMetrics } from "../../types/runtime.ts";

const sample = (sampledAtMs: number, generation = "first", processRssBytes = 100): AttemptResourceMetrics => ({
  sampledAtMs, generation, cpuCores: 0.5, processRssBytes, peakProcessRssBytes: processRssBytes,
  coverage: "ownedProcesses", diagnostics: [], processes: [],
});

test("generation changes and no resources clear previous observations and their peak", () => {
  const history = [sample(1000, "first", 800), sample(3000, "first", 900)];
  const restarted = updateResourceHistory(history, sample(5000, "second", 200));
  assert.deepEqual(restarted, [sample(5000, "second", 200)]);
  assert.equal(Math.max(...restarted.map(value => value.processRssBytes)), 200);
  const empty = updateResourceHistory(restarted, null);
  assert.deepEqual(empty, []);
  assert.deepEqual(updateResourceHistory(empty, sample(7000, "second", 100)), [sample(7000, "second", 100)]);
});

test("a cached sample does not add a point and the next observation resumes the trend", () => {
  const first = sample(1000);
  const history = updateResourceHistory([], first);
  assert.deepEqual(updateResourceHistory(history, { ...first }), [first]);
  assert.deepEqual(updateResourceHistory(history, sample(3000)), [first, sample(3000)]);
});

test("a cached snapshot replaces its projection when verified ownership or diagnostics change", () => {
  const diagnostic = { code: 30501, message: "helper unavailable", data: { errorId: "metrics-helper" } };
  const first = { ...sample(3000, "first", 10 * 1048576), diagnostics: [diagnostic] };
  const history = [sample(1000, "first", 5 * 1048576), first];
  const recovered = { ...sample(3000, "first", 100 * 1048576), cpuCores: 1.5,
    processes: [{ pid: 123, name: "helper", cpuCores: 1.5, rssBytes: 100 * 1048576 }] };
  const updated = updateResourceHistory(history, recovered);
  assert.equal(updated.length, history.length);
  assert.deepEqual(updated, [history[0], recovered]);
  assert.equal(Math.max(...updated.map(value => value.processRssBytes)), 100 * 1048576);
  const unavailable = { ...recovered, diagnostics: [diagnostic] };
  assert.deepEqual(updateResourceHistory(updated, unavailable), [history[0], unavailable]);
  assert.deepEqual(history, [history[0], first]);
});

test("the local window excludes old observations after a sampling gap and remains bounded", () => {
  const history = Array.from({ length: 60 }, (_, index) => sample(index * 2000));
  const continued = updateResourceHistory(history, sample(120_000));
  assert.equal(continued.length, 60);
  const first = continued[0];
  assert.ok(first);
  assert.equal(first.sampledAtMs, 2000);
  assert.deepEqual(updateResourceHistory(history, sample(250_000)), [sample(250_000)]);
});
