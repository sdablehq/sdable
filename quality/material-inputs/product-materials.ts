import { readFileSync, mkdirSync, existsSync, statSync, realpathSync, rmSync, renameSync } from 'node:fs';
import { join, resolve, relative, sep, isAbsolute } from 'node:path';
import { randomUUID, createHash } from 'node:crypto';
import { publishBytes } from '@sdable/node-operations/publication';
import { appendHandlingError, errorDiagnostics } from '@sdable/node-operations/error-diagnostics';
import { browserPreparationCommand } from './browser-chromium.ts';
import { digestBuildInputs } from '../../tooling/build/src/build-cache.ts';
import { resolveApplicationBuildContext } from '../../tooling/build/src/application-build-context.ts';
import {
  inspectManagedOpenSpecRuntime,
  productDescriptorEnv,
  resolveOpenSpecMaterialRoot,
} from './runtime-material.ts';

export const openSpecRuntimeOwner = 'openspec-runtime' as const;
export const productOwners = ['desktop-build', 'resource-host', openSpecRuntimeOwner, 'preview-tauri', 'preview-web', 'desktop-app', 'legacy-preview-archives', 'cargo-nextest', 'codex-tools', 'claude-tools', 'cursor-tools', 'opencode-tools', 'native-node', 'cua-driver'] as const;
export type ProductOwner = typeof productOwners[number];
export { productDescriptorEnv } from './runtime-material.ts';
export interface ProductMaterial { owner: ProductOwner; paths: Record<string, string>; external: Array<{ name: string; path?: string; digest?: string; limitation: string }> }
export interface PreparedProduct { roots: string[]; files: string[]; placements: Record<string, string>; environmentBindings: import('../runner/types.ts').EnvironmentBinding[]; descriptorPath: string; limitations: string[] }
export class ProductMaterialError extends Error {
  readonly code: string; readonly data: { owner: ProductOwner; stage: string };
  constructor(owner: ProductOwner, stage: string, cause: unknown) {
    super(cause instanceof Error ? cause.message : 'Product material preparation failed', { cause });
    this.name = cause instanceof Error && cause.name === 'AbortError' ? 'AbortError' : 'ProductMaterialError';
    this.code = this.name === 'AbortError' ? 'material_input_cancelled' : 'material_input_failed'; this.data = { owner, stage };
  }
}
const toolBindings: Partial<Record<ProductOwner, readonly string[]>> = {
  'codex-tools': ['SDABLE_CODEX_EXECUTABLE', 'SDABLE_CODEX_ACP_CONNECTOR'],
  'claude-tools': ['SDABLE_CLAUDE_EXECUTABLE', 'SDABLE_CLAUDE_ACP_CONNECTOR'],
  'cursor-tools': ['SDABLE_CURSOR_EXECUTABLE'], 'opencode-tools': ['SDABLE_OPENCODE_EXECUTABLE'],
  'native-node': ['SDABLE_NATIVE_ACCEPTANCE_NODE'],
};
function validatePreviewInput(source: string, id: 'tauri' | 'web'): void {
  const inventory = JSON.parse(readFileSync(join(source, 'bundle-materials.json'), 'utf8'));
  if (inventory.schemaVersion !== 1 || inventory.id !== id || !Array.isArray(inventory.requiredFiles) ||
      inventory.entry !== (id === 'tauri' ? 'preview-tauri/provider.mjs' : 'service-bundle/entry.mjs') || !inventory.requiredFiles.includes(inventory.entry)) throw new Error('Preview input inventory is invalid');
  const base = realpathSync(source), seen = new Set<string>();
  for (const file of inventory.requiredFiles) {
    if (typeof file !== 'string' || !file || file.includes('\\') || isAbsolute(file) || file.split('/').some(part => !part || part === '.' || part === '..') || seen.has(file)) throw new Error('Preview input inventory path is invalid');
    seen.add(file);
    const selected = realpathSync(join(base, file));
    if (!selected.startsWith(base + sep) || !statSync(selected).isFile()) throw new Error(`Preview input is incomplete or escapes stage: ${file}`);
  }
}
export async function prepareProduct(root: string, owner: ProductOwner, signal?: AbortSignal, env: NodeJS.ProcessEnv = process.env): Promise<PreparedProduct> {
  root = realpathSync(root);
  const destination = join(root, '.runtime/test-inputs', randomUUID());
  const staging = destination + '.preparing';
  const paths: Record<string, string> = {}, external: ProductMaterial['external'] = [];
  const limitations: string[] = [];
  let stage = 'prepare';
  const placements: Record<string, string> = {};
  const snapshots: Array<{ from: string; to: string; digest: string }> = [];
  const run = (command: string, args: string[], environment = env) => browserPreparationCommand(command, args, root, environment, signal);
  const copy = async (name: string, from: string) => {
    if (!existsSync(from)) throw new Error(`Required ${owner} output missing: ${from}`);
    const to = join(staging, name); mkdirSync(resolve(to, '..'), { recursive: true });
    const digest = await digestBuildInputs({ namespace: 'test-input', paths: [{ path: from, label: name }] });
    await run('cp', ['-c', '-R', from, to]);
    if (await digestBuildInputs({ namespace: 'test-input', paths: [{ path: to, label: name }] }) !== digest) throw new Error(`Product output changed during snapshot: ${name}`);
    snapshots.push({ from, to, digest }); paths[name] = join(relative(root, destination), name);
  };
  try {
    if (signal?.aborted) throw new DOMException('Material preparation cancelled', 'AbortError');
    mkdirSync(staging, { recursive: true });
    if (toolBindings[owner]) {
      for (const name of toolBindings[owner]!) {
        const value = env[name]; if (!value) throw new Error(`Missing external capability: ${name}`);
        const file = realpathSync(resolve(root, value)); if (!statSync(file).isFile()) throw new Error(`External capability is not a file: ${name}`);
        external.push({ name, path: file, digest: createHash('sha256').update(readFileSync(file)).digest('hex'), limitation: '仅核对工具文件身份；安装闭包、认证会话、远程服务与执行能力未冻结。' });
      }
    } else if (owner === 'cua-driver') {
      const target = process.platform + '-' + process.arch;
      const supplied = env.SDABLE_TEST_CUA_ROOT;
      if (!supplied) await run(process.execPath, ['tooling/build/src/stage-cua-driver.ts']);
      const source = resolve(root, supplied ?? join('.runtime/local-delivery/cua', target));
      const windows = process.platform === 'win32';
      const pin = JSON.parse(readFileSync(join(root, 'third-party/cua', windows ? 'distribution.windows-x64.json' : 'distribution.json'), 'utf8'));
      if (pin.platform !== target) throw new Error('Unsupported CUA driver target');
      const files: Record<string, string> = windows ? pin.files : { 'cua-driver': pin.binarySha256 };
      for (const [name, expected] of Object.entries(files)) {
        const file = join(source, name);
        if (createHash('sha256').update(readFileSync(file)).digest('hex') !== expected) throw new Error('Invalid CUA input: ' + name);
        await copy(name, file);
      }
    } else if (owner === 'legacy-preview-archives') {
      for (const name of ['SDABLE_TEST_OLD_TAURI_ARCHIVE', 'SDABLE_TEST_OLD_WEB_ARCHIVE']) {
        if (!env[name]) throw new Error(`Missing archive: ${name}`);
        const file = resolve(root, env[name]!); if (!statSync(file).isFile()) throw new Error(`Archive is not a file: ${name}`);
        await copy(name, file);
      }
      if (!env.SDABLE_TEST_BUNDLE_CATALOG) throw new Error('Missing external Bundle catalog');
      new URL(env.SDABLE_TEST_BUNDLE_CATALOG);
      external.push({ name: 'SDABLE_TEST_BUNDLE_CATALOG', limitation: '签名 Catalog 是未冻结的远程服务；验证继续由生产 release owner 执行。' });
    } else if (owner === 'cargo-nextest') {
      await run(process.execPath, ['quality/tools/setup.ts']); await copy('cargo-nextest', join(root, '.test-results/tools/cargo-nextest'));
    } else if (owner === openSpecRuntimeOwner) {
      const source = resolveOpenSpecMaterialRoot(root, env);
      const identity = inspectManagedOpenSpecRuntime(source);
      for (const file of [join(source, 'openspec-bundle.json'), identity.cli])
        if (!statSync(file).isFile()) throw new Error(`OpenSpec input is incomplete: ${file}`);
      await copy('openspec', source);
    } else if (owner === 'preview-tauri' || owner === 'preview-web') {
      const id = owner === 'preview-tauri' ? 'tauri' : 'web';
      const source = resolve(root, env[id === 'tauri' ? 'SDABLE_TEST_PREVIEW_TAURI_ROOT' : 'SDABLE_TEST_PREVIEW_WEB_ROOT'] ?? `previews/${id}/.runtime/stage`);
      validatePreviewInput(source, id);
      await copy('stage', source);
    } else if (owner === 'desktop-app') {
      const source = resolve(root, env.SDABLE_TEST_APP_BUNDLE ?? 'target/release/bundle/macos/Sdable.app');
      if (!statSync(source).isDirectory() || !statSync(join(source, 'Contents/MacOS/sdable-desktop')).isFile()) throw new Error('App input is incomplete');
      await copy('Sdable.app', source);
    } else if (owner === 'resource-host') {
      if (!env.SDABLE_TEST_RESOURCE_HOST) throw new Error('Missing prebuilt Host input: SDABLE_TEST_RESOURCE_HOST');
      const source = resolve(root, env.SDABLE_TEST_RESOURCE_HOST);
      if (!statSync(source).isFile()) throw new Error('Host input must be a file');
      await copy('resource-host', source);
    } else {
      const parent = { ...env }; delete parent.SDABLE_BUILD_CONFIGURATION_FILE; delete parent.SDABLE_APPLICATION_CONFIGURATION_FILE; delete parent.SDABLE_BUILD_CONFIGURATION_DIGEST;
      const { resolved: context } = await resolveApplicationBuildContext({ repositoryRoot: root, args: ['--env', 'test'], parentEnvironment: parent });
      await copy('build-context', resolve(context.contextFile, '..'));
      const config = JSON.parse(readFileSync(join(root, 'apps/desktop/host/tauri.conf.json'), 'utf8'));
      for (const resource of Object.keys(config.bundle.resources)) {
        const from = resolve(root, 'apps/desktop/host', resource);
        const local = relative(root, from);
        if (local.startsWith('..') || isAbsolute(local)) throw new Error('Desktop resource escapes source');
        if (local.split(sep).includes('.runtime')) { await copy(local, from); placements[paths[local]!] = local; paths[local] = local; }
      }
      const registry = 'apps/desktop/.runtime/sdable-npm-registry.mjs'; await copy(registry, join(root, registry)); placements[paths[registry]!] = registry; paths[registry] = registry;
    }
    if (['desktop-build', 'resource-host', 'desktop-app', 'preview-tauri', 'preview-web', 'openspec-runtime'].includes(owner)) {
      limitations.push(`${owner}: 仅验证并冻结预先产出的输入字节；未证明其由当前源码或 commit 构建。`);
    }
    stage = 'publication';
    for (const snapshot of snapshots) {
      const name = relative(staging, snapshot.to);
      if (await digestBuildInputs({ namespace: 'test-input', paths: [{ path: snapshot.from, label: name }] }) !== snapshot.digest) throw new Error(`Product output changed before publication: ${name}`);
    }
    if (signal?.aborted) throw new DOMException('Material preparation cancelled', 'AbortError');
    renameSync(staging, destination);
    const descriptorPath = join(relative(root, destination), `${owner}.json`);
    publishBytes(join(root, descriptorPath), JSON.stringify({ owner, paths, external, placements, limitations }) + '\n', { mode: 'createNew' });
    const selected = [...new Set([...Object.values(paths).filter(file => !Object.values(placements).includes(file)), ...Object.keys(placements)])];
    const roots = selected.filter(file => statSync(join(root, file)).isDirectory());
    const files = selected.filter(file => statSync(join(root, file)).isFile());
    const environmentBindings: import('../runner/types.ts').EnvironmentBinding[] = external.map(binding => binding.path ? { name: binding.name, kind: 'file', path: binding.path, digest: binding.digest! } : { name: binding.name, kind: 'present' });
    if (owner === 'legacy-preview-archives') for (const [name, file] of Object.entries(paths)) environmentBindings.push({ name, kind: 'frozen-file', path: realpathSync(resolve(root, env[name]!)), frozenRelative: file, digest: createHash('sha256').update(readFileSync(join(root, file))).digest('hex') });
    return { roots, files, placements, environmentBindings, descriptorPath, limitations };
  } catch (error) {
    const diagnostic = errorDiagnostics(error);
    if (diagnostic.code === 'material_preparation_cleanup_unconfirmed' || diagnostic.handlingErrors?.some(item => item.code === 'material_preparation_cleanup_unconfirmed')) throw appendHandlingError(error, Object.assign(new Error('Preserved material because process cleanup is unconfirmed'), { data: { owner, staging, destination } }));
    let failure: unknown = new ProductMaterialError(owner, stage, error);
    for (const path of [staging, destination]) try { rmSync(path, { recursive: true, force: true }); } catch (cleanup) { failure = appendHandlingError(failure, cleanup); }
    throw failure;
  }
}

