import { desktopTarget } from "./desktop-target.ts";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { onTestFinished, test, vi } from "vitest";
import { errorDiagnostics } from "@sdable/node-operations/error-diagnostics";
import {
  ApplicationConfigurationError, loadApplicationConfiguration, parseEnvironmentArguments,
  type ApplicationEnvironment, type ConfigurationInputReader,
} from "./application-configuration.ts";

const root = resolve(fileURLToPath(new URL("../../..", import.meta.url)));
const publicKeyPath = "packages/preview-contracts/resources/preview-bundle-public-key.txt";
const defaultInput = JSON.parse(await readFile(join(root, "config/defaults.json"), "utf8"));
const testInput = JSON.parse(await readFile(join(root, "config/environments/test.json"), "utf8"));
const componentPublicKey = await readFile(join(root, publicKeyPath), "utf8");
const updaterPacket = Buffer.concat([Buffer.from("Ed"), Buffer.alloc(8), Buffer.from(componentPublicKey.trim(), "base64")]);
const updaterPublicKey = Buffer.from(`untrusted comment: fixture public key\n${updaterPacket.toString("base64")}\n`).toString("base64");

function fixture(environment: ApplicationEnvironment = "test") {
  const profile = structuredClone(testInput);
  if (environment === "production") {
    profile.delivery.speech.catalogUrl = "https://delivery.example.invalid/speech/catalog.json";
    profile.delivery.kata.catalogUrl = "https://delivery.example.invalid/kata/catalog.json";
    profile.delivery.cua.catalogUrl = "https://delivery.example.invalid/cua/catalog.json";
    profile.delivery.tilt.catalogUrl = "https://delivery.example.invalid/tilt/catalog.json";
    profile.delivery.preview.catalogUrl = "https://delivery.example.invalid/preview/catalog.json";
    profile.connectors.catalogTag = "stable";
    profile.connectors.npmRegistry = "https://registry.npmjs.org/";
    profile.publishing = {
      tilt: { artifactBaseUrl: "https://delivery.example.invalid/tilt/" },
      cua: { artifactBaseUrl: "https://delivery.example.invalid/cua/" },
      preview: { artifactBaseUrl: "https://delivery.example.invalid/preview/" },
      updater: { artifactBaseUrl: "https://delivery.example.invalid/updater/" },
    };
  }
  const files = new Map([
    [join(root, "config/defaults.json"), JSON.stringify(defaultInput)],
    [join(root, `config/environments/${environment}.json`), JSON.stringify(profile)],
    [join(root, publicKeyPath), componentPublicKey],
    [join(root, "fixture-updater.pub"), updaterPublicKey],
  ]);
  const reads: string[] = [];
  const inputReader: ConfigurationInputReader = { async readText(path) { reads.push(path); return files.get(path); } };
  function setProfile(value = profile) { files.set(join(root, `config/environments/${environment}.json`), JSON.stringify(value)); }
  const load = () => loadApplicationConfiguration({ repositoryRoot: root, environment, inputReader });
  return { profile, files, reads, inputReader, setProfile, load };
}

function configurationFailure(field?: string, reason?: string) {
  return (error: unknown) => {
    assert.ok(error instanceof ApplicationConfigurationError);
    assert.equal(error.code, "application_configuration_invalid");
    assert.ok(error.errorId);
    if (field !== undefined) assert.equal(error.data.field, field);
    if (reason !== undefined) assert.equal(error.data.reason, reason);
    return true;
  };
}

test("outer environment selection is explicit, inherited once and removed from downstream args", () => {
  assert.deepEqual(parseEnvironmentArguments(["build"]), { environment: "test", args: ["build"] });
  assert.deepEqual(parseEnvironmentArguments(["build", "--env", "production", "--env=production", "--bundles", "app"]), {
    environment: "production", args: ["build", "--bundles", "app"],
  });
  assert.deepEqual(parseEnvironmentArguments(["build"], { parentEnvironment: "production", internal: true }), {
    environment: "production", args: ["build"],
  });
  for (const args of [["--env"], ["--env="], ["--env", "staging"], ["--env=test", "--env=production"]]) {
    assert.throws(() => parseEnvironmentArguments(args), configurationFailure("environment", "environment_argument"));
  }
  assert.throws(() => parseEnvironmentArguments([], { internal: true }), configurationFailure("environment"));
  assert.throws(() => parseEnvironmentArguments(["--env=test"], { parentEnvironment: "production" }), configurationFailure("environment"));
});

