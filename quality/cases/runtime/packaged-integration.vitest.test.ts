import { beforeAll, afterAll, test } from "vitest";
import { productMaterialFromEnvironment } from '../../material-inputs/product-materials.ts';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, mkdirSync, writeFileSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

let root: string;
let stage: string;
let entry: string;
let isolatedTauriStart: typeof import('../../../previews/tauri/src/startup.ts').isolatedTauriStart;
beforeAll(async () => {
  root = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-integration-e2e-')));
  stage = productMaterialFromEnvironment('preview-tauri').paths.stage!;
  entry = join(stage, 'service-bundle/entry.mjs');
  ({ isolatedTauriStart } = await import(pathToFileURL(join(stage, 'preview-tauri/startup.mjs')).href));
});
afterAll(() => { if (root) rmSync(root, { recursive: true, force: true }); });

interface PlanResponse {
  protocolVersion: number;
  plan: { status: string };
  mutations: Array<{ path: string; before: string | null; after: string }>;
}
interface BundleResponse {
  result?: { workingDirectory: string; response: PlanResponse };
  error?: string;
  diagnostics?: { code: number; data: { operation: string; stderr: string } };
}

function inspect(workspace: string, environment = '') {
  const processResult = spawnSync(process.execPath, [entry], {
    input: JSON.stringify({ protocolVersion: 1, action: 'integration', bundleId: 'tauri', workspace,
      configuration: { kind: 'tauri', execution: { kind: 'hostProcess' }, workingDirectory: '.',
        setup: null, start: 'pnpm tauri dev', environment, timeoutSeconds: 240 } }),
    env: { ...process.env, TAURI_APP_PATH: '/host-app-must-not-leak', TAURI_FRONTEND_PATH: '/host-frontend-must-not-leak' },
    encoding: 'utf8', timeout: 30_000,
  });
  assert.ok(processResult.stdout, processResult.stderr);
  return { ...processResult, envelope: JSON.parse(processResult.stdout) as BundleResponse };
}

function ready(result: ReturnType<typeof inspect>): PlanResponse {
  assert.equal(result.status, 0, result.envelope.error ?? result.stderr);
  assert.equal(result.envelope.result?.workingDirectory, '.');
  return result.envelope.result!.response;
}

function write(workspace: string, path: string, value: string) {
  mkdirSync(dirname(join(workspace, path)), { recursive: true });
  writeFileSync(join(workspace, path), value);
}

