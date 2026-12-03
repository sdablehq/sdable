import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Project } from "../../../apps/desktop/src/types/project.ts";

export interface NativeReviewFixture {
  boundary: string;
  previewConfiguration: "unknown";
  projectId: string; changeId: string; changeTitle: string; requirementKey: string;
  resourcePath: string; resourceDirectory: string; stage: string; revision: number;
  sessions: { role: "worker" | "reviewer" | "failed"; id: string; turnId: string; title: string }[];
}

export const nativeReviewImage = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLbtAAAAABJRU5ErkJggg==";

export function buildNativeReviewFixture(root: string, scratch: string, target: string) {
  mkdirSync(scratch, { recursive: true });
  const manifest = join(scratch, "Cargo.toml");
  writeFileSync(manifest, `[package]\nname = "evidence-review-native-producer"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n[[bin]]\nname = "evidence-review-native-producer"\npath = ${JSON.stringify(join(root, "quality/fixtures/native/evidence-review-native-producer.rs"))}\n[dependencies]\nsdable-core = { path = ${JSON.stringify(join(root, "crates/sdable-core"))}, features = ["test-support"] }\nserde_json = "1.0.140"\n`);
  execFileSync("cargo", ["build", "--offline", "--manifest-path", manifest, "--target-dir", target], { cwd: root, stdio: "inherit", timeout: 20 * 60_000 });
  return join(target, "debug/evidence-review-native-producer");
}

export function seedNativeReviewFixture(executable: string, input: {
  project: Project; temporary: string; appData: string; head: string; applicationStopped: true;
  selection: { model: string; reasoningEffort: string | null };
}) {
  const temporary = realpathSync(input.temporary);
  assert.ok(realpathSync(input.project.sourcePath).startsWith(`${temporary}/`));
  const request = join(temporary, "fixture-input.json");
  const output = join(temporary, "fixture-result.json");
  writeFileSync(request, JSON.stringify({ ...input, nowMs: Date.now(), imageDataUri: nativeReviewImage }));
  execFileSync(executable, [request, output], { stdio: "inherit", timeout: 60_000 });
  return JSON.parse(readFileSync(output, "utf8")) as NativeReviewFixture;
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) {
  const [root, scratch, target] = process.argv.slice(2);
  assert.ok(root && scratch && target, "Usage: evidence-review-native-fixture.ts ROOT SCRATCH TARGET (build only)");
  process.stdout.write(`${buildNativeReviewFixture(resolve(root), resolve(scratch), resolve(target))}\n`);
}
