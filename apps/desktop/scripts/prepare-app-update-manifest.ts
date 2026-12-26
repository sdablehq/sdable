import { withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import { execFileSync } from "node:child_process";
import { verifyWindowsInstaller } from "../../../tooling/build/src/windows-release.ts";
import { requireUpdateAsset, requireUpdaterRelease } from "../../../tooling/build/src/desktop-target.ts";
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
  const { updater } = resolved.context.configuration;
  if (requireUpdaterRelease(platform) === "signed-nsis") {
    if (!updater.enabled || !updater.publicKey) throw new Error("Installer verification is not enabled for this configuration");
    verifyWindowsInstaller(file, version!);
  }
  if (updater.enabled || resolved.context.environment === "production") {
    if (!updater.publicKey) throw new Error("Missing updater verification key");
    execFileSync("cargo", ["run", "--locked", "--quiet", "-p", "update-verifier", "--", resolve(file), version!], {
      cwd: repositoryRoot, input: updater.publicKey + "\n" + signature,
      timeout: 120000, stdio: ["pipe", "ignore", "inherit"],
    });
  }
  platforms[platform] = { signature, url:joinArtifactUrl(resolved.context.configuration.publishing.updater.artifactBaseUrl, `v${version}`, assetName) };
}
let notes = "See the release notes for this version.";
if (resolved.context.environment === "production") {
  const product = verifyReleaseProduct(repositoryRoot, "app");
  if (!product.ok || product.version !== version || !product.changelogSection) throw new Error("Unverified App release notes or version: " + product.failures.join(", "));
  notes = product.changelogSection;
}
await withBuildOwner(output, () => publishBytes(output,JSON.stringify({version,notes,pub_date:new Date().toISOString(),platforms},null,2)+'\n',{mode:'createNew'}));
console.log('Prepared App update metadata; no artifact was uploaded or published.');
