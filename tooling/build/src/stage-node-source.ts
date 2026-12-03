import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { transform } from "esbuild";

const relativeModuleLocations = [
  /(\b(?:from\s*|import\s*\(\s*|import\s*))([\x22\x27])(\.{1,2}\/[^\x22\x27]+)\.ts\2/g,
  /(\bnew\s+URL\s*\(\s*)([\x22\x27])(\.{1,2}\/[^\x22\x27]+)\.ts\2(?=\s*,\s*import\.meta\.url\s*\))/g,
];

export async function stageNodeSource(source: string, destination: string): Promise<void> {
  const input = await readFile(source, "utf8");
  const output = await transform(input, { loader: "ts", format: "esm", target: "node22" });
  let rewritten = output.code;
  for (const location of relativeModuleLocations) {
    rewritten = rewritten.replaceAll(location, (_match, prefix: string, quote: string, specifier: string) =>
      prefix + quote + specifier + ".mjs" + quote);
    if (location.test(rewritten)) throw new Error("Unstaged TypeScript module in " + source);
  }
  await mkdir(dirname(destination), { recursive: true });
  await writeFile(destination, rewritten);
}
