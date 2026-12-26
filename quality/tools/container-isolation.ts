// Candidate-engine acceptance only. Never mount a checkout, credentials or the Docker socket.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const image = "busybox@sha256:5b0da975d434fb4475a57a353c505122dffbe8b066b7414a3a4391e20bc41028";
function command(...args: string[]) {
  return execFileSync("docker", args, { encoding: "utf8", timeout: 30_000, windowsHide: true }).trim();
}
const endpoint = process.env.DOCKER_HOST || command("context", "inspect", "--format", "{{.Endpoints.docker.Host}}");
if (!/^(unix|npipe):\/\/\//.test(endpoint)) throw new Error("Container test requires a local engine");
const docker = (...args: string[]) => command("--host", endpoint, ...args);
const server = docker("version", "--format", "{{.Server.Os}}/{{.Server.Arch}}");
assert.match(server, /^linux\//);
const imageBytes = Number(docker("image", "inspect", image, "--format", "{{.Size}}"));
const root = mkdtempSync(join(tmpdir(), "sdable 隔离 "));
const fixtures = join(root, "project ' one");
const owner = randomUUID();
const label = "sdable.test=" + owner;
const ids = () => docker("ps", "-aq", "--no-trunc", "--filter", "label=" + label).split(/\s+/).filter(Boolean);
function stop(id: string) {
  assert.match(id, /^[0-9a-f]{64}$/);
  docker("rm", "-f", id);
  assert.ok(!ids().includes(id));
}
async function launch(attempt: string) {
  const started = performance.now();
  const id = docker("run", "--pull=never", "--detach", "--label", label, "--read-only",
    "--user", "65534:65534", "--cap-drop=ALL", "--security-opt=no-new-privileges", "--pids-limit=32",
    "--memory=64m", "--tmpfs", "/data:rw,noexec,nosuid,size=8m", "--publish", "127.0.0.1::8080",
    "--mount", "type=bind,source=" + fixtures + ",target=/project,readonly", image, "sh", "-ec",
    'test ! -e /data/index.html; test ! -e /var/run/docker.sock; test ! -e /project/../private; ' +
    'if touch /project/write-test 2>/dev/null || touch /write-test 2>/dev/null; then exit 2; fi; ' +
    'cat /project/input > /data/index.html; echo "$1" >> /data/index.html; exec httpd -f -p 8080 -h /data', "sh", attempt);
  const address = docker("port", id, "8080/tcp");
  assert.match(address, /^127\.0\.0\.1:\d+$/);
  const url = "http://" + address;
  for (let i = 0; i < 40; i++) {
    const response = await fetch(url, { redirect: "error", signal: AbortSignal.timeout(500) }).catch(() => undefined);
    if (response) {
      assert.equal(await response.text(), owner + attempt + "\n");
      return { id, url, elapsed: Math.round(performance.now() - started) };
    }
    await delay(150);
  }
  throw new Error("Container did not become ready");
}
try {
  mkdirSync(fixtures);
  writeFileSync(join(root, "private"), "outside the mount");
  writeFileSync(join(fixtures, "input"), owner);
  const first = await launch("first");
  const other = await launch("other");
  assert.notEqual(first.url, other.url);
  stop(first.id);
  assert.equal(await (await fetch(other.url, { signal: AbortSignal.timeout(2000) })).text(), owner + "other\n");
  const next = await launch("restart");
  stop(other.id);
  stop(next.id);
  assert.deepEqual(ids(), []);
  assert.deepEqual(readdirSync(fixtures), ["input"]);
  assert.equal(readFileSync(join(fixtures, "input"), "utf8"), owner);
  console.log(JSON.stringify({ host: process.platform, arch: process.arch, server, image, imageBytes,
    startMs: first.elapsed, concurrentMs: other.elapsed, restartMs: next.elapsed, remaining: 0 }));
} finally {
  for (const id of ids()) stop(id);
  rmSync(root, { recursive: true, force: true });
}
