import assert from "node:assert/strict";
import { test } from "vitest";
import { template, validate, environment } from "@sdable/service-runtime/configuration";

test("Bundle supplies and validates all three migrated scenarios", () => {
  for (const kind of ["backend","web","tauri"] as const) {
    const config=template(kind);
    assert.equal(config.kind,kind);
    assert.equal("id" in config,false);
    assert.equal(validate(config).presentation,kind === "tauri" ? "nativeWindow" : kind === "web" ? "embeddedWeb" : null);
  }
  assert.equal(template("backend").execution.kind,"appleContainer");
  assert.equal(template("tauri").execution.kind,"hostProcess");
});
test("Bundle resolves declared ready dependencies and refuses unavailable endpoints",()=>{
  const config={...template("web"),environment:'BACKEND_URL=${services.backend.url}'};
  assert.deepEqual(environment(config,[{serviceId:"backend",state:"ready",endpoint:"http://127.0.0.1:4000"}]),{BACKEND_URL:"http://127.0.0.1:4000"});
  assert.throws(()=>environment(config,[]),/not ready/);
});
