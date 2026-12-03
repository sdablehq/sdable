import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { compile } from "json-schema-to-typescript";

function withoutGeneratedComments(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(withoutGeneratedComments);
  if (!value || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value)
    .filter(([key, item]) =>
      !(key === "description" && typeof item === "string")
      && !(key === "minItems" && typeof item === "number")
      && !(key === "maxItems" && typeof item === "number"))
    .map(([key, item]) => [key, withoutGeneratedComments(item)]));
}

export async function generateSchemaTypes(root: string, contracts: ReadonlyArray<readonly [string, string]>, command: string, check: boolean): Promise<void> {
  for (const [input, relativeOutput] of contracts) {
    const output = path.join(root, relativeOutput);
    const schema = withoutGeneratedComments(JSON.parse(readFileSync(path.join(root, input), "utf8"))) as Parameters<typeof compile>[0];
    const name = path.basename(input, ".schema.json").replace(/(^|[-_])(\w)/gu, (_, __, character: string) => character.toUpperCase());
    const source = await compile(schema, name, {
      bannerComment: "",
      unknownAny: true,
      ignoreMinAndMaxItems: true,
    });
    let previous: string | undefined;
    try { previous = readFileSync(output, "utf8"); } catch (error) {
      if (!(error instanceof Error) || !("code" in error) || error.code !== "ENOENT") throw error;
    }
    if (previous === source) continue;
    if (check) throw new Error(`Contract types are stale: ${relativeOutput}; run ${command}`);
    writeFileSync(output, source);
  }
}
