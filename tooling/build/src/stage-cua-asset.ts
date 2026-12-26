import { readFile, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { KeyObject } from "node:crypto";
import { stageCuaDriver } from "./stage-cua-driver.ts";
import { withBuildOwner } from "./build-cache.ts";
import { componentSigner, localComponentOutput, publishComponentAsset } from "./component-asset.ts";
import { resolveApplicationBuildContext } from "./application-build-context.ts";

export async function stageCuaAsset(options: {
  root: string; platform: string; key: KeyObject; output: string; catalogName: string; artifactBaseUrl: string;
}) {
  const { root, platform } = options;
  const windows = platform === "win32-x64";
  const directory = await mkdtemp(join(tmpdir(), "sdable-verify-cua-"));
  try {
    await stageCuaDriver({ root, platform, destination: directory });
    const pin = JSON.parse(await readFile(join(directory, "cua-distribution.json"), "utf8"));
    const noticesText = await readFile(join(directory, "LICENSE.cua.md"), "utf8");
    const archive = join(root, ".runtime/cache/cua", pin.archiveSha256 + (windows ? ".zip" : ".tar.gz"));
    return await withBuildOwner(join(options.output, ".publication"), () => publishComponentAsset("cua", {
      ...options, windows, archive, noticesText, version: pin.version, upstreamUrl: pin.url,
      sha256: pin.archiveSha256, binarySha256: windows ? pin.files["cua-driver.exe"] : pin.binarySha256,
    }));
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../../..", import.meta.url));
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args: process.argv.slice(2) });
  if (remainingArgs.length) throw new Error("stage-cua-asset does not accept positional arguments");
  const { environment, configuration } = resolved.context;
  const catalog = configuration.delivery.cua.catalogUrl;
  const destination = environment === "test" ? localComponentOutput(catalog)
    : { output: join(root, "third-party/cua/.runtime/dist"), catalogName: basename(new URL(catalog).pathname) };
  const key = await componentSigner(process.env.SDABLE_PREVIEW_SIGNING_KEY, configuration.delivery.publicKey);
  await stageCuaAsset({ root, platform: process.platform + "-" + process.arch, key, ...destination,
    artifactBaseUrl: configuration.publishing.cua.artifactBaseUrl });
}
