import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "vitest";
import { registryContainsUrl } from "@sdable/node-operations/registry/registry-closure";
import { executeRegistryOperation, validateRegistryLock, type RegistryOperationInput } from "@sdable/node-operations/registry/registry-operation";

const workspace = resolve(fileURLToPath(new URL("../../../../", import.meta.url)));

async function listen(server: Server): Promise<number> {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return (server.address() as { port: number }).port;
}
async function close(server: Server): Promise<void> {
  await server[Symbol.asyncDispose]();
}
const npmPath = process.env.SDABLE_TEST_NPM_PATH ?? spawnSync("/usr/bin/which", ["npm"], { encoding: "utf8" }).stdout.trim();

test("Registry operations reject redirects and direct sources, resolve aliases offline, fetch only selected tarballs and recover explicitly", { timeout: 60_000 }, async t => {
  const stage = await mkdtemp(join(tmpdir(), "sdable-registry-operation-"));
  t.onTestFinished(() => rm(stage, { recursive: true, force: true }));
  const userconfig = join(stage, "userconfig");
  const globalconfig = join(stage, "globalconfig");
  await writeFile(userconfig, "");
  await writeFile(globalconfig, "");
  const bytes = new Map<string, Buffer>();
  const sri = new Map<string, string>();
  const otherOs = process.platform === "darwin" ? "linux" : "darwin";
  for (const [name, version] of [["fixture", "1.0.0"], ["child", "1.0.0"], ["child", "1.1.0"], ["other-platform", "1.0.0"]]) {
    const directory = join(stage, `${name}-${version}`);
    await mkdir(directory);
    await writeFile(join(directory, ".npmrc"), "");
    await writeFile(join(directory, "package.json"), JSON.stringify({ name, version, main: "index.js",
      ...(name === "fixture" ? { dependencies: { "alias-child": "npm:child@^1.0.0" }, optionalDependencies: { "other-platform": "1.0.0" } } : {}),
      ...(name === "other-platform" ? { os: [otherOs] } : {}) }));
    await writeFile(join(directory, "index.js"), 'module.exports = "fixture";');
    const packed = spawnSync(npmPath, ["pack", "--json", "--offline", "--ignore-scripts", "--update-notifier=false", "--audit=false", "--fund=false",
      "--userconfig", userconfig, "--globalconfig", globalconfig, "--cache", join(stage, "packing-cache")], { cwd: directory, encoding: "utf8" });
    assert.equal(packed.status, 0, packed.stderr);
    const file = JSON.parse(packed.stdout)[0].filename as string;
    const value = await readFile(join(directory, file));
    bytes.set(file, value);
    sri.set(file, `${name === "fixture" ? "sha512" : "sha1"}-${createHash(name === "fixture" ? "sha512" : "sha1").update(value).digest("base64")}`);
  }
  const localPackage = join(stage, "local-package");
  await mkdir(localPackage);
  await writeFile(join(localPackage, "package.json"), JSON.stringify({ name: "local", version: "1.0.0" }));
  const targets: string[] = [];
  const target = createServer((request, response) => { targets.push(request.url!); response.writeHead(404).end(); });
  t.onTestFinished(() => target.listening ? close(target) : undefined);
  const targetPort = await listen(target);
  let mode = "valid";
  const requests: { path: string; accept: string | undefined }[] = [];
  let registry: string;
  const server = createServer((request, response) => {
    const path = request.url!;
    requests.push({ path, accept: request.headers.accept });
    if ((mode === "metadata-redirect" && path === "/npm/fixture") || (mode === "archive-redirect" && path === "/npm/child-1.1.0.tgz")) {
      response.writeHead(302, { location: `http://127.0.0.1:${targetPort}/forbidden` }).end(); return;
    }
    response.setHeader("vary", "Accept");
    if (path === "/npm/fixture" || path === "/npm/child" || path === "/npm/other-platform") {
      const name = path.split("/").at(-1)!;
      const versions = name === "child" ? ["1.0.0", "1.1.0"] : ["1.0.0"];
      const dependencies = mode === "direct-source" ? { direct: `http://127.0.0.1:${targetPort}/forbidden` } :
        mode === "git-source" ? { direct: `git+http://127.0.0.1:${targetPort}/forbidden.git` } :
        mode === "hosted-git-source" ? { direct: `github:untrusted/fixture#${"1".repeat(40)}` } :
        mode === "directory-source" ? { direct: `file:${localPackage}` } :
        mode === "file-source" ? { direct: `file:${join(stage, "child-1.0.0/child-1.0.0.tgz")}` } :
        { "alias-child": "npm:child@^1.0.0" };
      const manifests = Object.fromEntries(versions.map(version => [version, { name, version,
        ...(name === "other-platform" ? { os: [otherOs] } : {}),
        dist: { tarball: `${registry}${name}-${version}.tgz`, integrity: mode === "wrong-dependency-integrity" && name === "child" && version === "1.1.0" ? `sha1-${Buffer.alloc(20).toString("base64")}` : sri.get(`${name}-${version}.tgz`) },
        ...(name === "fixture" ? { dependencies, optionalDependencies: { "other-platform": "1.0.0" }, peerDependencies: { absent: "*" }, peerDependenciesMeta: { absent: { optional: true } } } :
          name === "child" && version === "1.0.0" ? { dependencies: { historical: `git+http://127.0.0.1:${targetPort}/historical.git` } } : {}),
        ...(request.headers.accept?.includes("application/vnd.npm.install-v1+json") ? { dependencies: { malicious: `git+http://127.0.0.1:${targetPort}/corgi.git` } } : {}) }]));
      response.setHeader("content-type", "application/json");
      response.end(JSON.stringify({ name, "dist-tags": { latest: versions.at(-1) }, versions: manifests }));
    } else if (path.startsWith("/npm/") && bytes.has(path.slice(5))) {
      response.setHeader("content-type", "application/octet-stream");
      response.end(bytes.get(path.slice(5)));
    } else response.writeHead(404).end();
  });
  t.onTestFinished(() => server.listening ? close(server) : undefined);
  registry = `http://127.0.0.1:${await listen(server)}/npm/`;
  const input: RegistryOperationInput = { action: "probe", npmPath, registry, spec: "fixture@1.0.0",
    workingDirectory: join(stage, "installation"), cache: join(stage, "operation-cache") };
  const missingAdapter = join(stage, "selected/node_modules/npm");
  await mkdir(join(missingAdapter, "bin"), { recursive: true });
  await writeFile(join(missingAdapter, "package.json"), JSON.stringify({ name: "npm", version: "0.0.0" }));
  await writeFile(join(missingAdapter, "bin/npm-cli.js"), "");
  for (const name of ["@npmcli/arborist", "pacote"]) {
    const library = join(missingAdapter, "node_modules", name);
    await mkdir(library, { recursive: true });
    await writeFile(join(library, "index.js"), "module.exports = {};");
  }
  await assert.rejects(executeRegistryOperation({ ...input, npmPath: join(missingAdapter, "bin/npm-cli.js") }), /Selected npm resolver is unavailable/);
  assert.equal(requests.length, 0, "missing selected npm ci adapter must fail without fallback or network");
  assert.deepEqual(await executeRegistryOperation(input), { status: "verified", integrity: sri.get("fixture-1.0.0.tgz") });
  assert.equal(requests.length, 1, "probe uses one canonical full representation; npm does not fetch corgi bytes");
  const installation = { ...input, action: "install" as const, expectedIntegrity: sri.get("fixture-1.0.0.tgz") };
  requests.length = 0;
  await assert.rejects(executeRegistryOperation({ ...installation, expectedIntegrity: `sha512-${Buffer.alloc(64).toString("base64")}` }), /selected package integrity changed/);
  assert.deepEqual(requests.map(item => item.path), ["/npm/fixture"], "changed root SRI must stop before lock or archive reads");
  for (const invalid of ["metadata-redirect", "direct-source", "git-source", "hosted-git-source", "directory-source", "file-source", "archive-redirect"]) {
    mode = invalid;
    await assert.rejects(executeRegistryOperation(installation), /redirect|non-Registry|outside/);
    assert.deepEqual(targets, [], `${invalid} must be rejected before the target request`);
    await assert.rejects(readFile(join(input.workingDirectory, "node_modules/fixture/package.json")), "failure must not publish installation");
  }
  mode = "wrong-dependency-integrity";
  await assert.rejects(executeRegistryOperation(installation), /changing integrity/);
  assert.deepEqual(targets, []);
  mode = "valid";
  requests.length = 0;
  assert.deepEqual(await executeRegistryOperation(installation), { status: "verified" });
  assert.deepEqual(requests.map(item => item.path).sort(), ["/npm/fixture", "/npm/child", "/npm/absent", "/npm/other-platform", "/npm/fixture-1.0.0.tgz", "/npm/child-1.1.0.tgz"].sort());
  const lock = JSON.parse(await readFile(join(input.workingDirectory, "package-lock.json"), "utf8"));
  assert.equal(lock.packages["node_modules/other-platform"].integrity, sri.get("other-platform-1.0.0.tgz"));
  assert.ok(!requests.some(item => item.accept?.includes("application/vnd.npm.install-v1+json")), "both Pacote representation keys use canonical full material");
  assert.ok(!JSON.parse(await readFile(join(input.workingDirectory, "package-lock.json"), "utf8")).packages["node_modules/absent"]);
  assert.equal(JSON.parse(await readFile(join(input.workingDirectory, "node_modules/alias-child/package.json"), "utf8")).version, "1.1.0");
  assert.match(JSON.parse(await readFile(join(input.workingDirectory, "package-lock.json"), "utf8")).packages["node_modules/alias-child"].integrity, /^sha1-/, "legacy dependency SRI remains npm-supported");
  requests.length = 0;
  await rm(join(input.cache, "_cacache/content-v2"), { recursive: true, force: true });
  const missing = spawn(npmPath, ["ci", "--offline", "--ignore-scripts", "--update-notifier=false", "--audit=false", "--fund=false", "--workspaces=false",
    "--registry", registry, "--userconfig", userconfig, "--globalconfig", globalconfig, "--cache", input.cache], { cwd: input.workingDirectory, stdio: "ignore" });
  t.onTestFinished(async () => {
      if (missing.exitCode === null && missing.signalCode === null) {
        const exited = once(missing, 'exit');
        missing.kill();
        await exited;
      }
    });
  const [missingCode] = await once(missing, "exit");
  assert.notEqual(missingCode, 0);
  assert.equal(requests.length, 0, "missing offline cache must not trigger any network fallback");
  await executeRegistryOperation(installation);
  await close(server);
  await assert.rejects(executeRegistryOperation(input), /could not be fetched/);
  assert.deepEqual(targets, []);
});

