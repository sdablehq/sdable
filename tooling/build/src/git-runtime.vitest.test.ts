import { afterEach, describe, expect, test } from "vitest";
import { chmod, copyFile, lstat, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  inspectGitRuntime,
  readGitDistribution,
  validateGitDistribution,
  verifyCodeSignature,
  type GitDistribution,
} from "./git-runtime.ts";
import { installGitRuntime, signGitRuntime } from "./install-git-runtime.ts";
import { checkDeploymentTarget } from "./macos-deployment.ts";
import { stageGitRuntime } from "./stage-git-runtime.ts";

const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
const temporaryDirectories: string[] = [];

test("deployment checks require matching app targets and compatible bundled tools", () => {
  checkDeploymentTarget("app", "14.0.0", "14.0", true);
  checkDeploymentTarget("git", "13.6", "14.0");
  expect(() => checkDeploymentTarget("app", "13.0", "14.0", true)).toThrow();
  for (const version of ["14.0.1", "14.1", "15.0", "unknown"]) {
    expect(() => checkDeploymentTarget("git-lfs", version, "14.0")).toThrow();
  }
});

async function temporary(prefix: string): Promise<string> {
  const directory = await mkdtemp(join(tmpdir(), prefix));
  temporaryDirectories.push(directory);
  return directory;
}

afterEach(async () => {
  await Promise.all(temporaryDirectories.splice(0).map(path => rm(path, { recursive: true, force: true })));
});

function digest(value: string | Buffer): string {
  return createHash("sha256").update(value).digest("hex");
}

async function fixtureRuntime(root: string): Promise<void> {
  for (const directory of ["bin", "libexec/git-core", "share/git-core/templates", "etc"]) {
    await mkdir(join(root, directory), { recursive: true });
  }
  const binary = Buffer.from("fixture git binary");
  await writeFile(join(root, "bin/git"), binary);
  await chmod(join(root, "bin/git"), 0o755);
  await writeFile(join(root, "libexec/git-core/git"), binary);
  await chmod(join(root, "libexec/git-core/git"), 0o755);
  for (const name of ["git-add", "git-commit", "git-rev-parse", "git-worktree"]) {
    await symlink("git", join(root, "libexec/git-core", name));
  }
  await writeFile(join(root, "share/git-core/templates/description"), "fixture\n");
  await writeFile(join(root, "etc/gitconfig"), "[core]\n");
}

function declaration(overrides: Partial<GitDistribution> = {}): GitDistribution {
  return {
    schemaVersion: 1,
    version: "2.56.1",
    platform: "darwin-arm64",
    arch: "aarch64",
    minimumMacOS: "14.0",
    directory: "git",
    entry: "bin/git",
    execPath: "libexec/git-core",
    templates: "share/git-core/templates",
    systemConfig: "etc/gitconfig",
    url: "https://github.com/desktop/dugite-native/releases/download/v2.56.1/dugite-native-v2.56.1-238326e-macOS-arm64.tar.gz",
    archiveBytes: 1,
    archiveSha256: "a".repeat(64),
    binarySha256: digest("fixture git binary"),
    license: "GPL-2.0-only",
    source: "https://github.com/git/git/tree/v2.56.1",
    packagingSource: "https://github.com/desktop/dugite-native/tree/v2.56.1",
    licenseTexts: [{ path: "COPYING", sha256: digest("fixture license") }],
    requiredEntries: [
      "bin/git",
      "libexec/git-core/git",
      "libexec/git-core/git-add",
      "libexec/git-core/git-commit",
      "libexec/git-core/git-rev-parse",
      "libexec/git-core/git-worktree",
      "share/git-core/templates/description",
      "etc/gitconfig",
    ],
    excludedEntries: ["libexec/git-core/git-lfs"],
    ...overrides,
  };
}

async function fixtureRepository(): Promise<{ root: string; distribution: GitDistribution; archive: string }> {
  const root = await temporary("sdable-git-repo-");
  await mkdir(join(root, "third-party/git/texts"), { recursive: true });
  await writeFile(join(root, "third-party/git/texts/COPYING"), "fixture license");
  const source = join(root, "source");
  await fixtureRuntime(source);
  await writeFile(join(source, "libexec/git-core/git-lfs"), "fixture lfs");
  const archive = join(root, "fixture.tar.gz");
  const result = spawnSync("/usr/bin/tar", ["-czf", archive, "-C", source, "."], { encoding: "utf8" });
  expect(result.status, result.stderr).toBe(0);
  const bytes = await readFile(archive);
  const distribution = declaration({
    archiveBytes: bytes.length,
    archiveSha256: digest(bytes),
  });
  await writeFile(
    join(root, "third-party/git/distribution.json"),
    `${JSON.stringify(distribution, null, 2)}\n`,
  );
  return { root, distribution, archive };
}