test("equivalent input adapter, cwd and unrelated mode variables preserve the effective snapshot", async () => {
  const input = fixture();
  const baseline = await input.load();
  const previousCwd = process.cwd();
  onTestFinished(() => { vi.unstubAllEnvs(); });
  try {
    process.chdir("/");
    vi.stubEnv("CI", "true");
    vi.stubEnv("NODE_ENV", "production");
    assert.deepEqual(await input.load(), baseline);
  } finally {
    process.chdir(previousCwd);
    vi.unstubAllEnvs();
  }
  const fromDisk = await loadApplicationConfiguration({ repositoryRoot: root, environment: "test", inputReader: {
    async readText(path) { return path.endsWith("test.local.json") ? undefined : readFile(path, "utf8"); },
  } });
  assert.deepEqual(fromDisk.hostConfiguration, baseline.hostConfiguration);
  assert.equal(fromDisk.inputDigest, baseline.inputDigest);
  assert.equal(baseline.configuration.delivery.tilt.catalogUrl, new URL(".runtime/local-delivery/tilt/catalog.json", new URL(`${root}/`, "file:")).href);
  assert.ok(baseline.configuration.publishing.tilt.artifactBaseUrl.endsWith("/"));
  assert.equal(baseline.sources["delivery.requestTimeoutSeconds"], "config/defaults.json");
  assert.ok(Object.isFrozen(baseline.hostConfiguration.delivery));
  assert.ok(!("publishing" in baseline.hostConfiguration));
  assert.ok(!JSON.stringify(baseline.hostConfiguration).includes("publicKeyFile"));
  assert.deepEqual(baseline.tauriConfiguration.plugins.updater.endpoints, []);
});

test("test local override uses declared fields in order and changes current input identity", async () => {
  const input = fixture();
  const prior = await input.load();
  input.files.set(join(root, "config/environments/test.local.json"), JSON.stringify({
    delivery: { tilt: { catalogUrl: "local files/catalog.json" }, preview: { catalogUrl: "local files/preview.json" } },
  }));
  const changed = await input.load();
  assert.equal(changed.hostConfiguration.delivery.tilt.catalogUrl, new URL("local%20files/catalog.json", new URL(`${root}/`, "file:")).href);
  assert.equal(changed.hostConfiguration.delivery.preview?.catalogUrl, new URL("local%20files/preview.json", new URL(`${root}/`, "file:")).href);
  assert.equal(changed.hostConfiguration.connectors.npmRegistry, "https://registry.npmjs.org/");
  assert.equal(changed.sources["delivery.tilt.catalogUrl"], "config/environments/test.local.json");
  assert.notEqual(changed.inputDigest, prior.inputDigest);
  input.files.set(join(root, "config/environments/test.local.json"), JSON.stringify({ updater: { enabled: true } }));
  await assert.rejects(input.load(), configurationFailure("updater.enabled", "local_override_forbidden"));
  input.files.set(join(root, "config/environments/test.local.json"), JSON.stringify({ connectors: { npmRegistry: "http://127.0.0.1:4873/" } }));
  await assert.rejects(input.load(), configurationFailure("connectors.npmRegistry", "local_override_forbidden"));
});

test("production missing input fails without consulting test or local files", async () => {
  const input = fixture("production");
  delete input.profile.delivery.tilt;
  input.setProfile();
  input.files.set(join(root, "config/environments/test.local.json"), "secret invalid local JSON");
  await assert.rejects(input.load(), configurationFailure("delivery.tilt", "structure_invalid"));
  assert.ok(input.reads.every(path => !path.endsWith("test.json") && !path.endsWith("test.local.json")));
});