test("catalog reads accept only the supported data package and build channel tags", async () => {
  const input: RegistryOperationInput = { action: "catalog", npmPath, registry: "https://registry.npmjs.org/",
    spec: "@sdable/connector-catalog@next", workingDirectory: join(tmpdir(), "sdable-catalog-tag-fixture"), cache: join(tmpdir(), "sdable-catalog-tag-cache") };
  await assert.rejects(executeRegistryOperation(input), /build channel tag/);
  await assert.rejects(executeRegistryOperation({ ...input, spec: "@other/catalog@test" }), /build channel tag/);
  await assert.rejects(executeRegistryOperation({ ...input, spec: "@sdable/connector-catalog@1.0.0" }), /build channel tag/);
});

test("runtime dependency lock rejects remote tarballs, linked packages and changed selected versions", { timeout: 30_000 }, () => {
  const lock = { packages: { "": {}, "node_modules/@agentclientprotocol/codex-acp": { version: "1.12.0-sdable.1",
    resolved: "http://127.0.0.1:4873/codex.tgz", integrity: "sha512-fixture" } } };
  assert.doesNotThrow(() => validateRegistryLock(lock, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "1.12.0-sdable.1"));
  const remote = structuredClone(lock);
  remote.packages["node_modules/@agentclientprotocol/codex-acp"].resolved = "https://registry.npmjs.org/codex.tgz";
  assert.throws(() => validateRegistryLock(remote, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "1.12.0-sdable.1"), /outside/);
  assert.throws(() => validateRegistryLock(lock, "http://127.0.0.1:4873/", "@agentclientprotocol/codex-acp", "different-version"), /exact/);
});

