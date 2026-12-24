import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { once } from "node:events";
import { createRequire } from "node:module";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";

const run = promisify(execFile);
const directory = await mkdtemp(join(tmpdir(), "预览 fixture "));
const server = spawn(process.execPath, ["previews/web/src/serve-static.ts", directory], {
  stdio: ["ignore", "pipe", "inherit"],
});
try {
  const lines = createInterface({ input: server.stdout });
  const [line] = await once(lines, "line", { signal: AbortSignal.timeout(10000) });
  const port = (JSON.parse(line) as { port: number }).port;
  assert.ok(Number.isInteger(port) && port > 0);
  const origin = "http://127.0.0.1:" + port;
  const results = [];
  for (const color of ["#296646", "#283040"]) {
    await writeFile(join(directory, "index.html"), "<!doctype html><body style='margin:0;height:900px;background:" + color + "'>fixture</body>");
    const output = join(directory, "capture-" + results.length + ".png");
    const { stdout } = await run(process.execPath, [
      "previews/web/src/preview-capture.ts", origin, "/", output, "--viewport", "540x360",
    ], { timeout: 45000, windowsHide: true });
    const record = JSON.parse(stdout) as { output: string; status: number; url: string };
    assert.equal(record.status, 200);
    assert.equal(record.url, origin + "/");
    assert.equal(record.output, output);
    const bytes = await readFile(output);
    assert.equal(bytes.readUInt32BE(16), 540);
    assert.equal(bytes.readUInt32BE(20), 900);
    results.push(bytes);
  }
  assert.notDeepEqual(results[0], results[1]);
  for (const scale of [1.5, 2]) {
    const output = join(directory, "scaled-" + scale + ".png");
    await run(process.execPath, [
      "previews/web/src/preview-capture.ts", origin, "/", output, "--viewport", "540x360",
      "--device-scale-factor", String(scale),
    ], { timeout: 45000, windowsHide: true });
    const bytes = await readFile(output);
    assert.equal(bytes.readUInt32BE(16), 540 * scale);
    assert.equal(bytes.readUInt32BE(20), 900 * scale);
  }
  const preview = createRequire(join(process.cwd(), "previews/web/package.json"));
  const record = join(directory, "browser", "preview-record.mjs");
  preview("esbuild").buildSync({
    entryPoints: ["previews/web/src/preview-record.ts"], bundle: true, platform: "node", format: "esm", outfile: record,
  });
  const helper = process.platform === "win32" ? "bundle-writer-lock.exe" : "bundle-writer-lock";
  const service = join(directory, "service-bundle");
  await mkdir(service);
  await copyFile(join(process.env.CARGO_TARGET_DIR ?? "target", "debug", helper), join(service, helper));
  const output = join(directory, "record.json");
  const core = join(preview.resolve("playwright-core/package.json"), "..", "index.mjs");
  await writeFile(join(directory, "index.html"), "<!doctype html><script>fetch('/payload.json')</script>");
  for (const version of [1, 2]) {
    await writeFile(join(directory, "payload.json"), JSON.stringify({ version }));
    const { stdout } = await run(process.execPath, [record, origin, "/", output], {
      env: { ...process.env, SDABLE_PLAYWRIGHT_CORE: core }, timeout: 45000, windowsHide: true,
    });
    assert.equal(JSON.parse(stdout).count, 1);
    const stored = JSON.parse(await readFile(output, "utf8"));
    assert.deepEqual(JSON.parse(stored.http[0].body), { version });
  }
  console.log("Verified local Web capture, full document height at 1x/1.5x/2x, changed content and recording replacement");
} finally {
  if (server.exitCode === null && server.signalCode === null) {
    const closed = once(server, "close");
    server.kill();
    await closed;
  }
  await rm(directory, { recursive: true, force: true });
}
