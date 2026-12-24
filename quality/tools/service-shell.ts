import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { executionScript, shellArguments, userShell } from "@sdable/service-runtime/shell";

import { runComponent } from "@sdable/service-runtime/run-path";

assert.equal(runComponent("Test-17::页面~a", true), "run-v1-~54est-17~3a~3a~e9~a1~b5~e9~9d~a2~7ea");
assert.equal(runComponent("Test-17::页面~a", false), "Test-17::页面~a");
const shell = userShell();
const directory = mkdtempSync(join(tmpdir(), "测试 ' service "));
try {
  const phaseFile = join(directory, "phase");
  const value = "测试 a'b \"c\" $HOME & exit 1";
  const script = executionScript({
    start: "printf '%s' \"$FIXTURE\" > result; exit 23",
    directory, phaseFile, environment: { FIXTURE: value },
  });
  const result = spawnSync(shell, shellArguments(shell, script), { encoding: "utf8", timeout: 15000, env: { ...process.env, ZDOTDIR: directory } });
  if (result.error) throw result.error;
  assert.equal(result.status, 23);
  assert.equal(readFileSync(phaseFile, "utf8"), "start");
  assert.equal(readFileSync(join(directory, "result"), "utf8"), value);
  assert.throws(() => shellArguments("cmd.exe", script), /Unsupported/);
} finally {
  rmSync(directory, { recursive: true, force: true });
}