test("packaged integration preserves read-only planning, diagnostics and recovery", async () => {
  for (const [name, application, frontend] of [
    ['default', 'src-tauri', '.'], ['nested', 'apps/desktop/host', 'apps/desktop'],
  ] as const) {
    const workspace = join(root, name);
    const files: Record<string, string> = {
      [`${application}/Cargo.toml`]: '[package]\nname = "demo"\n',
      [`${application}/src/main.rs`]: 'fn main() { tauri::Builder::default().run(tauri::generate_context!()).unwrap(); }\n',
      [`${application}/capabilities/default.json`]: '{"identifier":"default","permissions":[]}',
      [`${application}/tauri.conf.json`]: '{"identifier":"com.example.preview","build":{"beforeBuildCommand":"pnpm build"},"app":{}}',
      [`${frontend}/package.json`]: '{"devDependencies":{}}',
      [`${frontend}/src/main.ts`]: "console.log('app');\n",
    };
    if (name === 'nested') files['package.json'] = '{"name":"workspace"}';
    for (const [path, content] of Object.entries(files)) write(workspace, path, content);
    const response = ready(inspect(workspace));
    assert.equal(response.protocolVersion, 1);
    assert.equal(response.plan.status, 'changesRequired');
    assert.ok(response.mutations.some(mutation => mutation.path === `${application}/tauri.conf.json`));
    assert.ok(response.mutations.some(mutation => mutation.path === join(frontend, 'package.json')));

    const runtime = join(root, `${name}-runtime`);
    mkdirSync(runtime);
    const request = { workspace, workingDirectory: '.', startCommand: 'pnpm tauri dev', instanceKey: name, frontendPort: 59123 };
    const isolated = await isolatedTauriStart(request, runtime);
    assert.equal(isolated.environment?.TAURI_APP_PATH, join(workspace, application));
    assert.equal(isolated.environment?.TAURI_FRONTEND_PATH, join(workspace, frontend));
    const isolatedConfig = JSON.parse(readFileSync(join(runtime, 'tauri.preview.conf.json'), 'utf8')) as {
      identifier: string; build: { devUrl: null; beforeDevCommand: { script: string; wait: boolean } };
    };
    assert.match(isolatedConfig.identifier, /^com\.example\.preview\.preview\.p[0-9a-f]{16}$/);
    assert.deepEqual(isolatedConfig.build, { devUrl: null, beforeDevCommand: { script: 'pnpm build', wait: true } });
    assert.ok(isolated.command.includes(join(runtime, 'tauri.preview.conf.json')));
    const otherRuntime = join(root, `${name}-other-runtime`);
    mkdirSync(otherRuntime);
    await isolatedTauriStart({ ...request, instanceKey: `${name}-other` }, otherRuntime);
    assert.notEqual(JSON.parse(readFileSync(join(otherRuntime, 'tauri.preview.conf.json'), 'utf8')).identifier, isolatedConfig.identifier);
    for (const [path, content] of Object.entries(files)) assert.equal(readFileSync(join(workspace, path), 'utf8'), content);

    for (const mutation of response.mutations) {
      assert.ok(resolve(workspace, mutation.path).startsWith(workspace + '/'));
      write(workspace, mutation.path, mutation.after);
    }
    const repeated = ready(inspect(workspace));
    assert.equal(repeated.plan.status, 'ready');
    assert.equal(repeated.mutations.length, 0);

    write(workspace, 'other/host/tauri.conf.json', '{}');
    const ambiguous = inspect(workspace);
    assert.notEqual(ambiguous.status, 0);
    assert.match(ambiguous.envelope.error!, /Multiple Tauri applications/);
    assert.equal(ambiguous.envelope.diagnostics?.data.operation, 'inspect');
    assert.match(ambiguous.envelope.diagnostics!.data.stderr, /TAURI_APP_PATH/);
    const rejectedRuntime = join(root, `${name}-rejected-runtime`);
    mkdirSync(rejectedRuntime);
    await assert.rejects(isolatedTauriStart(request, rejectedRuntime), /Multiple Tauri applications/);
    assert.equal(existsSync(join(rejectedRuntime, 'tauri.preview.conf.json')), false);
    const environment = `TAURI_APP_PATH=${application}\nTAURI_FRONTEND_PATH=${frontend}`;
    assert.equal(ready(inspect(workspace, environment)).plan.status, 'ready');
    await isolatedTauriStart({ ...request, environment: { TAURI_APP_PATH: application, TAURI_FRONTEND_PATH: frontend } }, rejectedRuntime);
    assert.equal(existsSync(join(rejectedRuntime, 'tauri.preview.conf.json')), true);
    const missing = inspect(workspace, 'TAURI_APP_PATH=missing');
    assert.notEqual(missing.status, 0);
    assert.match(missing.envelope.diagnostics!.data.stderr, /missing/);
    write(workspace, `${application}/src/sdable_preview.rs`, 'conflicting user code');
    assert.notEqual(inspect(workspace, environment).status, 0);
    assert.equal(readFileSync(join(workspace, `${application}/src/sdable_preview.rs`), 'utf8'), 'conflicting user code');
  }
  const incompatible = spawnSync(join(stage, 'preview-tauri/integration'), [], {
    input: JSON.stringify({ protocolVersion: 99, projectRoot: root, workingDirectory: '.' }), encoding: 'utf8', timeout: 30_000,
  });
  assert.notEqual(incompatible.status, 0);
  assert.match(incompatible.stderr, /unsupported integration protocol/);
}, 120_000);
