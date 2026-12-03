import { build } from "esbuild";
import { join } from "node:path";
import { repositoryPath } from "../../config/test-paths.ts";

export async function stageCuaFixture(previewDirectory: string): Promise<void> {
  await build({
    entryPoints: [repositoryPath("quality/fixtures/native/fake-cua-sdk.ts")],
    outfile: join(previewDirectory, "node_modules/@trycua/cua-driver/dist/index.js"),
    bundle: true, platform: "node", format: "esm", target: "node24",
    packages: "bundle", sourcemap: false,
  });
}
