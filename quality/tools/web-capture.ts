import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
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
  console.log("Verified local Web capture, full document height and changed content");
} finally {
  if (server.exitCode === null && server.signalCode === null) {
    const closed = once(server, "close");
    server.kill();
    await closed;
  }
  await rm(directory, { recursive: true, force: true });
}
