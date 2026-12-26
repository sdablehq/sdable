import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { repositoryRoot } from "../../config/test-paths.ts";

const script = ".github/scripts/package-macos.sh";
const identity = "Developer ID Application: Example (TEAM)";

// Exercise the real packaging wrapper without a developer certificate or a Mac keychain.
function run(mode: string) {
  const root = mkdtempSync(join(tmpdir(), "signing test-"));
  const temp = join(root, "runner temp");
  const log = join(root, "events");
  const command = (name: string, source: string) =>
    writeFileSync(join(root, name), "#!/bin/bash\nset -eu\n" + source, { mode: 0o700 });
  try {
    mkdirSync(temp);
    writeFileSync(log, "");
    command("security", `
case "$1" in
  list-keychains)
    if [[ "$#" == 3 ]]; then echo '    "/fixture/login keychain"'
    elif [[ "$#" == 5 && "$5" == "/fixture/login keychain" ]]; then echo restored >> "$LOG"
    else [[ "$#" == 6 && -f "$5" && "$6" == "/fixture/login keychain" ]]; echo installed >> "$LOG"; fi ;;
  create-keychain) touch "$4"; echo "$4" > keychain ;;
  set-keychain-settings|unlock-keychain|set-key-partition-list) ;;
  import) [[ "$(cat "$2")" == fixture && -f "$4" ]]; [[ "$MODE" != import-failure ]] ;;
  find-identity)
    if [[ "$MODE" != missing ]]; then echo '1) CERT "${identity}"'; fi
    if [[ "$MODE" == multiple ]]; then echo '2) CERT "${identity}"'; fi ;;
  delete-keychain) rm "$2"; echo deleted >> "$LOG" ;;
  *) exit 2 ;;
esac`);
    command("pnpm", `
[[ "$*" == "package:dmg --env production" && "$APPLE_SIGNING_IDENTITY" == "${identity}" ]]
[[ -z "\${APPLE_CERTIFICATE+x}" && -z "\${APPLE_CERTIFICATE_PASSWORD+x}" ]]
[[ -f "$(cat keychain)" && ! -f "$(dirname "$(cat keychain)")/signing.p12" ]]
echo packaged >> "$LOG"
if [[ "$MODE" == build-failure ]]; then exit 13; fi
mkdir -p target/release/bundle/dmg
echo patched > target/release/bundle/dmg/Sdable.dmg`);
    command("codesign", `
[[ -f "$(cat keychain)" ]]
if [[ "$1" == --force ]]; then
  [[ "$2" == --keychain && "$3" == "$(cat keychain)" && "$4" == --sign && "$5" == "${identity}" ]]
  [[ "$6" == --timestamp && "$(cat "$7")" == patched ]]
  echo signed >> "$LOG"
  if [[ "$MODE" == sign-failure ]]; then exit 14; fi
else
  [[ "$*" == "--verify --strict target/release/bundle/dmg/Sdable.dmg" ]]
  echo verified >> "$LOG"
fi`);
    const result = spawnSync("/bin/bash", [join(repositoryRoot, script)], {
      cwd: root, encoding: "utf8",
      env: { PATH: root + ":/usr/bin:/bin", RUNNER_TEMP: temp, MODE: mode, LOG: log,
        APPLE_CERTIFICATE: Buffer.from("fixture").toString("base64"), APPLE_CERTIFICATE_PASSWORD: "fixture",
        APPLE_TEAM_ID: mode === "wrong-team" ? "OTHER" : "TEAM" },
    });
    assert.ifError(result.error);
    assert.deepEqual(readdirSync(temp), []);
    return { status: result.status, events: readFileSync(log, "utf8").trim().split("\n"), stderr: result.stderr };
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("the same signing identity remains available until the repacked DMG is verified", () => {
  const result = run("success");
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.events, ["installed", "packaged", "signed", "verified", "deleted", "restored"]);
});

test("an unusable signing identity stops the build and cleanup runs on all failure paths", () => {
  for (const mode of ["import-failure", "missing", "multiple", "wrong-team", "build-failure", "sign-failure"]) {
    const result = run(mode);
    assert.notEqual(result.status, 0, mode);
    assert.equal(result.events.includes("packaged"), mode === "build-failure" || mode === "sign-failure", mode);
    assert.equal(result.events.includes("verified"), false, mode);
    assert.deepEqual(result.events.slice(-2), ["deleted", "restored"], mode);
  }
});

test("retries read the signing wrapper from the workflow revision while building the selected release", () => {
  const workflow = (name: string) => readFileSync(join(repositoryRoot, ".github/workflows", name + ".yml"), "utf8");
  const release = workflow("app-release-draft");
  assert.ok(release.includes('git show "$GITHUB_WORKFLOW_SHA:' + script + '"'));
  assert.ok(release.includes('git show "$GITHUB_WORKFLOW_SHA:.github/scripts/check-update-platforms.sh"'));
  assert.ok(release.includes("ref: ${{ needs.detect.outputs.commit }}"));
  assert.ok(release.includes('bash "$RUNNER_TEMP/package-macos.sh"'));
  assert.ok(workflow("production-build").includes("run: bash " + script));
});

test("draft selection accepts dual retries and refuses silent removal of Windows", () => {
  const root = mkdtempSync(join(tmpdir(), "dual draft "));
  try {
    const select = (mode: string, windows: string, retained = false, retry = "") => spawnSync("bash", [
      join(repositoryRoot, ".github/scripts/check-update-platforms.sh"),
    ], { cwd: root, env: { PATH: process.env.PATH, RUNNER_TEMP: root, RETAINED: String(retained),
      DUAL_MODE: mode, WINDOWS_RUN: windows, RETRY_RUN: retry } }).status;
    assert.equal(spawnSync("git", ["init", "-q"], { cwd: root }).status, 0);
    assert.equal(select("", ""), 0);
    assert.equal(select("1", ""), 1);
    assert.equal(select("1", "123"), 0);
    assert.equal(select("1", "123", false, "456"), 1);
    const folder = join(root, "target/release/bundle/updater");
    mkdirSync(folder, { recursive: true });
    const platform = { "darwin-aarch64": {} };
    const index = (platforms: object) => JSON.stringify({ version: "1.2.3", notes: "update", platforms });
    writeFileSync(join(folder, "latest.json"), index(platform));
    assert.notEqual(select("1", "123", true), 0);
    const both = { ...platform, "windows-x86_64": {} };
    writeFileSync(join(folder, "latest.json"), index(both));
    assert.equal(select("1", "123", true), 0);
    assert.equal(select("1", "", true, "456"), 0);
    const check = (extra: object) => spawnSync("jq", ["-e", "--arg", "v", "1.2.3", "-f",
      join(repositoryRoot, ".github/scripts/update-index.jq")],
      { input: JSON.stringify({ ...JSON.parse(index(both)), ...extra }) }).status;
    assert.equal(check({ pub_date: new Date().toISOString() }), 0);
    assert.notEqual(check({ pub_date: "bad" }), 0);
    assert.notEqual(check({ name: "1.2.3" }), 0);
  } finally { rmSync(root, { recursive: true, force: true }); }
});
