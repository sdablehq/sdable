import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";
const { nextest } = JSON.parse(readFileSync(new URL("../config/tools.json", import.meta.url), "utf8"));
if (process.platform !== nextest.platform) throw new Error(`This native workbench setup is declared for ${nextest.platform}; no alternate tool is selected implicitly`);
const root = path.resolve(import.meta.dirname, "../..");
const tools = path.join(root, ".test-results/tools");
mkdirSync(tools, { recursive: true });
const target = path.join(tools, "cargo-nextest");
const version = (binary: string) => spawnSync(binary, ["--version"], { encoding: "utf8" }).stdout?.trim();
if (existsSync(target) && version(target)?.startsWith(`cargo-nextest ${nextest.version} `)) {
  console.log(`Pinned nextest ${nextest.version} is installed`);
} else {
  const staging = mkdtempSync(path.join(tools, ".nextest-"));
  try {
    const response = await fetch(nextest.archive);
    if (!response.ok) throw new Error(`nextest download returned HTTP ${response.status}`);
    const bytes = Buffer.from(await response.arrayBuffer());
    if (createHash("sha256").update(bytes).digest("hex") !== nextest.sha256) throw new Error("nextest archive checksum differs from the reviewed tool pin");
    const archive = path.join(staging, "nextest.tar.gz");
    writeFileSync(archive, bytes);
    const extracted = spawnSync("tar", ["-xzf", archive, "-C", staging, "cargo-nextest"], { encoding: "utf8" });
    if (extracted.status !== 0) throw new Error(`nextest extraction failed: ${extracted.stderr}`);
    const binary = path.join(staging, "cargo-nextest");
    chmodSync(binary, 0o755);
    if (!version(binary)?.startsWith(`cargo-nextest ${nextest.version} `)) throw new Error("nextest binary version differs from the reviewed tool pin");
    renameSync(binary, target);
    console.log(`Installed pinned nextest ${nextest.version}`);
  } finally { rmSync(staging, { recursive: true, force: true }); }
}
