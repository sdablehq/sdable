import { nativeBuildTarget } from "./desktop-target.ts";
import { syncBuildTreeIfChanged, withBuildOwner, writeBuildFileIfChanged } from "./build-cache.ts";
import { existsSync, mkdirSync, mkdtempSync, rmSync, readFileSync, readdirSync, copyFileSync, chmodSync, cpSync, writeFileSync, realpathSync, lstatSync } from 'node:fs';
import { dirname, join, resolve, basename, relative, isAbsolute, sep } from 'node:path';
import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { hasErrorCode } from '@sdable/node-operations/error-diagnostics';
export interface ThirdPartyNoticeRecord {
  kind: string; name: string; version: string; license: string; texts: string[];
  sources: Array<{ url: string; basis: string }>;
}

interface SupplementalText { file: string; sha256: string; url: string; basis: string }
interface PackageManifest {
  name: string;
  version: string;
  license?: string;
  dependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  private?: boolean;
}
interface NoticeGap { kind: string; name: string; version: string; reason: string }
interface NoticeIndex {
  schemaVersion: number;
  runtimeGaps: string[];
  packages: ThirdPartyNoticeRecord[];
  missing: NoticeGap[];
}
interface CargoNode { id: string; deps: Array<{ pkg: string; dep_kinds: Array<{ kind: string | null }> }> }
interface CargoPackage { id: string; name: string; version: string; source: string | null; manifest_path: string; license?: string }
interface CargoMetadata { resolve: { nodes: CargoNode[] }; packages: CargoPackage[] }
interface SwiftPin { identity: string; state: { revision: string; version?: string } }
interface SwiftResolution { pins: SwiftPin[] }
export interface NoticeSummary {
  packages: number;
  missingTexts: number;
  runtimeGaps: string[];
  output: string;
  strictFailed: boolean;
}

export function resolveNpmDependencyManifest(manifestPath: string, name: string): string | null {
  const search = createRequire(manifestPath).resolve.paths(name);
  const path = search?.map(base => join(base, name, 'package.json')).find(existsSync);
  return path ? realpathSync(path) : null;
}

export interface NoticeOptions {
  repositoryRoot: string;
  productManifest: string;
  output: string;
  strict?: boolean;
  npmManifests?: string[];
  cargoTargets?: Array<{ manifest: string; target?: string }>;
  swiftPackages?: string[];
  bundledLicenseManifests?: string[];
  additionalRecords?: ThirdPartyNoticeRecord[];
  supplementalAssets?: Array<{ source: string; destination: string }>;
  supplementalLicenseFiles?: Array<{ file: string; source: string }>;
}

