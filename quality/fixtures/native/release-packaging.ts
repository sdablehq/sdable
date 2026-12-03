import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import type { TestContext } from "vitest";

export function releasePackagingFixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), "sdable-release-packaging-"));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const write = (name: string, contents: string | Uint8Array = "") => {
    const path = join(root, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, contents);
    return path;
  };
  return { root, write };
}
