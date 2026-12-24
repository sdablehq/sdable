import { verifyReleaseProduct } from "../../../tooling/build/src/release/candidate-cli.ts";
import { publishBytes } from "@sdable/node-operations/publication";
import { readFileSync, statSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveApplicationBuildContext, joinArtifactUrl } from '../../../tooling/build/src/application-build-context.ts';

const repositoryRoot = resolve(fileURLToPath(new URL('../../..', import.meta.url)));
const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot, args: process.argv.slice(2) });
const [version, output, ...artifacts] = remainingArgs;
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version ?? '') || !output || !artifacts.length) {
  throw new Error('Usage: prepare-app-update-manifest.ts VERSION OUTPUT_JSON darwin-aarch64=APP_ARCHIVE [darwin-x86_64=APP_ARCHIVE]');
}
const platforms: Record<string, { signature: string; url: string }> = {};
const assetNames = new Set<string>();
for (const argument of artifacts) {
  const separator = argument.indexOf('=');
  const platform = argument.slice(0,separator);
  const file = argument.slice(separator+1);
  if (!['darwin-aarch64','darwin-x86_64'].includes(platform) || platforms[platform]) throw new Error('Expected a unique supported macOS platform');
  if (!file.endsWith('.app.tar.gz') || !statSync(file).isFile()) throw new Error('Expected an existing Tauri .app.tar.gz artifact');
  const assetName = basename(file);
  if (assetNames.has(assetName)) throw new Error(`Duplicate release asset filename: ${assetName}`);
  assetNames.add(assetName);
  const signature = readFileSync(`${file}.sig`,'utf8').trim();
  if (!Buffer.from(signature,'base64').toString().startsWith('untrusted comment:')) throw new Error('Expected Tauri updater signature contents');
  platforms[platform] = { signature, url:joinArtifactUrl(resolved.context.configuration.publishing.updater.artifactBaseUrl, `v${version}`, assetName) };
}
let notes = "See the release notes for this version.";
if (resolved.context.environment === "production") {
  const product = verifyReleaseProduct(repositoryRoot, "app");
  if (!product.ok || product.version !== version || !product.changelogSection) throw new Error("Unverified App release notes or version: " + product.failures.join(", "));
  notes = product.changelogSection;
}
publishBytes(output,JSON.stringify({version,notes,pub_date:new Date().toISOString(),platforms},null,2)+'\n',{mode:'createNew'});
console.log('Prepared App update metadata; no artifact was uploaded or published.');