describe("managed Git runtime declaration", () => {
  test("keeps the desktop and managed Git support floor at macOS 14", async () => {
    const config = JSON.parse(await readFile(join(repositoryRoot, "apps/desktop/host/tauri.conf.json"), "utf8"));
    expect(config.bundle.macOS.minimumSystemVersion).toBe("14.0");
    expect(readGitDistribution(repositoryRoot).minimumMacOS).toBe(config.bundle.macOS.minimumSystemVersion);
  });

  test("accepts the repository declaration", () => {
    expect(() => validateGitDistribution(readGitDistribution(repositoryRoot))).not.toThrow();
  });

  test("includes the pinned file client, checks signed relocations and isolates damage", async () => {
    const distribution = readGitDistribution(repositoryRoot);
    expect(distribution.lfs?.version).toBe("3.8.1");
    const source = join(repositoryRoot, "apps/desktop/.runtime/git");
    if (process.platform !== "darwin" || process.arch !== "arm64" || !existsSync(source)) return;
    const root = await temporary("git-with-spaces-");
    const runtime = join(root, "Moved application", "git");
    installGitRuntime(source, runtime);
    await inspectGitRuntime(runtime, {distribution});
    signGitRuntime(runtime, "-");
    const layout = await inspectGitRuntime(runtime, { distribution, verifySignatures:true, verifyMaterialDigest:false });
    const client = join(runtime,distribution.lfs!.entry);
    const env = { HOME: root, PATH: join(runtime,"bin"), GIT_EXEC_PATH: join(runtime,distribution.execPath), GIT_CONFIG_NOSYSTEM:"1" };
    const version = spawnSync(layout.entry, ["lfs","version"], {env,encoding:"utf8"});
    expect(version.stdout, version.stderr).toContain("git-lfs/3.8.1");
    await chmod(client,0o600);
    await expect(inspectGitRuntime(runtime,{distribution, verifyMaterialDigest:false})).rejects.toThrow(/LFS/);
    expect(spawnSync(layout.entry,["--version"],{env,encoding:"utf8"}).status).toBe(0);
    await chmod(client,0o755);
    await inspectGitRuntime(runtime,{distribution,verifySignatures:true,verifyMaterialDigest:false});
  }, 90_000);

  test("rejects a declaration that escapes the runtime directory", () => {
    expect(() => validateGitDistribution(declaration({ entry: "../bin/git" }))).toThrow(/safe relative path/);
  });

  test("rejects a non-arm64 platform", () => {
    expect(() => validateGitDistribution(declaration({ platform: "x64" as never }))).toThrow(/Invalid managed Git/);
  });
});

