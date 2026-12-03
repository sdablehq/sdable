import { connectorSourceDigest, currentConnectorArchive } from "./native-facts-material.ts";
import { registryArchiveRequiredOnHost } from "../../apps/desktop/sidecars/npm/registry-operation.ts";
import type { ConnectorCatalog } from "../../tooling/build/src/connector-catalog.ts";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

type Manifest = { name: string; version: string; dist?: { integrity: string; tarball: string }; [key: string]: unknown };
type Material = { manifest: Manifest; archive: string; integrity: string; source: string; metadataOnly?: boolean };
const root = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const directory = join(root, ".test-results/connector-registry");
let registry = "http://127.0.0.1:4873/";
const indexPath = join(directory, "materials.json");
const sri = (file: string) => `sha512-${createHash("sha512").update(readFileSync(file)).digest("base64")}`;
function npm(args: string[], cwd: string): string {
  mkdirSync(join(directory, "cache"), { recursive: true });
  const config = join(directory, "user.npmrc"); writeFileSync(config, "");
  const globalConfig=join(directory,"global.npmrc");writeFileSync(globalConfig,"");
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.toLowerCase().startsWith("npm_config_")));
  const result = spawnSync("npm", args, { cwd, env: { ...env, NPM_CONFIG_USERCONFIG: config, NPM_CONFIG_GLOBALCONFIG: globalConfig, NPM_CONFIG_CACHE: join(directory, "cache") }, encoding: "utf8", maxBuffer: 16 * 1024 * 1024, timeout: 120_000 });
  if (result.error || result.status !== 0) throw new Error("Connector Registry preparation: npm request failed");
  return result.stdout;
}
function manifest(file: string): Manifest {
  const result = spawnSync("tar", ["-xOf", file, "package/package.json"], { encoding: "utf8", maxBuffer: 1024 * 1024 });
  if (result.status !== 0) throw new Error("Connector archive has no package manifest");
  return JSON.parse(result.stdout) as Manifest;
}
function pack(spec: string, cwd: string): string {
  const result = JSON.parse(npm(["pack", spec, "--ignore-scripts", "--json", "--pack-destination", cwd, "--registry", "https://registry.npmjs.org/", "--prefer-online"], cwd)) as { filename: string }[];
  const name = result.length === 1 ? result[0]?.filename : undefined;
  if (!name || basename(name) !== name || !name.endsWith(".tgz")) throw new Error("Unexpected npm pack result");
  return join(cwd, name);
}
async function prepare(): Promise<void> {
  mkdirSync(directory, { recursive: true });
  const declaration = JSON.parse(readFileSync(join(root, "connectors/catalog/catalog.json"), "utf8")) as ConnectorCatalog;
  const sourceDigest = await connectorSourceDigest(root);
  const materials: Material[] = [];
  const lockDirectory = join(directory, "closure"); mkdirSync(lockDirectory, { recursive: true });
  writeFileSync(join(lockDirectory, "package.json"), JSON.stringify({
    name: "sdable-connector-registry-preparation", version: "0.0.0", private: true,
    dependencies: Object.fromEntries(declaration.connectors.map(entry => [entry.package, entry.version])),
  }));
  npm(["install", "--package-lock-only", "--ignore-scripts", "--no-audit", "--no-fund", "--registry", "https://registry.npmjs.org/"], lockDirectory);
  const lock = JSON.parse(readFileSync(join(lockDirectory, "package-lock.json"), "utf8")) as { packages: Record<string, { name?: string; version: string; resolved: string; integrity: string; os?: string[]; cpu?: string[]; optional?: boolean }> };
  const seen = new Set<string>();
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (!path) continue;
    const name = entry.name ?? path.split("node_modules/").at(-1)!;
    const key = `${name}@${entry.version}`;
    if (seen.has(key)) continue;
    seen.add(key);
    if (!entry.resolved.startsWith("https://registry.npmjs.org/")) throw new Error("Preparation dependency leaves the public Registry");
    if (!registryArchiveRequiredOnHost(entry)) {
      const metadata = JSON.parse(npm(["view", key, "--json", "--registry", "https://registry.npmjs.org/"], directory)) as Manifest;
      if (metadata.name !== name || metadata.version !== entry.version ||
          metadata.dist?.integrity !== entry.integrity || metadata.dist.tarball !== entry.resolved) {
        throw new Error("Optional platform metadata differs from exact lock");
      }
      const archive = basename(new URL(entry.resolved).pathname);
      materials.push({ manifest: metadata, archive, integrity: entry.integrity, source: entry.resolved, metadataOnly: true });
      continue;
    }
    const archive = pack(entry.resolved, directory);
    if (sri(archive) !== entry.integrity) throw new Error("Preparation archive differs from exact lock integrity");
    const parsed = manifest(archive);
    if (parsed.name !== name || parsed.version !== entry.version) throw new Error("Preparation package identity differs");
    materials.push({ manifest: parsed, archive: basename(archive), integrity: entry.integrity, source: entry.resolved });
  }
  for (const entry of declaration.connectors) {
    const material = materials.find(item => item.manifest.name === entry.package && item.manifest.version === entry.version);
    if (material?.integrity !== entry.integrity) throw new Error("Prepared Connector differs from the catalog");
  }
  const codex = declaration.connectors.find(entry => entry.adapter === "codex")!;
  const codexArchive = materials.find(item => item.manifest.name === codex.package && item.manifest.version === codex.version)!;
  const identity = currentConnectorArchive(root, join(directory, codexArchive.archive));
  const catalog = join(directory, "catalog"); mkdirSync(catalog, { recursive: true });
  const source = JSON.parse(readFileSync(join(root, "connectors/catalog/package.json"), "utf8")) as Manifest;
  writeFileSync(join(catalog, "package.json"), JSON.stringify({ name: source.name, version: source.version, license: source.license, files: ["catalog.json", "catalog.schema.json", "LICENSE"] }));
  writeFileSync(join(catalog, "catalog.json"), JSON.stringify(declaration));
  for (const file of ["catalog.schema.json", "LICENSE"]) copyFileSync(join(root, "connectors/catalog", file), join(catalog, file));
  const archive = pack(catalog, directory);
  materials.push({ manifest: manifest(archive), archive: basename(archive), integrity: sri(archive), source: "local data catalog preparation" });
  writeFileSync(indexPath, JSON.stringify({ registry, remoteProxy: false, preparedAt: new Date().toISOString(), materials }, null, 2));
  if (await connectorSourceDigest(root) !== sourceDigest) throw new Error("Connector source changed during registry preparation");
  writeFileSync(join(directory, "native-facts-connector.json"), JSON.stringify({ ...identity, sourceDigest, registry, preparedAt: new Date().toISOString() }, null, 2));
  console.log(`Prepared closed Registry: ${materials.length} exact materials; no remote proxy.`);
}
function serve(): void {
  const { materials } = JSON.parse(readFileSync(indexPath, "utf8")) as { materials: Material[] };
  for (const item of materials) if (!item.metadataOnly && sri(join(directory, item.archive)) !== item.integrity) throw new Error("Prepared Registry archive changed");
  let missing = 0;
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url ?? "/", registry).pathname).slice(1);
    const archive = materials.find(item => `archives/${item.archive}` === path);
    if (archive?.metadataOnly) { missing++; response.writeHead(404); response.end("Optional platform is outside this fixture"); return; }
    if (archive) { response.writeHead(200, { "content-type": "application/octet-stream" }); response.end(readFileSync(join(directory, archive.archive))); return; }
    const versions = materials.filter(item => item.manifest.name === path);
    if (!versions.length) { missing++; response.writeHead(404); response.end("Closed Registry: material not prepared"); return; }
    response.writeHead(200, { "content-type": "application/json" });
    response.end(JSON.stringify({ name: path, "dist-tags": { latest: versions.at(-1)!.manifest.version, ...(path === "@sdable/connector-catalog" ? { stable: versions.at(-1)!.manifest.version } : {}) }, versions: Object.fromEntries(versions.map(item => [item.manifest.version, { ...item.manifest, dist: { integrity: item.integrity, tarball: `${registry}archives/${item.archive}` } }])) }));
  });
  const requestedPort = Number(process.env.SDABLE_TEST_CONNECTOR_REGISTRY_PORT ?? 4873);
  if (!Number.isInteger(requestedPort) || requestedPort < 0 || requestedPort > 65535) throw new Error("Invalid local Registry port");
  server.listen(requestedPort, "127.0.0.1", () => {
    const address = server.address();
    if (!address || typeof address === "string") throw new Error("Local Registry has no TCP endpoint");
    registry = `http://127.0.0.1:${address.port}/`;
    const receipt = join(directory, "native-facts-connector.json");
    const identity = JSON.parse(readFileSync(receipt, "utf8"));
    writeFileSync(receipt, JSON.stringify({ ...identity, registry }));
    console.log(`Serving ${registry}; ${materials.length} materials; no proxy.`);
  });
  const stop = () => server.close(() => { console.log(`Closed Registry missing requests: ${missing}`); process.exit(0); });
  process.on("SIGINT", stop); process.on("SIGTERM", stop);
}
if (process.argv[2] === "prepare") await prepare();
else if (process.argv[2] === "serve") serve();
else throw new Error("Usage: node quality/checks/connectorRegistry.ts prepare | serve");
