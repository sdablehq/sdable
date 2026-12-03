import assert from "node:assert/strict";
import { test } from "vitest";
import { serviceStateLabels, enumLabel } from "../../../apps/desktop/src/i18n/enumLabels.ts";

test("pending and stopping localize without changing unknown history values", { timeout: 120000 }, () => {
  assert.equal(enumLabel(serviceStateLabels,"pending","zh-CN"),"待启动");
  assert.equal(enumLabel(serviceStateLabels,"stopping","zh-CN"),"正在停止");
  assert.equal(enumLabel(serviceStateLabels,"pending","en-US"),"Pending");
  assert.equal(enumLabel(serviceStateLabels,"stopping","en-US"),"Stopping");
  assert.equal(enumLabel(serviceStateLabels,"future-state","zh-CN"),"future-state");
  assert.equal(enumLabel(serviceStateLabels,"constructor","en-US"),"constructor");
});
