import { requireUpdateAsset, requireUpdaterRelease } from "../../../tooling/build/src/desktop-target.ts";
import { publishBytes } from "@sdable/node-operations/publication";
import { readFileSync, statSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveApplicationBuildContext, joinArtifactUrl } from '../../../tooling/build/src/application-build-context.ts';

const repositoryRoot = fileURLToPath(new URL('../../..', import.meta.url));
const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot, args: process.argv.slice(2) });
const [version, output, ...artifacts] = remainingArgs;
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version ?? '') || !output || !artifacts.length) {
  throw new Error('Usage: prepare-app-update-manifest.ts VERSION OUTPUT_JSON PLATFORM=APP_ARCHIVE [...]');
}
const platforms: Record<string, { signature: string; url: string }> = {};
const assetNames = new Set<string>();
for (const argument of artifacts) {
  const separator = argument.indexOf('=');
  const platform = argument.slice(0,separator);
  const file = argument.slice(separator+1);
  if (separator <= 0 || platforms[platform]) throw new Error('Expected a unique updater platform');
  requireUpdateAsset(platform, file);
  if (!statSync(file).isFile()) throw new Error('Expected an existing updater artifact');
  const assetName = basename(file);
  if (assetNames.has(assetName)) throw new Error(`Duplicate release asset filename: ${assetName}`);
  assetNames.add(assetName);
  const signature = readFileSync(`${file}.sig`,'utf8').trim();
  if (!Buffer.from(signature,'base64').toString().startsWith('untrusted comment:')) throw new Error('Expected Tauri updater signature contents');
  requireUpdaterRelease(platform);
  platforms[platform] = { signature, url:joinArtifactUrl(resolved.context.configuration.publishing.updater.artifactBaseUrl, `v${version}`, assetName) };
}
publishBytes(output,JSON.stringify({version,notes:'See the release notes for this version.',pub_date:new Date().toISOString(),platforms},null,2)+'\n',{mode:'createNew'});
console.log('Prepared App update metadata; no artifact was uploaded or published.');