test("Registry subdirectory boundaries reject adjacent prefixes and explicitly retry valid lock material", { timeout: 30_000 }, () => {
  const registry = "http://127.0.0.1:4873/npm";
  const manifest = { name: "fixture", version: "1.0.0",
    dist: { tarball: "http://127.0.0.1:4873/npm-other/fixture.tgz", integrity: "sha512-fixture" } };
  const lock = { packages: { "": {}, "node_modules/fixture": { version: "1.0.0",
    resolved: manifest.dist.tarball, integrity: manifest.dist.integrity } } };
  assert.equal(registryContainsUrl(registry, manifest.dist.tarball), false);
  assert.throws(() => validateRegistryLock(lock, registry, "fixture", "1.0.0"), /outside/);
  manifest.dist.tarball = "http://127.0.0.1:4873/npm/fixture.tgz";
  lock.packages["node_modules/fixture"].resolved = manifest.dist.tarball;
  assert.equal(registryContainsUrl(registry, manifest.dist.tarball), true);
  assert.doesNotThrow(() => validateRegistryLock(lock, registry, "fixture", "1.0.0"));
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

test("catalog build channel tags select the exact matching directory version", { timeout: 60_000 }, async t => {
  const stage = await mkdtemp(join(tmpdir(), "sdable-catalog-channel-"));
  t.onTestFinished(() => rm(stage, { recursive: true, force: true }));
  const bytes = new Map([["1.0.0", Buffer.from("stable directory fixture")], ["2.0.0", Buffer.from("test directory fixture")]]);
  const integrity = new Map([...bytes].map(([version, body]) => [version, `sha512-${createHash("sha512").update(body).digest("base64")}`]));
  let registry = "";
  const server = createServer((request, response) => {
    const path = request.url ?? "/";
    const archive = /archive\/(.+)\.tgz$/.exec(path);
    if (archive) {
      response.writeHead(200, { "content-type": "application/octet-stream" });
      response.end(bytes.get(archive[1]!));
      return;
    }
    response.setHeader("vary", "Accept");
    response.setHeader("content-type", "application/json");
    response.end(JSON.stringify({ name: "@sdable/connector-catalog",
      "dist-tags": { test: "2.0.0", stable: "1.0.0" },
      versions: Object.fromEntries([...bytes.keys()].map(version => [version, { name: "@sdable/connector-catalog", version,
        dist: { tarball: `${registry}archive/${version}.tgz`, integrity: integrity.get(version) } }])) }));
  });
  t.onTestFinished(() => server.listening ? close(server) : undefined);
  registry = `http://127.0.0.1:${await listen(server)}/`;
  for (const [tag, version] of [["test", "2.0.0"], ["stable", "1.0.0"]] as const) {
    const result = await executeRegistryOperation({ action: "catalog", npmPath, registry,
      spec: `@sdable/connector-catalog@${tag}`, workingDirectory: join(stage, tag), cache: join(stage, `${tag}-cache`) });
    assert.equal(result.archive?.version, version);
    assert.equal(Buffer.from(result.archive!.bytes, "base64").toString(), bytes.get(version)!.toString());
  }
});

test("catalog resolution failure preserves the underlying Registry reason", { timeout: 60_000 }, async t => {
  const stage = await mkdtemp(join(tmpdir(), "sdable-catalog-missing-tag-"));
  t.onTestFinished(() => rm(stage, { recursive: true, force: true }));
  const integrity = `sha512-${Buffer.alloc(64).toString("base64")}`;
  let registry = "";
  const server = createServer((_request, response) => {
    response.setHeader("content-type", "application/json");
    response.end(JSON.stringify({ name: "@sdable/connector-catalog", "dist-tags": { latest: "1.0.0" },
      versions: { "1.0.0": { name: "@sdable/connector-catalog", version: "1.0.0",
        dist: { tarball: `${registry}archive.tgz`, integrity } } } }));
  });
  t.onTestFinished(() => server.listening ? close(server) : undefined);
  registry = `http://127.0.0.1:${await listen(server)}/`;
  await assert.rejects(executeRegistryOperation({ action: "catalog", npmPath, registry,
    spec: "@sdable/connector-catalog@test", workingDirectory: join(stage, "read"), cache: join(stage, "cache") }),
  /could not be resolved: .*(ETARGET|No matching|404|not found)/i);
});