test("offline valid production and enabled test updater produce one Host/platform input", async () => {
  const production = fixture("production");
  production.profile.updater = { enabled: true, endpoint: "https://updates.example.invalid/latest.json", publicKeyFile: "fixture-updater.pub" };
  production.setProfile();
  const productionFor = (os: string, arch: string) => loadApplicationConfiguration({
    repositoryRoot: root, environment: "production", inputReader: production.inputReader, target: desktopTarget(os, arch),
  });
  const result = await productionFor("darwin", "arm64");
  const windows = await productionFor("win32", "x64");
  assert.equal(windows.hostConfiguration.delivery.speech.catalogUrl, result.hostConfiguration.delivery.speech.catalogUrl);
  assert.equal(windows.configuration.updater.enabled, true);
  assert.equal(windows.hostConfiguration.updater.enabled, false);
  assert.equal(windows.hostConfiguration.updater.endpoint, undefined);
  assert.deepEqual(windows.tauriConfiguration.plugins.updater.endpoints, []);
  assert.equal(windows.tauriConfiguration.plugins.updater.pubkey, "");
  assert.notEqual(windows.inputDigest, result.inputDigest);
  assert.equal(result.hostConfiguration.updater.enabled, true);
  assert.equal(result.tauriConfiguration.plugins.updater.pubkey, result.hostConfiguration.updater.publicKey);
  assert.deepEqual(result.tauriConfiguration.plugins.updater.endpoints, [result.hostConfiguration.updater.endpoint]);
  assert.equal(result.tauriConfiguration.plugins.updater.dangerousInsecureTransportProtocol, false);
  for (const id of ["tilt", "cua"] as const) {
    assert.equal(windows.hostConfiguration.delivery[id].catalogUrl, "https://delivery.example.invalid/" + id + "/catalog-windows-x86_64.json");
    assert.equal(result.hostConfiguration.delivery[id].catalogUrl, "https://delivery.example.invalid/" + id + "/catalog.json");
  }
  const local = fixture();
  local.profile.updater = { enabled: true, endpoint: "http://[::1]:43180/updater/latest.json", publicKeyFile: "fixture-updater.pub" };
  local.setProfile();
  const testResult = await local.load();
  assert.equal(testResult.tauriConfiguration.plugins.updater.dangerousInsecureTransportProtocol, true);
  assert.notEqual(testResult.inputDigest, result.inputDigest);
});

