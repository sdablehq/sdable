import { mkdtempSync, realpathSync, rmSync, statSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { failureMessage } from "../contracts/value.ts";

export function allocateTemporaryStorage(env: NodeJS.ProcessEnv) {
  const configured = env.SDABLE_TEST_TEMP_ROOT;
  const base = configured ?? (process.platform === "darwin" ? "/tmp" : os.tmpdir());
  if (!base || !path.isAbsolute(base)) throw new Error("SDABLE_TEST_TEMP_ROOT must be an existing absolute directory");
  const canonicalBase = realpathSync(base);
  if (!statSync(canonicalBase).isDirectory()) throw new Error("SDABLE_TEST_TEMP_ROOT must be a directory");
  const directory = realpathSync(mkdtempSync(path.join(canonicalBase, "st-")));
  return {
    directory,
    environment: { TMPDIR: directory, TMP: directory, TEMP: directory },
    finish({ stopped, retain }: { stopped: boolean; retain?: string | undefined }) {
      const reason = !stopped ? "Process or native resource cleanup unconfirmed" : retain;
      if (reason) return { directory, retained: true, reason };
      try {
        rmSync(directory, { recursive: true, force: true });
        return { directory, retained: false };
      } catch (error) {
        return { directory, retained: true, reason: "Temporary storage cleanup failed", error: failureMessage(error) };
      }
    },
  };
}
