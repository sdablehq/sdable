import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { test, type TestContext } from "vitest";
import { stageNodeSource } from "../../../tooling/build/src/stage-node-source.ts";

async function fixture(t: TestContext) {
  const root = await mkdtemp(path.join(tmpdir(), "sdable-typescript-stage-"));
  t.onTestFinished(() => rm(root, { recursive: true, force: true }));
  const source = path.join(root, "source");
  const output = path.join(root, "output");
  await mkdir(source);
  await mkdir(output);
  return { source, output };
}

function execute(file: string): unknown {
  const result = spawnSync(process.execPath, [file], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout) as unknown;
}

test("source and distribution execute the same imports, child program and adjacent assets", { timeout: 30_000 }, async t => {
  const { source, output } = await fixture(t);
  const programs: Record<string, string> = {
    entry: [
      'import { value } from "./dependency.ts";',
      'import { frozen } from "./frozen.mjs";',
      'import { readFileSync } from "node:fs";',
      'import { execFileSync } from "node:child_process";',
      'import { fileURLToPath } from "node:url";',
      'const lazy = await import("./lazy.ts");',
      'const child: string = fileURLToPath(new URL("./child.ts", import.meta.url));',
      'const childValue = execFileSync(process.execPath, [child], { encoding: "utf8" });',
      'const asset = JSON.parse(readFileSync(new URL("./fixture.json", import.meta.url), "utf8"));',
      'console.log(JSON.stringify({ value, lazy: lazy.value, childValue, frozen, asset }));',
    ].join("\n"),
    dependency: 'export const value: string = "static";',
    lazy: 'export const value: string = "dynamic";',
    child: 'const value: string = "child"; process.stdout.write(value);',
  };
  for (const [name, program] of Object.entries(programs)) {
    const sourceFile = path.join(source, name + ".ts");
    await writeFile(sourceFile, program);
    await stageNodeSource(sourceFile, path.join(output, name + ".mjs"));
  }
  const frozen = 'export const frozen = "retained";\n';
  await writeFile(path.join(source, "frozen.mjs"), frozen);
  await writeFile(path.join(source, "fixture.json"), '{"retained":true}\n');
  for (const name of ["frozen.mjs", "fixture.json"]) {
    await copyFile(path.join(source, name), path.join(output, name));
  }
  const expected = { value: "static", lazy: "dynamic", childValue: "child", frozen: "retained", asset: { retained: true } };
  assert.deepEqual(execute(path.join(source, "entry.ts")), expected);
  assert.deepEqual(execute(path.join(output, "entry.mjs")), expected);
  assert.equal(await readFile(path.join(output, "frozen.mjs"), "utf8"), frozen);
});

test("a TypeScript transform failure leaves the existing staged module unchanged", { timeout: 30_000 }, async t => {
  const { source, output } = await fixture(t);
  const input = path.join(source, "entry.ts");
  const destination = path.join(output, "entry.mjs");
  const previous = 'export const previous = "retained";\n';
  await writeFile(input, "export const = broken;");
  await writeFile(destination, previous);
  await assert.rejects(stageNodeSource(input, destination), /Transform failed/);
  assert.equal(await readFile(destination, "utf8"), previous);
});