test("structure, secrets, timeouts and forbidden sources fail at the single configuration boundary", async () => {
  const changes: Array<(profile: ReturnType<typeof fixture>["profile"]) => void> = [
    profile => { profile.delivery.requestTimeoutSeconds = "120"; },
    profile => { profile.delivery.requestTimeoutSeconds = null; },
    profile => { profile.delivery.requestTimeoutSeconds = 0; },
    profile => { profile.delivery.requestTimeoutSeconds = -1; },
    profile => { profile.delivery.requestTimeoutSeconds = 1.5; },
    profile => { profile.delivery.requestTimeoutSeconds = 2_147_483_648; },
    profile => { profile.delivery.connectTimeoutSeconds = 121; },
    profile => { profile.privateKey = "DO_NOT_PRINT_SECRET_VALUE"; },
    profile => { profile["DO_NOT_PRINT_SECRET_VALUE"] = "private"; },
    profile => { profile.connectors.catalogTag = "latest"; },
    profile => { profile.connectors.catalogTag = "stable"; },
    profile => { profile.connectors.catalogPackage = "@other/catalog"; },
    profile => { profile.connectors.checkIntervalSeconds = 0; },
    profile => { profile.connectors.checkIntervalSeconds = 4_294_967_296; },
    profile => { profile.delivery.tilt.catalogUrl = "http://127.0.0.1/catalog.json"; },
    profile => { profile.delivery.preview.catalogUrl = "file://remote-host/catalog.json"; },
    profile => { profile.connectors.npmRegistry = "http://127.example.invalid/"; },
    profile => { profile.connectors.npmRegistry = "http://127.0.0.1:4873/npm?override=other"; },
    profile => { profile.connectors.npmRegistry = "http://user:secret@localhost/"; },
    profile => { profile.updater.enabled = true; },
  ];
  for (const change of changes) {
    const input = fixture();
    change(input.profile);
    input.setProfile();
    await assert.rejects(input.load(), error => {
      configurationFailure()(error);
      const diagnostics = JSON.stringify(errorDiagnostics(error));
      assert.ok(!diagnostics.includes("DO_NOT_PRINT_SECRET_VALUE"));
      assert.ok(!diagnostics.includes("user:secret"));
      return true;
    });
  }
  const registry = fixture("production");
  registry.profile.connectors.npmRegistry = "https://registry.example.invalid/";
  registry.setProfile();
  await assert.rejects(registry.load(), configurationFailure("connectors.npmRegistry", "source_invalid"));
  const production = fixture("production");
  production.profile.delivery.preview.catalogUrl = "https://127.0.0.1/catalog.json";
  production.setProfile();
  await assert.rejects(production.load(), configurationFailure("delivery.preview.catalogUrl", "source_invalid"));
  production.profile.delivery.preview.catalogUrl = "https://localhost./catalog.json";
  production.setProfile();
  await assert.rejects(production.load(), configurationFailure("delivery.preview.catalogUrl", "source_invalid"));
});

test("unreadable or malformed public material rejects and repaired input explicitly retries", async () => {
  const input = fixture();
  const baseline = await input.load();
  input.files.set(join(root, publicKeyPath), "DO_NOT_PRINT_PRIVATE_KEY");
  await assert.rejects(input.load(), error => {
    configurationFailure("delivery.publicKeyFile", "public_key_invalid")(error);
    assert.ok(!JSON.stringify(errorDiagnostics(error)).includes("DO_NOT_PRINT_PRIVATE_KEY"));
    return true;
  });
  input.files.delete(join(root, publicKeyPath));
  await assert.rejects(input.load(), configurationFailure("delivery.publicKeyFile", "input_unreadable"));
  input.files.set(join(root, publicKeyPath), componentPublicKey);
  assert.deepEqual(await input.load(), baseline);
  input.files.set(join(root, "config/environments/test.json"), '{"token":"DO_NOT_PRINT_JSON_SECRET",');
  await assert.rejects(input.load(), error => {
    configurationFailure("configuration", "input_invalid_json")(error);
    assert.ok(!JSON.stringify(errorDiagnostics(error)).includes("DO_NOT_PRINT_JSON_SECRET"));
    return true;
  });
  input.setProfile();
  assert.deepEqual(await input.load(), baseline);
});

test("the production App can omit Preview delivery and publishing together", async () => {
  const production = fixture("production");
  delete production.profile.delivery.preview;
  delete production.profile.publishing.preview;
  production.setProfile();
  const { configuration, hostConfiguration } = await production.load();
  assert.equal(hostConfiguration.delivery.preview, undefined);
  assert.equal(configuration.publishing.preview, undefined);

  const local = fixture("test");
  delete local.profile.delivery.preview;
  delete local.profile.publishing.preview;
  local.setProfile();
  await assert.rejects(local.load(), configurationFailure("delivery.preview", "structure_invalid"));
});

test("local CUA install sources follow the Host target independently of Preview", async () => {
  const input = fixture();
  for (const [os, arch] of [["win32", "x64"], ["darwin", "arm64"]] as const) {
    const result = await loadApplicationConfiguration({
      repositoryRoot: root, environment: "test", inputReader: input.inputReader, target: desktopTarget(os, arch),
    });
    assert.equal(fileURLToPath(result.hostConfiguration.delivery.cua.catalogUrl),
      join(root, ".runtime/local-delivery/cua/catalog.json"));
  }
});
