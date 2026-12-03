import assert from "node:assert/strict";
import { test } from "vitest";
import { AppResponseError, diagnosticIncident, formatActionError, isAppResponse } from "../../../apps/desktop/src/lib/errors.ts";
import { ERROR_CATALOG, ERROR_CODES } from "../../../apps/desktop/src/lib/errorCatalog.ts";

test("frontend response errors preserve code and data while displaying message", () => {
  const response = {
    code: 40_003,
    data: { changeId: "change:missing" },
    message: "没有找到这个 Change。",
  };
  assert.equal(isAppResponse(response), true);
  const error = new AppResponseError(response);
  assert.equal(error.code, 40_003);
  assert.deepEqual(error.data, { changeId: "change:missing" });
  assert.match(formatActionError(error, "未知错误"), /^\[40003 · D-[A-Z0-9-]+] 没有找到这个 Change。$/);
  assert.deepEqual(diagnosticIncident(error.incidentId)?.data, { changeId: "change:missing" });
});

test("the frontend error catalog owns stable five-digit domain codes", () => {
  assert.equal(ERROR_CODES.projectNotRegistered, 20_001);
  assert.equal(ERROR_CODES.changeStaleRevision, 40_001);
  assert.equal(ERROR_CODES.previewEnvironmentBlocked, 50_001);
  assert.equal(ERROR_CODES.acceptFailed, 80_001);
  assert.equal(ERROR_CODES.internalCommandFailed, 90_001);
  const codes = Object.values(ERROR_CODES);
  assert.equal(new Set(codes).size, codes.length);
  for (const code of codes) {
    assert.ok(code >= 10_001 && code <= 99_999, `${code} must be a five-digit failure code`);
    assert.ok(ERROR_CATALOG[code], `${code} must have a frontend mapping`);
  }
});
