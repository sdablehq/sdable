import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { inspectGitRuntime, readGitDistribution } from "./git-runtime.ts";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const distribution = readGitDistribution(root);
const git = await inspectGitRuntime(join(root, "apps/desktop/.runtime/git"), { distribution });
const temporary = mkdtempSync(join(tmpdir(), "sdable-git "));
try {
  const cwd = join(temporary, "测试 repository");
  mkdirSync(cwd);
  const env: NodeJS.ProcessEnv = {
    PATH: "", HOME: temporary, GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: join(temporary, "empty"),
    GIT_EXEC_PATH: git.execPath, GIT_TEMPLATE_DIR: git.templates, GIT_TERMINAL_PROMPT: "0",
    GIT_AUTHOR_NAME: "Fixture", GIT_COMMITTER_NAME: "Fixture",
    GIT_AUTHOR_EMAIL: "fixture@example.invalid", GIT_COMMITTER_EMAIL: "fixture@example.invalid",
    TEMP: temporary, TMP: temporary, TMPDIR: temporary,
  };
  if (process.platform === "win32") {
    env.SystemRoot = process.env.SystemRoot;
    env.WINDIR = process.env.WINDIR;
    env.USERPROFILE = temporary;
    env.ComSpec = process.env.ComSpec;
  }
  const run = (...args: string[]) => {
    const command = spawnSync(git.entry, args, { env, cwd, encoding: "utf8", timeout: 30000, windowsHide: true });
    if (command.error) throw command.error;
    if (command.status !== 0) throw new Error("Managed git " + args[0] + " failed: " + command.stderr);
    return command.stdout.trim();
  };
  const version = run("--version");
  if (!version.startsWith("git version " + distribution.version)) throw new Error("Wrong managed Git version");
  run("init", "-b", "main");
  const file = "文档 with spaces.txt";
  const contents = "native\r\nroundtrip\n";
  writeFileSync(join(cwd, file), contents);
  run("add", "--", file);
  run("commit", "-m", "initial");
  const checkout = join(temporary, "验证 worktree");
  run("worktree", "add", "--detach", checkout, "HEAD");
  if (readFileSync(join(checkout, file), "utf8") !== contents) throw new Error("Worktree contents changed");
  run("worktree", "remove", checkout);
  run("fsck", "--no-progress");
  console.log("Managed Git verified without system Git", distribution.platform, version);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
