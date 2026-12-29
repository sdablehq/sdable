import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, realpathSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import type { AgentConnectorUpdateState, AgentConnectorStatus } from "../../apps/desktop/src/types/session.ts";

export async function installVerifiedAgentConnector(
  adapter: string,
  check: () => Promise<AgentConnectorUpdateState[]>,
  install: (confirmationToken: string) => Promise<AgentConnectorStatus>,
): Promise<AgentConnectorStatus> {
  const observation = (await check()).find(state => state.adapter === adapter);
  const candidate = observation?.state === "checked" ? observation.candidate : null;
  if (!candidate) throw new Error(`No verified connector target is available for ${adapter}`);
  if (candidate.definition.adapter !== adapter) throw new Error("Host returned a different Agent target");
  return install(candidate.confirmationToken);
}

// An explicit local receipt supplies the same connector when the isolated app
// cannot reach the update feed. The Host still validates its actual readiness.
export function seedNativeCodexConnector(appData: string) {
  const receipt = process.env.SDABLE_NATIVE_FACTS_CONNECTOR_RECEIPT;
  if (!receipt) return;
  const profile = realpathSync(appData);
  assert.match(basename(profile), /^com\.sdable\.desktop\.(?:historytest|lifecycleguidetest|permissiontest)\.[a-f0-9]{32}$/);
  const root = join(profile, "agent-connectors");
  mkdirSync(root, { recursive: true });
  assert.equal(realpathSync(root), root);
  const destination = join(root, "codex");
  if (existsSync(destination)) return;
  const file = realpathSync(receipt);
  const source = dirname(file);
  assert.equal(basename(file), "artifact.json");
  const original = readFileSync(file);
  const artifact = JSON.parse(original.toString("utf8"));
  assert.equal(artifact.package, "@agentclientprotocol/codex-acp");
  assert.equal(artifact.entry, "node_modules/@agentclientprotocol/codex-acp/dist/index.js");
  const digest = (directory: string) =>
    createHash("sha256").update(readFileSync(resolve(directory, artifact.entry))).digest("hex");
  assert.equal(digest(source), artifact.sha256);
  mkdirSync(destination);
  for (const name of ["node_modules", "package.json", "package-lock.json", "support.json", "artifact.json"]) {
    if (existsSync(join(source, name))) cpSync(join(source, name), join(destination, name),
      { recursive: true, verbatimSymlinks: true, force: false, errorOnExist: true });
  }
  assert.deepEqual(readFileSync(file), original, "Connector publication changed during copy");
  assert.deepEqual(readFileSync(join(destination, "artifact.json")), original);
  assert.equal(digest(destination), artifact.sha256);
}