export async function stageThirdPartyNotices({
  repositoryRoot, productManifest, output, strict = false, npmManifests = [],
  cargoTargets = [], swiftPackages = [], bundledLicenseManifests = [],
  additionalRecords = [], supplementalAssets = [], supplementalLicenseFiles = [],
}: NoticeOptions): Promise<NoticeSummary> {
const workspaceRoot = realpathSync(repositoryRoot);
const workspaceLicense = (JSON.parse(readFileSync(join(workspaceRoot, "package.json"), "utf8")) as PackageManifest).license;
const destination = resolve(output);
mkdirSync(dirname(destination), { recursive: true });
return withBuildOwner(destination + ".stage", async () => {
inspectNoticeOutput(destination);
const stageOutput = mkdtempSync(join(dirname(destination), `.${basename(destination)}-stage-`));
try {
const records: ThirdPartyNoticeRecord[] = [];
const seen = new Set<string>();
const missing: NoticeGap[] = [];
const supplemental = (JSON.parse(readFileSync(new URL('../resources/license-sources.json', import.meta.url),'utf8')) as {
  packages: Record<string, SupplementalText[]>;
}).packages;
function copyNotice(source: string, destination: string): void {
  if(existsSync(destination)) chmodSync(destination,0o644);
  copyFileSync(source,destination); chmodSync(destination,0o644);
}
function collect(kind: string, name: string, version: string, directory: string, license?: string): void {
  const id = `${kind}:${name}@${version}`;
  if (seen.has(id)) return;
  seen.add(id);
  const destination = `${kind}/${name.replaceAll('/', '__')}@${version}`;
  const files = readdirSync(directory, {withFileTypes:true}).filter(entry => entry.isFile() && /^(licen[cs]e|notice|third[._-]?party[._-]?(?:notices|licen[cs]es)|copying|copyright|unlicense)([._-]|$)/i.test(entry.name));
  mkdirSync(join(stageOutput,destination), {recursive:true});
  for (const file of files) copyNotice(join(directory,file.name),join(stageOutput,destination,file.name));
  const extra = supplemental[id] ?? [];
  const extraTexts: string[] = [];
  for (const text of extra) {
    const data = readFileSync(supplementalLicenseFiles.find(input => input.file === text.file)?.source ?? fileURLToPath(new URL('../resources/' + text.file, import.meta.url)));
    if (createHash('sha256').update(data).digest('hex') !== text.sha256) throw new Error(`Supplemental license digest mismatch: ${id}`);
    const target = `${destination}/${basename(text.file)}`;
    writeFileSync(join(stageOutput,target),data); extraTexts.push(target);
  }
  const record = {kind,name,version,license:license ?? 'UNRECORDED',texts:[...files.map(file=>`${destination}/${file.name}`),...extraTexts],sources:extra.map(({url,basis})=>({url,basis}))};
  records.push(record);
  if (!files.length && !extra.length) missing.push({kind,name,version,reason:'No license text in installed package root'});
}
function npmClosure(manifestPath: string): void {
  const manifest = JSON.parse(readFileSync(manifestPath,'utf8')) as PackageManifest;
  const directory = dirname(manifestPath);
  const id = `npm:${manifest.name}@${manifest.version}`;
  if (seen.has(id)) return;
  const workspacePath = relative(workspaceRoot, realpathSync(directory));
  const firstParty = manifest.private && manifest.license === workspaceLicense &&
    !isAbsolute(workspacePath) && !workspacePath.startsWith('..' + sep) && workspacePath !== '..' &&
    !workspacePath.split(sep).includes('node_modules');
  if (firstParty) seen.add(id);
  else collect('npm',manifest.name,manifest.version,directory,manifest.license);
  for (const name of Object.keys({...manifest.dependencies,...manifest.optionalDependencies})) {
    const path = resolveNpmDependencyManifest(manifestPath, name);
    if (!path) {
      if (manifest.optionalDependencies?.[name]) continue;
      throw new Error(`Required dependency unavailable: ${manifest.name} -> ${name}`);
    }
    npmClosure(path);
  }
}
const product = JSON.parse(readFileSync(productManifest, 'utf8')) as PackageManifest;
for (const name of Object.keys({ ...product.dependencies, ...product.optionalDependencies })) {
  const entry = resolveNpmDependencyManifest(productManifest, name);
  if (!entry) {
    if (product.optionalDependencies?.[name]) continue;
    throw new Error(`Required product dependency unavailable: ${name}`);
  }
  npmClosure(entry);
}
for (const manifest of npmManifests) npmClosure(manifest);
for (const licenseManifest of bundledLicenseManifests) {
const bundledLicenses = JSON.parse(readFileSync(licenseManifest, 'utf8')) as {
  packages: { name: string; version: string; source: string; license: string; licenseText: string; noticeText?: string }[];
};
for (const item of bundledLicenses.packages) {
  const id = `npm:${item.name}@${item.version}`;
  if (seen.has(id)) continue;
  seen.add(id);
  const directory = `npm/${item.name.replaceAll('/', '__')}@${item.version}`;
  mkdirSync(join(stageOutput, directory), { recursive: true });
  const texts: string[] = [];
  for (const [name, text] of [['LICENSE', item.licenseText], ['NOTICE', item.noticeText]] as const) {
    if (!text?.trim()) continue;
    const file = `${directory}/${name}`;
    writeFileSync(join(stageOutput, file), text); texts.push(file);
  }
  records.push({ kind: 'npm', name: item.name, version: item.version, license: item.license, texts,
    sources: [{ url: item.source, basis: 'Pinned production dependency bundled into the delivered product' }] });
  if (!texts.length) missing.push({ kind: 'npm', name: item.name, version: item.version, reason: 'Bundled dependency has no license text' });
}
}
if (cargoTargets.length) {
const cargo = spawnSync('cargo',['metadata','--format-version','1','--locked','--offline','--filter-platform',nativeBuildTarget().triple],{cwd: repositoryRoot, encoding:'utf8',maxBuffer:32*1024*1024});
if (cargo.status !== 0) throw new Error('Cargo metadata failed; fetch locked dependencies before staging notices');
const metadata = JSON.parse(cargo.stdout) as CargoMetadata;
const nodes = new Map(metadata.resolve.nodes.map(node=>[node.id,node]));
const included = new Set<string>();
function visit(id: string): void { if(included.has(id)) return; included.add(id); for(const dep of nodes.get(id)?.deps ?? []) if(dep.dep_kinds.some(kind=>kind.kind !== 'dev')) visit(dep.pkg); }
for (const declaration of cargoTargets) {
  const target = metadata.packages.find(pkg => resolve(pkg.manifest_path) === resolve(declaration.manifest));
  if (!target) throw new Error(`Cargo metadata has no delivered target package ${declaration.manifest}`);
  visit(target.id);
}
for (const pkg of metadata.packages.filter(pkg=>included.has(pkg.id))) {
  if (!pkg.source) continue;
  collect('cargo',pkg.name,pkg.version,dirname(pkg.manifest_path),pkg.license);
}
}
records.push(...additionalRecords);
const runtimeGaps: string[] = [];
for (const swiftPackage of swiftPackages) {
  const swiftRoot = join(swiftPackage, '.build/checkouts');
  if (!existsSync(join(swiftPackage, 'Package.resolved'))) continue;
  if (existsSync(swiftRoot)) {
    const resolution = JSON.parse(readFileSync(join(swiftPackage, 'Package.resolved'),'utf8')) as SwiftResolution;
    for (const pin of resolution.pins) {
      const directory = join(swiftRoot,pin.identity);
      const revision = spawnSync('git',['-C',directory,'rev-parse','HEAD'],{encoding:'utf8'});
      if (revision.status !== 0 || revision.stdout.trim() !== pin.state.revision) throw new Error(`Swift checkout differs from locked revision: ${pin.identity}`);
      collect('swift',pin.identity,pin.state.version ?? pin.state.revision,directory,'see upstream license');
      const destination = join(stageOutput,'swift',`${pin.identity}@${pin.state.version ?? pin.state.revision}`);
      function nested(base: string, relative = ''): void {
        for(const entry of readdirSync(base,{withFileTypes:true})) {
          if(entry.name === '.git' || entry.name === '.build') continue;
          const rel=join(relative,entry.name);
          if(entry.isDirectory()) nested(join(base,entry.name),rel);
          else if(entry.isFile() && /^(licen[cs]e|notice|copying)([._-]|$)/i.test(entry.name)) {
            mkdirSync(dirname(join(destination,rel)),{recursive:true}); copyNotice(join(base,entry.name),join(destination,rel));
          }
        }
      }
      nested(directory);
    }
  } else runtimeGaps.push('Swift dependency checkouts not staged; build the declared native target and recollect');
}
for (const file of ['LICENSE', 'TRADEMARK.md', 'THIRD_PARTY_NOTICES.md']) {
  copyFileSync(join(repositoryRoot, file), join(stageOutput, file));
}
for (const asset of supplementalAssets) {
  const destination = join(stageOutput, asset.destination);
  mkdirSync(dirname(destination), { recursive: true });
  cpSync(asset.source, destination, { recursive: true, dereference: true });
}
writeFileSync(join(stageOutput,'index.json'),`${JSON.stringify({schemaVersion:1,scope:'Delivered product dependency inventory; not proof of release approval',runtimeGaps,packages:records.sort((a,b)=>`${a.kind}:${a.name}`.localeCompare(`${b.kind}:${b.name}`)),missing},null,2)}\n`);
return await publishNoticeTree(stageOutput, destination, { strict });
} finally { rmSync(stageOutput, { recursive: true, force: true }); }
});
}

