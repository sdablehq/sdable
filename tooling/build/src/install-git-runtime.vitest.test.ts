import { afterEach, describe, expect, test } from "vitest";
import { chmod, mkdir, mkdtemp, readFile, rm, symlink, writeFile, lstat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { installGitRuntime } from "./install-git-runtime.ts";

const temporaryDirectories: string[] = [];

async function temporary(prefix: string): Promise<string> {
  const directory = await mkdtemp(join(tmpdir(), prefix));
  temporaryDirectories.push(directory);
  return directory;
}

afterEach(async () => {
  await Promise.all(temporaryDirectories.splice(0).map(path => rm(path, { recursive: true, force: true })));
});

describe("managed Git runtime installation", () => {
  test("preserves relative links and executable bits", async () => {
    const root = await temporary("sdable-git-install-");
    const source = join(root, "source");
    await mkdir(join(source, "bin"), { recursive: true });
    await mkdir(join(source, "libexec/git-core"), { recursive: true });
    await writeFile(join(source, "bin/git"), "binary");
    await chmod(join(source, "bin/git"), 0o755);
    await symlink("../bin/git", join(source, "libexec/git-core/git-add"));
    const destination = join(root, "Application.app/Contents/Resources/git");
    installGitRuntime(source, destination);
    expect((await lstat(join(destination, "libexec/git-core/git-add"))).isSymbolicLink()).toBe(true);
    expect((await lstat(join(destination, "bin/git"))).mode & 0o111).not.toBe(0);
    expect(await readFile(join(destination, "bin/git"), "utf8")).toBe("binary");
  });

  test("replaces a previous installation with the current material", async () => {
    const root = await temporary("sdable-git-reinstall-");
    const source = join(root, "source");
    await mkdir(source, { recursive: true });
    await writeFile(join(source, "stale.txt"), "old");
    const destination = join(root, "Resources/git");
    installGitRuntime(source, destination);
    expect(await readFile(join(destination, "stale.txt"), "utf8")).toBe("old");
    await rm(join(source, "stale.txt"));
    await writeFile(join(source, "current.txt"), "new");
    installGitRuntime(source, destination);
    await expect(readFile(join(destination, "stale.txt"))).rejects.toThrow();
    expect(await readFile(join(destination, "current.txt"), "utf8")).toBe("new");
  });
});
