import assert from "node:assert/strict";
import { chmodSync, copyFileSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { homedir } from "node:os";

export function isolateCodexAuthentication(temporary: string, sourceHome = process.env.CODEX_HOME ?? join(homedir(), ".codex")) {
  const destination = join(temporary, "codex-profile");
  assert.ok(!existsSync(destination), "Native test profile must be fresh");
  mkdirSync(destination, { mode: 0o700 });
  const auth = join(destination, "auth.json");
  try { copyFileSync(join(sourceHome, "auth.json"), auth); chmodSync(auth, 0o600); }
  catch { rmSync(destination, { recursive: true, force: true }); throw new Error("Native test authentication material is unavailable"); }
  return { directory: destination, cleanup: () => rmSync(auth, { force: true }) };
}