describe("managed Git runtime inspection", () => {
  test("resolves the delivered layout and helper links", async () => {
    const root = await temporary("sdable-git-layout-");
    await fixtureRuntime(join(root, "git"));
    const distribution = declaration();
    const layout = await inspectGitRuntime(join(root, "git"), { distribution });
    expect(layout.entry.endsWith("bin/git")).toBe(true);
    expect(layout.execPath.endsWith("libexec/git-core")).toBe(true);
    expect(layout.templates.endsWith("share/git-core/templates")).toBe(true);
  });

  test("reports the identity and failing helper when material is missing", async () => {
    const root = await temporary("sdable-git-missing-");
    await fixtureRuntime(join(root, "git"));
    await rm(join(root, "git/libexec/git-core/git-worktree"));
    await expect(inspectGitRuntime(join(root, "git"), { distribution: declaration() }))
      .rejects.toThrow(/2\.56\.1.*git-worktree/);
  });

  test("rejects a helper link that escapes the runtime", async () => {
    const root = await temporary("sdable-git-escape-");
    await fixtureRuntime(join(root, "git"));
    const link = join(root, "git/libexec/git-core/git-add");
    await rm(link);
    await symlink("/bin/sh", link);
    await expect(inspectGitRuntime(join(root, "git"), { distribution: declaration() }))
      .rejects.toThrow(/escapes its runtime|outside its directory|outside the runtime/);
  });

  test("rejects a non-executable entry", async () => {
    const root = await temporary("sdable-git-mode-");
    await fixtureRuntime(join(root, "git"));
    await chmod(join(root, "git/bin/git"), 0o644);
    await expect(inspectGitRuntime(join(root, "git"), { distribution: declaration(), verifySignatures: true }))
      .rejects.toThrow(/not executable/);
  });

  test("accepts a valid nested signature and rejects a corrupted one", async () => {
    if (process.platform !== "darwin" || !existsSync("/usr/bin/codesign")) return;
    const root = await temporary("sdable-git-signature-");
    const binary = join(root, "true");
    await copyFile("/usr/bin/true", binary);
    const signed = spawnSync("/usr/bin/codesign", ["--force", "--sign", "-", binary], { encoding: "utf8" });
    expect(signed.status, signed.stderr).toBe(0);
    expect(() => verifyCodeSignature(binary)).not.toThrow();
    await writeFile(binary, Buffer.concat([await readFile(binary), Buffer.from("\0")]));
    expect(() => verifyCodeSignature(binary)).toThrow(/Invalid code signature/);
  });

  test("verifies thin little-endian Mach-O executables", async () => {
    if (process.platform !== "darwin" || !existsSync("/usr/bin/codesign")) return;
    const root = await temporary("sdable-git-thin-");
    const runtime = join(root, "git");
    await fixtureRuntime(runtime);
    const thin = Buffer.alloc(64);
    thin.writeUInt32LE(0xfeedfacf, 0);
    thin.writeUInt32LE(0x0100000c, 4);
    await writeFile(join(runtime, "bin/git"), thin);
    await expect(inspectGitRuntime(runtime, {
      distribution: declaration({ binarySha256: digest(thin) }),
      verifySignatures: true,
    })).rejects.toThrow(/Invalid code signature/);
  });

  test("fails package inspection when a delivered executable signature is broken", async () => {
    if (process.platform !== "darwin" || !existsSync("/usr/bin/codesign")) return;
    const root = await temporary("sdable-git-broken-signature-");
    const runtime = join(root, "git");
    await fixtureRuntime(runtime);
    const binary = await readFile("/usr/bin/true");
    const corrupted = Buffer.concat([binary, Buffer.from("\0")]);
    for (const relative of ["bin/git", "libexec/git-core/git"]) {
      const path = join(runtime, relative);
      await writeFile(path, binary);
      const signed = spawnSync("/usr/bin/codesign", ["--force", "--sign", "-", path], { encoding: "utf8" });
      expect(signed.status, signed.stderr).toBe(0);
    }
    await writeFile(join(runtime, "bin/git"), corrupted);
    await expect(inspectGitRuntime(runtime, {
      distribution: declaration({ binarySha256: digest(corrupted) }),
      verifySignatures: true,
    })).rejects.toThrow(/Invalid code signature/);
  });
});

describe("managed Git runtime staging", () => {
  test("fails on a digest mismatch and succeeds after the input is restored", async () => {
    const { root, distribution, archive } = await fixtureRepository();
    const output = join(root, "apps/desktop/.runtime/git");
    const original = await readFile(archive);
    const corrupted = Buffer.from(original);
    const middle = Math.floor(corrupted.length / 2);
    corrupted.writeUInt8(corrupted.readUInt8(middle) ^ 0xff, middle);
    const corruptedArchive = join(root, "corrupted.tar.gz");
    await writeFile(corruptedArchive, corrupted);
    expect(corrupted.length).toBe(original.length);

    await expect(stageGitRuntime({
      repositoryRoot: root,
      output,
      distribution,
      archive: corruptedArchive,
    })).rejects.toThrow(/checksum does not match/);
    expect(existsSync(output)).toBe(false);

    const staged = await stageGitRuntime({
      repositoryRoot: root,
      output,
      distribution,
      archive,
    });
    expect(staged.cached).toBe(false);
    expect(staged.layout.entry).toBe(join(output, "bin/git"));
    expect((await lstat(join(output, "libexec/git-core/git-add"))).isSymbolicLink()).toBe(true);
    expect(existsSync(join(output, "libexec/git-core/git-lfs"))).toBe(false);

    const cached = await stageGitRuntime({
      repositoryRoot: root,
      output,
      distribution,
      archive,
    });
    expect(cached.cached).toBe(true);
  });

  test("refuses an unowned runtime directory instead of overwriting it", async () => {
    const { root, distribution, archive } = await fixtureRepository();
    const output = join(root, "apps/desktop/.runtime/git");
    await mkdir(join(output, "unrelated"), { recursive: true });
    await writeFile(join(output, "unrelated/file"), "keep\n");
    await expect(stageGitRuntime({
      repositoryRoot: root,
      output,
      distribution,
      archive,
    })).rejects.toThrow(/unowned Git runtime/);
    expect(existsSync(join(output, "unrelated/file"))).toBe(true);
  });

  test("rejects a license text that differs from its locked source", async () => {
    const { root, distribution, archive } = await fixtureRepository();
    await writeFile(join(root, "third-party/git/texts/COPYING"), "changed license");
    await expect(stageGitRuntime({
      repositoryRoot: root,
      output: join(root, "apps/desktop/.runtime/git"),
      distribution,
      archive,
    })).rejects.toThrow(/license text differs/);
  });
});
