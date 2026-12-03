import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join } from "node:path";
import { executeRegistryOperation } from "../../../apps/desktop/sidecars/npm/registry-operation.ts";
import type { ApplicationConfiguration } from "./application-configuration.ts";
import type { VerifiedConnectorArtifact } from "./connector-catalog.ts";

const targets = [
  { adapter: "codex", backend: "CLI", executable: "SDABLE_CODEX_EXECUTABLE" },
  { adapter: "codex", backend: "App", executable: "SDABLE_CODEX_APP_EXECUTABLE" },
  { adapter: "claude", backend: "CLI", executable: "SDABLE_CLAUDE_EXECUTABLE" },
] as const;

type CompatibilityObservation = {
  adapter: "codex" | "claude";
  backend: "CLI" | "App";
  connectorVersion: string;
  connectorIntegrity: string;
  clientVersion: string;
  test: string;
};

export async function verifyConnectorCompatibility(
  root: string,
  artifacts: readonly VerifiedConnectorArtifact[],
  configuration: Pick<ApplicationConfiguration, "connectors">,
  environment: NodeJS.ProcessEnv,
): Promise<CompatibilityObservation[]> {
  const executables = await Promise.all(targets.map(async target => {
    const path = environment[target.executable];
    if (!path || !isAbsolute(path)) throw new Error(`connectorCompatibilityUnavailable: ${target.executable} must name the absolute path to an authenticated client`);
    return { ...target, path: await realpath(path) };
  }));
  if (executables[0]!.path === executables[1]!.path) {
    throw new Error("connectorCompatibilityUnavailable: select distinct Codex CLI and App backends");
  }
  const entries = new Map(artifacts.map(artifact => [artifact.entry.adapter, artifact]));
  if (!entries.has("codex") || !entries.has("claude")) {
    throw new Error("connectorCompatibilityUnavailable: expected both Codex and Claude artifacts");
  }
  const npmPath = await realpath(environment.SDABLE_NPM ?? join(dirname(process.execPath), "npm"));
  const temporary = await realpath(await mkdtemp(join(tmpdir(), "sdable-catalog-compatibility-")));
  try {
    const installed = new Map<string, string>();
    for (const { entry, archive } of artifacts) {
      const directory = join(temporary, entry.adapter);
      await executeRegistryOperation({ action: "install", npmPath, registry: configuration.connectors.npmRegistry,
        spec: `${entry.package}@${entry.version}`, expectedIntegrity: entry.integrity,
        workingDirectory: directory, cache: join(directory, "cache") });
      const path = join(directory, entry.entry);
      const member = `package/${entry.entry.slice(`node_modules/${entry.package}/`.length)}`;
      const original = spawnSync("tar", ["-xOf", archive, member], { maxBuffer: 32 * 1024 * 1024 });
      if (original.status !== 0 || !original.stdout.equals(await readFile(path))) {
        throw new Error(`connectorCatalogMaterialChanged: ${entry.adapter} launch entry differs from the verified archive`);
      }
      installed.set(entry.adapter, path);
    }
    const observations: CompatibilityObservation[] = [];
    for (const { adapter, backend, path } of executables) {
      const { entry } = entries.get(adapter)!;
      const version = spawnSync(path, ["--version"], { encoding: "utf8", timeout: 15_000 });
      const clientVersion = version.stdout?.trim();
      if (version.status !== 0 || !clientVersion) throw new Error(`connectorCompatibilityUnavailable: ${adapter} ${backend} client version unavailable`);
      const test = adapter === "codex"
        ? "agent_runtime::live_tests::codex_upstream_acp_completes_a_real_turn"
        : "agent_runtime::live_tests::claude_official_acp_completes_a_real_turn";
      const prefix = adapter === "codex" ? "SDABLE_CODEX" : "SDABLE_CLAUDE";
      process.stderr.write(`Validating ${adapter} ${entry.version} with ${backend} ${clientVersion}\n`);
      const result = spawnSync("cargo", ["test", "--locked", "-p", "sdable-desktop", "--lib",
        "--config", "profile.test.package.sdable-core.debug=0",
        "--config", "profile.test.package.sdable-desktop.debug=0", test, "--", "--exact", "--ignored"], {
        cwd: root,
        env: { ...environment, [`${prefix}_EXECUTABLE`]: path, [`${prefix}_ACP_CONNECTOR`]: installed.get(adapter)! },
        encoding: "utf8", maxBuffer: 16 * 1024 * 1024, timeout: 15 * 60_000,
      });
      process.stderr.write(result.stdout ?? "");
      process.stderr.write(result.stderr ?? "");
      if (result.status !== 0 || !result.stdout?.includes(`test ${test} ... ok`)) {
        throw new Error(`connectorCompatibilityFailed: ${adapter} ${backend} did not pass its real Host Turn`);
      }
      observations.push({ adapter, backend, connectorVersion: entry.version, connectorIntegrity: entry.integrity, clientVersion, test });
    }
    return observations;
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
}
