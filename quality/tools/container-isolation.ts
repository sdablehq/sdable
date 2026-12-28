// Candidate-engine acceptance only. Never mount a checkout, credentials or the Docker socket.
import { executionScript } from "@sdable/service-runtime/shell";
import { template, validate } from "@sdable/service-runtime/configuration";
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
if (!/^unix:\/\/\/[^/]/.test(endpoint) && !/^npipe:\/\/\/\/\.\/pipe\/[A-Za-z0-9_.-]+$/.test(endpoint)) throw new Error("Container test requires a local engine");
const docker = (...args: string[]) => command("--host", endpoint, ...args);
const server = docker("version", "--format", "{{.Server.Os}}/{{.Server.Arch}}");
assert.match(server, /^linux\//);
const imageBytes = Number(docker("image", "inspect", image, "--format", "{{.Size}}"));
const root = mkdtempSync(join(tmpdir(), "sdable 隔离 "));
const firstProject = { directory: join(root, "project ' one"), marker: randomUUID() };
const secondProject = { directory: join(root, "project two"), marker: randomUUID() };
const owner = randomUUID();
const label = "sdable.test=" + owner;
const ids = () => docker("ps", "-aq", "--no-trunc", "--filter", "label=" + label).split(/\s+/).filter(Boolean);
function stop(id: string) {
  assert.match(id, /^[0-9a-f]{64}$/);
  if (!ids().includes(id)) throw new Error("Refusing to remove an unowned container");
  docker("rm", "-f", id);
  assert.ok(!ids().includes(id));
}
async function launch(project: typeof firstProject, attempt: string) {
  const started = performance.now();
  const config = template("web", "darwin");
  config.execution.imageReference = image;
  config.execution.workspaceTarget = "/project";
  config.port = 8080;
  config.setup = "test ! -e /data/index.html && test ! -e /var/run/docker.sock && test ! -e /project/../private && " +
    "! touch /project/write-test 2>/dev/null && ! touch /write-test 2>/dev/null && " +
    'cat /project/input > /data/index.html && echo "$ATTEMPT" >> /data/index.html';
  config.start = 'exec httpd -f -p "$PORT" -h /data';
  validate(config);
  const script = executionScript({ start: config.start, setup: config.setup, directory: config.execution.workspaceTarget,
    phaseFile: "/data/phase", environment: { PORT: String(config.port), ATTEMPT: attempt } });
  if (/[,\r\n]/.test(project.directory)) throw new Error("Invalid Docker bind source");
  const id = docker("run", "--pull=never", "--detach", "--label", label, "--read-only",
    "--user", "65534:65534", "--cap-drop=ALL", "--security-opt=no-new-privileges", "--pids-limit=32",
    "--memory=64m", "--tmpfs", "/data:rw,noexec,nosuid,size=8m", "--publish", "127.0.0.1::8080",
    "--mount", "type=bind,source=" + project.directory + ",target=/project,readonly", config.execution.imageReference, "sh", "-c", script);
  const address = docker("port", id, "8080/tcp");
  assert.match(address, /^127\.0\.0\.1:\d+$/);
  const url = "http://" + address;
  for (let i = 0; i < 40; i++) {
    const response = await fetch(url, { redirect: "error", signal: AbortSignal.timeout(500) }).catch(() => undefined);
    if (response) {
      assert.equal(await response.text(), project.marker + attempt + "\n");
      const elapsed = Math.round(performance.now() - started);
      assert.equal(docker("exec", id, "cat", "/data/phase"), "start");
      const writable = Number(docker("inspect", "--size", "--format", "{{.SizeRw}}", id));
      assert.ok(Number.isSafeInteger(writable) && writable >= 0);
      return { id, url, elapsed, writable };
    }
    await delay(150);
  }
  throw new Error("Container did not become ready");
}
try {
  writeFileSync(join(root, "private"), "outside the mount");
  for (const project of [firstProject, secondProject]) {
    mkdirSync(project.directory);
    writeFileSync(join(project.directory, "input"), project.marker);
  }
  const first = await launch(firstProject, "first");
  const other = await launch(secondProject, "other");
  assert.notEqual(first.url, other.url);
  // Reopen from a fresh client process and test ownership and graceful termination.
  assert.deepEqual(ids().sort(), [first.id, other.id].sort());
  assert.throws(() => stop("0".repeat(64)), /unowned/);
  docker("stop", "--time", "2", first.id);
  assert.equal(docker("inspect", "--format", "{{.State.Running}}", first.id), "false");
  stop(first.id);
  assert.equal(await (await fetch(other.url, { redirect: "error", signal: AbortSignal.timeout(2000) })).text(), secondProject.marker + "other\n");
  const next = await launch(firstProject, "restart");
  stop(other.id);
  stop(next.id);
  assert.deepEqual(ids(), []);
  for (const project of [firstProject, secondProject]) {
    assert.deepEqual(readdirSync(project.directory), ["input"]);
    assert.equal(readFileSync(join(project.directory, "input"), "utf8"), project.marker);
  }
  console.log(JSON.stringify({ host: process.platform, arch: process.arch, server, image, imageBytes,
    writableBytes: first.writable, startMs: first.elapsed, concurrentMs: other.elapsed, restartMs: next.elapsed, remaining: 0 }));
} finally {
  for (const id of ids()) stop(id);
  rmSync(root, { recursive: true, force: true });
}