export async function publishNoticeTree(
  stageOutput: string,
  output: string,
  { strict = false }: { strict?: boolean } = {},
): Promise<NoticeSummary> {
  const ownedBefore = inspectNoticeOutput(output);
  const indexPath = join(stageOutput, 'index.json');
  const index = JSON.parse(readFileSync(indexPath, 'utf8')) as NoticeIndex;
  if (index.schemaVersion !== 1 || !Array.isArray(index.packages) ||
      !Array.isArray(index.missing) || !Array.isArray(index.runtimeGaps)) {
    throw new Error('Invalid generated notice inventory');
  }
  try {
    await syncBuildTreeIfChanged(stageOutput, output, { exclude: ['index.json'] });
    await writeBuildFileIfChanged(join(output, 'index.json'), readFileSync(indexPath), { mode: 0o600 });
  } catch (error) {
    if (!ownedBefore) rmSync(output, { recursive: true, force: true });
    throw error;
  }
  return { packages: index.packages.length, missingTexts: index.missing.length,
    runtimeGaps: index.runtimeGaps, output, strictFailed: strict && Boolean(index.missing.length || index.runtimeGaps.length) };
}

function inspectNoticeOutput(output: string): boolean {
  let metadata: ReturnType<typeof lstatSync>;
  try { metadata = lstatSync(output); }
  catch (error) { if (hasErrorCode(error, 'ENOENT')) return false; throw error; }
  if (!metadata.isDirectory()) throw new Error('Refusing to replace a non-inventory output directory');
  if (!readdirSync(output).length) return false;
  let marker: ReturnType<typeof lstatSync>;
  try { marker = lstatSync(join(output, 'index.json')); }
  catch (error) { if (hasErrorCode(error, 'ENOENT')) throw new Error('Refusing to replace a non-inventory output directory'); throw error; }
  if (!marker.isFile()) throw new Error('Refusing to replace a non-inventory output directory');
  const index = JSON.parse(readFileSync(join(output, 'index.json'), 'utf8')) as Partial<NoticeIndex>;
  if (index.schemaVersion !== 1 || !Array.isArray(index.packages)) throw new Error('Invalid existing notice inventory');
  return true;
}
