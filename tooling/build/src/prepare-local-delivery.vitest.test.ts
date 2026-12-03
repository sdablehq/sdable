import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:net";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { test, type TestContext, vi } from "vitest";
import type { ApplicationBuildContext } from "./application-build-context.ts";
import { prepareLocalRegistry, validateLocalRegistryLock } from "./prepare-local-delivery-registry.ts";
import { registryContainsUrl } from "../../../apps/desktop/sidecars/npm/registry-closure.ts";
import type { ConnectorCatalog } from "./connector-catalog.ts";
import { executeRegistryOperation } from "../../../apps/desktop/sidecars/npm/registry-operation.ts";

const workspace = resolve(fileURLToPath(new URL("../../..", import.meta.url)));
async function port(): Promise<number> {
  const listener = createServer();
  listener.listen(0, "127.0.0.1");
  await once(listener, "listening");
  const value = (listener.address() as { port: number }).port;
  await listener[Symbol.asyncDispose]();
  return value;
}

async function fixture(t: TestContext) {
  const root = await mkdtemp(join(tmpdir(), "sdable-local-delivery-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  const directoryOrigin = `http://127.0.0.1:${await port()}`;
  const registry = `http://127.0.0.1:${await port()}/`;
  async function file(path: string, bytes: string | Buffer) {
    const absolute = join(root, path);
    await mkdir(dirname(absolute), { recursive: true });
    await writeFile(absolute, bytes);
    return absolute;
  }
  const output = (name: string) => pathToFileURL(join(root, ".runtime/local-delivery", name)).href;
  const configuration: ApplicationBuildContext["configuration"] = {
    schemaVersion: 1, environment: "test",
    delivery: { tilt: { catalogUrl: output("tilt/catalog.json") },
      publicKey: Buffer.alloc(32).toString("base64"), connectTimeoutSeconds: 15, requestTimeoutSeconds: 120 },
    updater: { enabled: false, requestTimeoutSeconds: 300 },
    connectors: { npmRegistry: registry, catalogPackage: "@sdable/connector-catalog", catalogTag: "stable", checkIntervalSeconds: 21600 },
    publishing: { tilt: { artifactBaseUrl: `${output("tilt")}/` },
      updater: { artifactBaseUrl: `${directoryOrigin}/updater/` } },
  };
  const context: ApplicationBuildContext = {
    schemaVersion: 1, environment: "test", inputDigest: "1".repeat(64), configuration,
    hostConfigurationFile: join(root, "host.json"), tauriConfigurationFile: join(root, "tauri.json"),
    tauriConfiguration: { bundle: { createUpdaterArtifacts: false }, plugins: { updater: {
      pubkey: "", endpoints: [], dangerousInsecureTransportProtocol: false,
    } } },
  };
  const declaration: ConnectorCatalog = { schemaVersion: 1, connectors: [
    ["codex", "@agentclientprotocol/codex-acp"], ["claude", "@agentclientprotocol/claude-agent-acp"],
  ].map(([adapter, name]) => ({ adapter: adapter as "codex" | "claude", package: name!, version: "1.0.0",
    entry: "node_modules/" + name + "/dist/index.js", integrity: "sha512-" + Buffer.alloc(64).toString("base64"),
    releaseNotes: "Isolated test fixture", upstreamVersion: null, verifiedAgainst: null })) };
  await file("connectors/catalog/catalog.json", JSON.stringify(declaration));
  for (const name of ["package.json", "catalog.schema.json", "LICENSE"]) {
    await file("connectors/catalog/" + name, await readFile(join(workspace, "connectors/catalog", name)));
  }
  return { root, context, file, registry, declaration };
}

test("runtime dependency lock rejects remote tarballs, linked packages and changed selected versions", { timeout: 30_000 }, () => {
  const lock = { packages: { "": {}, "node_modules/@agentclientprotocol/codex-acp": { version: "1.12.0-sdable.1",
    resolved: "http://127.0.0.1:4873/codex.tgz", integrity: "sha512-fixture" } } };
  assert.doesNotThrow(() => validateLocalRegistryLock(lock, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "1.12.0-sdable.1"));
  const remote = structuredClone(lock);
  remote.packages["node_modules/@agentclientprotocol/codex-acp"].resolved = "https://registry.npmjs.org/codex.tgz";
  assert.throws(() => validateLocalRegistryLock(remote, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "1.12.0-sdable.1"), /outside/);
  assert.throws(() => validateLocalRegistryLock(lock, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "different-version"), /exact/);
});

test("Registry subdirectory boundaries reject adjacent prefixes and explicitly retry valid lock material", { timeout: 30_000 }, () => {
  const registry = "http://127.0.0.1:4873/npm";
  const manifest = { name: "fixture", version: "1.0.0",
    dist: { tarball: "http://127.0.0.1:4873/npm-other/fixture.tgz", integrity: "sha512-fixture" } };
  const lock = { packages: { "": {}, "node_modules/fixture": { version: "1.0.0",
    resolved: manifest.dist.tarball, integrity: manifest.dist.integrity } } };
  assert.equal(registryContainsUrl(registry, manifest.dist.tarball), false);
  assert.throws(() => validateLocalRegistryLock(lock, registry, "fixture", "1.0.0"), /outside/);
  manifest.dist.tarball = "http://127.0.0.1:4873/npm/fixture.tgz";
  lock.packages["node_modules/fixture"].resolved = manifest.dist.tarball;
  assert.equal(registryContainsUrl(registry, manifest.dist.tarball), true);
  assert.doesNotThrow(() => validateLocalRegistryLock(lock, registry, "fixture", "1.0.0"));
  assert.equal(registryContainsUrl(registry, "http://user:secret@127.0.0.1:4873/npm/package.tgz"), false);
  assert.equal(registryContainsUrl(registry, "http://127.0.0.1:4873/npm/package.tgz#fragment"), false);
});

test("shared npm CLI install rejects URL dependencies before a non-Registry request", { timeout: 30_000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), "sdable-registry-preflight-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  const requestsFile = join(root, "requests.json");
  const expectedIntegrity = `sha512-${Buffer.alloc(64).toString("base64")}`;
  const listener = spawn(process.execPath, ["--input-type=module", "-e", `
    import { createServer } from 'node:http';
    import { writeFileSync } from 'node:fs';
    const requests = [];
    const server = createServer((request, response) => {
      requests.push(request.url);
      writeFileSync(${JSON.stringify(requestsFile)}, JSON.stringify(requests));
      if (request.url === '/forbidden.tgz') { response.writeHead(404).end(); return; }
      response.setHeader('content-type', 'application/json');
      response.end(JSON.stringify({name:'source-probe', 'dist-tags':{latest:'1.0.0'}, versions:{'1.0.0':{
        name:'source-probe', version:'1.0.0', dependencies:{direct:'http://localhost:'+server.address().port+'/forbidden.tgz'},
        dist:{tarball:'http://127.0.0.1:'+server.address().port+'/main.tgz', integrity:${JSON.stringify(expectedIntegrity)}}
      }}}));
    });
    server.listen(0, '127.0.0.1', () => console.log(server.address().port));
  `], { stdio: ["ignore", "pipe", "inherit"] });
  t.onTestFinished(async () => { listener.kill("SIGTERM"); await once(listener, "exit"); });
  const [listening] = await once(listener.stdout!, "data");
  const registry = `http://127.0.0.1:${String(listening).trim()}/`;
  await writeFile(join(root, ".npmrc"), "");
  const npmPath = spawnSync("/usr/bin/which", ["npm"], { encoding: "utf8" }).stdout.trim();
  assert.ok(npmPath.startsWith("/"));
  const input = join(root, "input.json");
  await writeFile(input, JSON.stringify({ action: "install", npmPath, registry, spec: "source-probe@1.0.0", expectedIntegrity,
    workingDirectory: root, cache: join(root, "cache") }));
  const result = spawnSync(process.execPath, [join(workspace, "apps/desktop/sidecars/npm/registry-closure-cli.ts"), input], {
    cwd: root, encoding: "utf8", timeout: 20_000,
  });
  assert.equal(result.status, 1, result.stderr);
  const outcome = JSON.parse(result.stdout) as { status: string; code: string };
  assert.equal(outcome.status, "failed");
  assert.equal(outcome.code, "connector_registry_metadata_invalid");
  const requests = JSON.parse(await readFile(requestsFile, "utf8")) as string[];
  assert.ok(requests.some(path => path.startsWith("/source-probe")));
  assert.ok(!requests.includes("/forbidden.tgz"), "install must reject before requesting a direct dependency URL");
  assert.ok(!requests.includes("/main.tgz"), "selected package integrity is metadata only until dependency closure succeeds");
  assert.equal(existsSync(join(root, "node_modules/source-probe")), false, "rejected material must not be installed");
});

test("actual no-uplink Verdaccio closure prepares the shared data catalog and retries after service failure", { timeout: 180_000 }, async t => {
  const input = await fixture(t);
  const config = await input.file("registry.yaml", [
    `storage: ${join(input.root, "registry-storage")}`, `auth:\n  htpasswd:\n    file: ${join(input.root, "registry-users")}`,
    "uplinks: {}", "packages:\n  '**':\n    access: $all\n    publish: $authenticated", "publish:\n  allow_offline: true",
    "web:\n  enable: false", "log: {type: stdout, format: pretty, level: fatal}",
  ].join("\n"));
  const cli = join(workspace, "tooling/build/node_modules/verdaccio/bin/verdaccio");
  let child: ChildProcess | undefined;
  async function stop() { if (child && child.exitCode === null) { child.kill("SIGTERM"); await once(child, "exit"); } }
  t.onTestFinished(stop);
  async function start() {
    child = spawn(process.execPath, [cli, "--config", config, "--listen", input.registry], { stdio: "ignore", env: { ...process.env, NO_UPDATE_NOTIFIER: "1" } });
    await vi.waitUntil(async () => {
      try { if ((await fetch(`${input.registry}-/ping`)).ok) return true; } catch {  }
      if (child!.exitCode !== null) throw new Error("Verdaccio fixture exited before listening");
      return false;
    }, { timeout: 10_000, interval: 100 });
  }
  await start();
  const password = randomUUID();
  const login = await fetch(`${input.registry}-/user/org.couchdb.user:fixture`, { method: "PUT", headers: { "content-type": "application/json" },
    body: JSON.stringify({ name: "fixture", password, email: "fixture@example.invalid", type: "user", roles: [] }) });
  assert.equal(login.status, 201);
  const token = (await login.json() as { token: string }).token;
  const userconfig = await input.file("fixture-userconfig", `//${new URL(input.registry).host}/:_authToken=${token}\n`);
  const globalconfig = await input.file("fixture-globalconfig", "");
  const tarballs = join(input.root, "fixture-tarballs");
  await mkdir(tarballs);
  for (const item of [{ package: "fixture-dependency", version: "1.0.0" }, { package: "fixture-dependency", version: "1.1.0" }, ...input.declaration.connectors]) {
    const packageDirectory = join(input.root, "fixture-packages", `${item.package.replaceAll("/", "-")}-${item.version}`);
    await mkdir(packageDirectory, { recursive: true });
    await writeFile(join(packageDirectory, "package.json"), JSON.stringify({ name: item.package, version: item.version,
      main: "dist/index.js", dependencies: item.package === "fixture-dependency" ? {} : { "alias-dependency": "npm:fixture-dependency@^1.0.0" } }));
    await mkdir(join(packageDirectory, "dist"));
    await writeFile(join(packageDirectory, "dist/index.js"), 'export const fixture = true;\n');
    const base = ["--userconfig", userconfig, "--globalconfig", globalconfig, "--cache", join(input.root, "fixture-npm-cache"), "--workspaces=false", "--update-notifier=false", "--audit=false", "--fund=false"];
    const packed = spawnSync("npm", ["pack", "--ignore-scripts", "--json", "--pack-destination", tarballs, ...base], { cwd: packageDirectory, encoding: "utf8" });
    assert.equal(packed.status, 0, packed.stderr);
    const packedInfo = (JSON.parse(packed.stdout) as Array<{ filename: string; integrity: string }>)[0]!;
    const filename = packedInfo.filename;
    const entry = input.declaration.connectors.find(entry => entry.package === item.package);
    if (entry) entry.integrity = packedInfo.integrity;
    const published = spawnSync("npm", ["publish", join(tarballs, filename), "--ignore-scripts", "--registry", input.registry, "--tag", "fixture", ...base], { cwd: packageDirectory, encoding: "utf8" });
    assert.equal(published.status, 0, published.stderr);
  }
  await input.file("connectors/catalog/catalog.json", JSON.stringify(input.declaration));
  const metadataResponse = await fetch(`${input.registry}fixture-dependency`, { headers: { accept: "application/json" } });
  assert.match(metadataResponse.headers.get("vary") ?? "", /accept/i);
  const prepare = () => prepareLocalRegistry(input.root, input.context, join(input.root, "registry-preparation"), {
    registryUserconfig: userconfig,
  });
  await prepare();
  const preflightInput = await input.file("preflight-input.json", JSON.stringify({
    action: "probe", npmPath: spawnSync("/usr/bin/which", ["npm"], { encoding: "utf8" }).stdout.trim(),
    registry: input.registry, spec: `${input.declaration.connectors[0]!.package}@${input.declaration.connectors[0]!.version}`,
    workingDirectory: input.root, cache: join(input.root, "preflight-cache"),
  }));
  const inspected = spawnSync(process.execPath, [join(workspace, "apps/desktop/sidecars/npm/registry-closure-cli.ts"), preflightInput], {
    cwd: input.root, encoding: "utf8", timeout: 20_000,
  });
  assert.equal(inspected.status, 0, inspected.stdout + inspected.stderr);
  assert.equal(JSON.parse(inspected.stdout).status, "verified");
  assert.match(JSON.parse(inspected.stdout).integrity, /^sha512-/);
  async function readDirectory() {
    const workingDirectory = join(input.root, "directory-consumer");
    const result = await executeRegistryOperation({ action: "catalog",
      npmPath: spawnSync("/usr/bin/which", ["npm"], { encoding: "utf8" }).stdout.trim(),
      registry: input.registry, spec: "@sdable/connector-catalog@stable",
      workingDirectory, cache: join(workingDirectory, "cache") });
    assert.ok(result.archive);
    return result.archive;
  }
  const priorCatalog = await readDirectory();
  assert.equal(priorCatalog.name, "@sdable/connector-catalog");
  assert.equal(existsSync(join(input.root, "directory-consumer/node_modules")), false, "data directory must never be installed");
  const missing = spawnSync("npm", ["view", "fixture-not-present@1.0.0", "--registry", input.registry, "--fetch-retries=0", "--fetch-timeout=1000",
    "--userconfig", globalconfig, "--globalconfig", await input.file("missing-globalconfig", ""), "--cache", join(input.root, "missing-cache")], { cwd: input.root, encoding: "utf8" });
  assert.notEqual(missing.status, 0, "missing local packages must fail without an uplink");
  await stop();
  await assert.rejects(prepare);
  await start();
  await prepare();
  assert.deepEqual(await readDirectory(), priorCatalog, "Registry restart retains the exact committed data archive");
});