export function readProductMaterial(root: string, descriptorPath: string, owner: ProductOwner): ProductMaterial {
  const base = realpathSync(root);
  const inside = (file: string) => {
    if (isAbsolute(file) || file.split(/[\\/]/).includes('..')) throw new Error('Product material path escapes source');
    const result = realpathSync(resolve(base, file)); if (!result.startsWith(base + sep)) throw new Error('Product material escapes source'); return result;
  };
  const descriptor: ProductMaterial = JSON.parse(readFileSync(inside(relative(base, realpathSync(resolve(root, descriptorPath)))), 'utf8'));
  if (descriptor.owner !== owner || !descriptor.paths || !Array.isArray(descriptor.external)) throw new Error('Invalid product material descriptor');
  for (const value of Object.values(descriptor.paths)) inside(value);
  for (const binding of descriptor.external) if (binding.path && createHash('sha256').update(readFileSync(binding.path)).digest('hex') !== binding.digest) throw new Error(`External capability changed: ${binding.name}`);
  return descriptor;
}
export function productEnvironment(root: string, descriptorPath: string, owner: ProductOwner, env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const descriptor = readProductMaterial(root, descriptorPath, owner);
  const projected = { ...env };
  const descriptors = JSON.parse(projected[productDescriptorEnv] ?? '{}'); descriptors[owner] = resolve(root, descriptorPath); projected[productDescriptorEnv] = JSON.stringify(descriptors);
  if (owner === 'desktop-build') {
    const file = join(root, descriptor.paths['build-context']!, 'build-context.json');
    const raw = JSON.parse(readFileSync(file, 'utf8'));
    Object.assign(projected, { SDABLE_BUILD_CONFIGURATION_FILE: file, SDABLE_BUILD_CONFIGURATION_DIGEST: raw.inputDigest, SDABLE_APPLICATION_CONFIGURATION_FILE: join(resolve(file, '..'), raw.hostConfigurationFile) });
  }
  if (owner === 'cua-driver') projected.SDABLE_TEST_CUA_ROOT = resolve(root, descriptor.paths[process.platform === 'win32' ? 'cua-driver.exe' : 'cua-driver']!, '..');
  if (owner === 'preview-tauri') projected.SDABLE_TEST_PREVIEW_TAURI_ROOT = join(root, descriptor.paths.stage!);
  if (owner === 'cargo-nextest') projected.SDABLE_NEXTEST_PATH = join(root, descriptor.paths['cargo-nextest']!);
  if (owner === 'legacy-preview-archives') for (const [name, file] of Object.entries(descriptor.paths)) projected[name] = join(root, file);
  for (const binding of descriptor.external) if (binding.path) projected[binding.name] = binding.path;
  return projected;
}
export function productMaterialFromEnvironment(owner: ProductOwner, env = process.env, root = process.cwd()): ProductMaterial {
  const file = JSON.parse(env[productDescriptorEnv] ?? '{}')[owner]; if (!file) throw new Error(`Missing ${owner} material descriptor`);
  return readProductMaterial(root, file, owner);
}
