import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
function toolNames(path: string): string[] {
  const value: unknown = JSON.parse(readFileSync(path, "utf8"));
  if (!Array.isArray(value) || value.some((tool: unknown) =>
    tool === null || typeof tool !== "object" || !("name" in tool) || typeof tool.name !== "string")) {
    throw new Error(`Invalid tool catalog: ${path}`);
  }
  return value.map(tool => tool.name);
}

const temporary = mkdtempSync(join(tmpdir(), "sdable-tool-types-"));
try {
  const binary = join(temporary, process.platform === "win32" ? "generate.exe" : "generate");
  const compile = spawnSync("rustc", ["--edition=2024", "scripts/generate-tool-types.rs", "-o", binary], { cwd: root, encoding: "utf8" });
  if (compile.status !== 0) throw new Error(compile.stderr || "Tool enum generator failed to compile");
  const run = spawnSync(binary, [], { encoding: "utf8" });
  if (run.status !== 0) throw new Error(run.stderr || "Tool enum generator failed");
  const names = toolNames(fileURLToPath(new URL("../../../packages/preview-contracts/src/browser-tools.json", import.meta.url)));
  if (new Set(names).size !== names.length || names.some(name => !/^browser_[a-z_]+$/.test(name))) throw new Error("Invalid or duplicate Preview browser tool identity");
  const nativeNames = toolNames(fileURLToPath(new URL("../../../packages/preview-contracts/src/native-tools.json", import.meta.url)));
  if (new Set(nativeNames).size !== nativeNames.length || nativeNames.some(name=>!/^[a-z_]+$/.test(name) || names.includes(name))) throw new Error("Invalid native tool catalog");
  const output = run.stdout + `export const previewBrowserToolNames = ${JSON.stringify(names, null, 2)} as const;\nexport type PreviewBrowserToolName = (typeof previewBrowserToolNames)[number];\nexport const previewNativeToolNames = ${JSON.stringify(nativeNames,null,2)} as const;\nexport type PreviewNativeToolName = (typeof previewNativeToolNames)[number];\nexport type RegisteredToolName = SdableToolName | PreviewBrowserToolName | PreviewNativeToolName;\n`;
  const target = join(root, "src/types/toolNames.generated.ts");
  if (process.argv.includes("--write")) writeFileSync(target, output);
  else if (readFileSync(target, "utf8") !== output) throw new Error("Tool types are stale: run node scripts/generate-tool-types.ts --write and complete all tool labels");
} finally { rmSync(temporary, { recursive: true, force: true }); }
