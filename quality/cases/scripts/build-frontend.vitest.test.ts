import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { buildFrontend } from "../../../apps/desktop/scripts/build-frontend.ts";


interface FileState { bytes: Buffer; mode: number; mtimeNs: bigint }
function files(root: string) {
  const result = new Map<string, FileState>();
  function visit(directory: string, prefix = "") {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const name = `${prefix}${entry.name}`;
      const path = join(directory, entry.name);
      if (entry.isDirectory()) visit(path, `${name}/`);
      else {
        assert.ok(entry.isFile(), `unexpected output type: ${name}`);
        const stat = statSync(path, { bigint: true });
        result.set(name, { bytes: readFileSync(path), mode: Number(stat.mode & 0o777n), mtimeNs: stat.mtimeNs });
      }
    }
  }
  visit(root);
  return result;
}

function contentAndMode(tree: Map<string, FileState>) {
  return [...tree].map(([name, { bytes, mode }]) => [name, bytes, mode]);
}

test("real Vite build preserves unchanged dist while replacing changed and damaged outputs", { timeout: 180_000 }, async (t) => {
  const root = mkdtempSync(join(tmpdir(), "sdable-frontend-build-"));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const appRoot = join(root, "apps/desktop");
  mkdirSync(join(appRoot, "public"), { recursive: true });
  writeFileSync(join(appRoot, "index.html"), '<div id="app"></div><script type="module" src="/main.js"></script>');
  writeFileSync(join(appRoot, "main.js"), "console.log(__MODE__);\n");
  writeFileSync(join(appRoot, "public/asset.txt"), "public asset\n");
  writeFileSync(join(appRoot, "vite.config.mjs"),
    'export default ({ mode }) => ({ base: "/configured/", define: { __MODE__: JSON.stringify(mode) } });\n');

  await buildFrontend(appRoot);
  const dist = join(appRoot, "dist");
  const first = files(dist);
  assert.match(readFileSync(join(dist, "index.html"), "utf8"), /\/configured\/assets\//);
  assert.equal(readFileSync(join(dist, "asset.txt"), "utf8"), "public asset\n");
  assert.ok([...first.values()].some(({ bytes }) => bytes.includes(Buffer.from("production"))));

  await buildFrontend(appRoot);
  assert.deepEqual(files(dist), first, "unchanged output bytes, modes and mtimes must remain unchanged");

  writeFileSync(join(dist, "asset.txt"), "damaged\n");
  unlinkSync(join(dist, "index.html"));
  writeFileSync(join(dist, "obsolete.txt"), "obsolete\n");
  await buildFrontend(appRoot);
  assert.deepEqual(contentAndMode(files(dist)), contentAndMode(first), "retry repairs damage and removes stale output");

  writeFileSync(join(appRoot, "main.js"), "console.log(__MODE__, 'updated');\n");
  await buildFrontend(appRoot);
  const changed = files(dist);
  assert.notDeepEqual(contentAndMode(changed), contentAndMode(first));
  assert.ok([...changed.values()].some(({ bytes }) => bytes.includes(Buffer.from("updated"))));

  writeFileSync(join(appRoot, "main.js"), "import './missing.js';\n");
  await assert.rejects(buildFrontend(appRoot));
  assert.deepEqual(files(dist), changed, "a failed Vite build must not publish any output");
});
