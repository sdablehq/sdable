import assert from "node:assert/strict";
import { test } from "vitest";
import { displayPoint } from "./displayPoint.ts";

test("contain-fit maps a resized display and rejects letterbox input", () => {
  const rect = { left: 20, top: 30, width: 720, height: 480 };
  const viewport = { width: 800, height: 600 };
  assert.equal(displayPoint(rect, viewport, 30, 100), null);
  assert.deepEqual(displayPoint(rect, viewport, 140, 110), { x: 100, y: 100 });
  assert.deepEqual(displayPoint(rect, viewport, 30, 100, true), { x: 0, y: 87.5 });
  assert.deepEqual(displayPoint({ ...rect, width: 600, height: 300 }, viewport, 170, 80), { x: 100, y: 100 });
});
