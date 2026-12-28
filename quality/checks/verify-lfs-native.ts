import { inspectMacOSDeployment } from "../../tooling/build/src/macos-deployment.ts";
import { readGitDistribution } from "../../tooling/build/src/git-runtime.ts";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { createHash } from "node:crypto";
import { createServer } from "node:net";
import {
  existsSync,
  renameSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  readFileSync,
  writeFileSync,
  rmSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import assert from "node:assert/strict";
import { session, evaluate, invoke, waitPreparation, reloadNativeDocument, safeError } from "./native-webdriver.ts";

import { isolateCodexAuthentication } from "./native-facts-material.ts";
import { syntheticImage, verifyAttachment } from "./lfs-native-attachment.ts";

const live = process.env.SDABLE_LFS_LIVE_CODEX === "1";
const app = resolve("target/debug/bundle/macos/Sdable LFS Test.app/Contents");
const info = (key: string) =>
  execFileSync("/usr/bin/plutil", ["-extract", key, "raw", "-o", "-", join(app, "Info.plist")], {
    encoding: "utf8",
  }).trim();
const identifier = info("CFBundleIdentifier");
assert.match(identifier, /^com\.sdable\.desktop\.lfstest\.[a-f0-9]{32}$/);
const executable = join(app, "MacOS", info("CFBundleExecutable"));
const gitRoot = join(app, "Resources/git");
inspectMacOSDeployment(app, readGitDistribution(resolve(".")));
const temp = realpathSync(mkdtempSync(join(tmpdir(), "sdable-native-lfs-")));
// Codex refuses to install its helper executables under TMPDIR.
const profile = live ? mkdtempSync(join(homedir(), "Library/Caches/sdable-lfs-profile-")) : undefined;
const home = join(temp, "home");
const source = join(temp, "LFSFixture");
const remote = join(temp, "remote.git");
const env = {
  HOME: home,
  CFFIXED_USER_HOME: home,
  PATH: "/usr/bin:/bin",
  TMPDIR: temp,
  USER: process.env.USER,
  LOGNAME: process.env.LOGNAME,
  LANG: "en_US.UTF-8",
  SHELL: "/bin/zsh",
};
const git = (...args: string[]) =>
  execFileSync(join(gitRoot, "bin/git"), args, {
    cwd: source,
    encoding: "utf8",
    env: {
      ...env,
      PATH: join(gitRoot, "bin") + ":" + join(gitRoot, "libexec/git-core") + ":" + env.PATH,
      GIT_EXEC_PATH: join(gitRoot, "libexec/git-core"),
      GIT_TEMPLATE_DIR: join(gitRoot, "share/git-core/templates"),
      GIT_CONFIG_NOSYSTEM: "1",
      GIT_CONFIG_GLOBAL: "/dev/null",
    },
  }).trim();
// Optional read-only exercise of the installed desktop credential path.
const github = process.env.SDABLE_LFS_TEST_GITHUB_REPO;
const offline = process.env.SDABLE_LFS_LOCAL_RECOVERY === "1";
const interrupt = process.env.SDABLE_LFS_INTERRUPT === "1";
assert.ok(!interrupt || (!live && !github && !offline), "Interruption uses a local fixture only");
assert.ok(!offline || (!live && !github), "Recovery uses an isolated local remote");
if (github) {
  assert.match(github, /^[a-zA-Z0-9_-]+\/[a-zA-Z0-9_-]+$/);
  assert.ok(!live, "Run the read-only GitHub test separately from model verification");
}
const body = github ? Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAbUlEQVR4nO3PwQkAUQhDQftv2q3hH9wQGHhnzczOnHZ7/YfyCwDKyy8AKC+/AKC8/AKA8vILAMrLLwAoL78AoLz8AoDy8gsAyssvACjv/sHxh905DQAAAAAAAAAAAAAAAAAAAAAAAAAAAADguQ/7Be0ehXGAqQAAAABJRU5ErkJggg==", "base64")
  : live ? syntheticImage : Buffer.alloc(1024 * 1024 + 23, 61);
const oid = createHash("sha256").update(body).digest("hex");
const pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:" + oid + "\nsize " + body.length + "\n";
const object = join("lfs/objects", oid.slice(0, 2), oid.slice(2, 4), oid);
const local = join(source, ".git", object);
const file = join(source, "example.bin");
const config = join(source, ".git/config");
const globalConfig = join(home, ".gitconfig");
async function run() {
  mkdirSync(source);
  mkdirSync(home, { mode: 0o700 });
  writeFileSync(
    globalConfig,
    '[filter "lfs"]\n clean = git-lfs clean -- %f\n smudge = git-lfs smudge -- %f\n process = git-lfs filter-process\n required = true\n',
  );
  const auth = profile ? isolateCodexAuthentication(profile) : undefined;
  const globalBefore = readFileSync(globalConfig);
  git("init", "-q", "-b", "main");
  git("init", "-q", "--bare", "-b", "main", remote);
  git("remote", "add", "origin", github ? "https://github.com/" + github + ".git" : "file://" + remote);
  mkdirSync(dirname(join(remote, object)), { recursive: true });
  if (!offline) writeFileSync(join(remote, object), body);
  writeFileSync(file, pointer);
  writeFileSync(join(source, ".gitattributes"), "*.bin filter=lfs diff=lfs merge=lfs -text\n");
  git("add", ".");
  git("-c", "user.email=fixture@invalid", "-c", "user.name=Fixture", "commit", "-qm", "pointer");
  const before = readFileSync(config);
  const head = git("rev-parse", "HEAD");
  let project: { id: string; managementPath: string } | undefined;
  const phases = interrupt ? ["download", "resume", "receipt"] : ["download", "receipt"];
  for (const phase of phases) {
    const restart = phase !== "download";
    let crash = false;
    const listener = createServer().listen(0, "127.0.0.1");
    await once(listener, "listening");
    const addr = listener.address();
    assert.ok(addr && typeof addr !== "string");
    listener.close();
    await once(listener, "close");
    const endpoint = "http://127.0.0.1:" + addr.port;
    const child = spawn(executable, [], {
      cwd: temp,
      env: {
        ...env,
        ...(auth && !restart
          ? {
              CODEX_HOME: auth.directory,
              PATH: [dirname(process.env.SDABLE_CODEX_EXECUTABLE!), dirname(process.execPath), env.PATH].join(":"),
            }
          : {}),
        TAURI_WEBDRIVER_PORT: String(addr.port),
      },
      stdio: ["ignore", "ignore", "pipe"],
    });
    let log = "";
    child.stderr.on("data", (chunk) => {
      log = (log + chunk.toString()).slice(-1200);
    });
    let id = "";
    const read = <T>(script: string, args: unknown[] = []) => evaluate<T>(endpoint, id, script, args);
    try {
      for (let i = 0; i < 150 && !id; i++) {
        assert.equal(child.exitCode, null);
        try {
          id = await session(endpoint);
        } catch {
          await pause(200);
        }
      }
      assert.ok(id, "WebDriver unavailable");
      // A new WebDriver session can still point at the initial blank document.
      for (let n = 0; n < 150; n++) {
        if (await read<boolean>("return !!window.__TAURI__?.app && !!window.__TAURI__?.path").catch(() => false)) break;
        await pause(200);
      }
      const identity = await read<string[]>(
        "return [await window.__TAURI__.app.getIdentifier(),await window.__TAURI__.path.appDataDir()]",
      );
      assert.equal(identity[0], identifier);
      assert.ok(identity[1]?.replace(/\/$/, "").endsWith("/" + identifier));
      await waitPreparation(endpoint, id);
      if (!restart) {
        const empty = join(temp, "NoManagedFiles");
        mkdirSync(empty);
        const first = await invoke<{ id: string }>(endpoint, id, "register_project", {
          sourcePath: empty,
          consentConfirmed: true,
        });
        await waitPreparation(endpoint, id, "get_project_preparation", { projectId: first.id });
        assert.ok(!existsSync(join(empty, ".git/lfs")));
        assert.deepEqual(readFileSync(globalConfig), globalBefore);
        await invoke(endpoint, id, "unregister_project", { projectId: first.id }, 120000);
        console.log("Empty project with global LFS settings opened without a local object store");
        project = await invoke<{ id: string; managementPath: string }>(endpoint, id, "register_project", {
          sourcePath: source,
          consentConfirmed: true,
        });
      }
      assert.ok(project);
      if (!restart) await waitPreparation(endpoint, id, "get_project_preparation", { projectId: project.id });
      await read("localStorage.setItem('sdable.locale','zh-CN');return true");
      await reloadNativeDocument(endpoint, id);
      const click = async (names: string[], selector = "button,[role=button],[role=tab]") => {
        for (let i = 0; i < 65; i++) {
          if (
            await read<boolean>(
              `
          const [names, selector] = arguments;
          const element = [...document.querySelectorAll(selector)].find(b=>b.getClientRects().length && !b.disabled &&
            [b.innerText?.trim(), b.title, b.getAttribute("aria-label")].some(n=>names.includes(n)));
          if(!element)return false;
          element.click(); return true`,
              [names, selector],
            )
          )
            return;
          await pause(160);
        }
        throw Error("Missing " + names);
      };
      if (!(await read<boolean>("return !!document.querySelector('.chat-change-group--project')")))
        await click(["LFSFixture"]);
      // Project preparation is lazy on restart. Opening the project requests it.
      if (restart) await waitPreparation(endpoint, id, "get_project_preparation", { projectId: project.id });
      await click(["设置", "项目设置"]);
      await click(["存储与资源"]);
      const confirm = ".project-resources__confirm button";
      const expectText = async (text: string) => {
        for (let n = 0; n < 130; n++) {
          if (await read<boolean>("return document.body.innerText.includes(arguments[0])", [text])) return;
          await pause(150);
        }
        throw Error("Missing text " + text);
      };
      if (!restart) {
        await click(["下载缺少的文件"]);
        await click(["取消"], confirm);
        assert.ok(!existsSync(local));
        assert.equal(readFileSync(file, "utf8"), pointer);
        console.log("Registration and cancellation left the placeholder unchanged");
        await click(["下载缺少的文件"]);
        await click(["确认"], confirm);
        if (offline) {
          await expectText("远端权限");
          assert.equal(readFileSync(file, "utf8"), pointer);
          assert.ok(!existsSync(local));
          // The user supplies an exact local worktree copy after the remote fails.
          writeFileSync(file, body);
          await click(["重新检查"], ".project-resources button");
          await click(["从工作区保存"]);
          await expectText("选入上传清单");
          assert.ok(readFileSync(local).equals(body));
          assert.ok(readFileSync(file).equals(body));
          assert.equal(git("rev-parse", "HEAD"), head);
          assert.deepEqual(readFileSync(config), before);
          assert.ok(!existsSync(join(remote, object)));
          console.log("Missing remote content recovered from a local copy without upload");
          return;
        }
        if (github) {
          for (let n = 0; n < 300 && !existsSync(local); n++) {
            if (await read<boolean>("return document.body.innerText.includes('远端权限')")) {
              assert.equal(readFileSync(file, "utf8"), pointer);
              assert.deepEqual(readFileSync(config), before);
              assert.equal(git("rev-parse", "HEAD"), head);
              throw Error("Desktop download blocked. Retry or local copy offered, original pointer and HEAD intact.");
            }
            await pause(200);
          }
        }
        if (interrupt) {
          await expectText("填充到工作区");
          assert.ok(readFileSync(local).equals(body));
          assert.equal(readFileSync(file, "utf8"), pointer);
          crash = true;
          continue;
        }
      }
      if (phase !== "receipt") {
        if (phase === "resume") {
          // Remove the remote object so another download cannot mask loss of the local copy.
          renameSync(join(remote, object), join(temp, "first-version"));
        }
        await click(["填充到工作区"]);
        assert.ok(readFileSync(local).equals(body));
        assert.equal(readFileSync(file, "utf8"), pointer);
        writeFileSync(file, "uncommitted");
        await click(["确认"], confirm);
        await expectText("已编辑或删除的文件不会被替换");
        assert.equal(readFileSync(file, "utf8"), "uncommitted");
        writeFileSync(file, pointer);
        await click(["重新检查"], ".project-resources button");
        await click(["填充到工作区"]);
        await click(["确认"], confirm);
        for (let n = 0; n < 100 && readFileSync(file).length !== body.length; n++) await pause(150);
        assert.ok(readFileSync(file).equals(body));
        assert.equal(git("rev-parse", "HEAD"), head);
        if (!github) assert.equal(git("ls-remote", "origin"), "");
        assert.deepEqual(readFileSync(config), before);
        assert.deepEqual(readFileSync(globalConfig), globalBefore);
        if (github) {
          console.log("Desktop HTTPS download and fill verified against the fixture. No upload or ref operation.");
          return;
        }
        console.log("Verified download, edit protection and fill retry, HEAD, remote refs and configuration");
        if (auth) {
          await verifyAttachment(endpoint, id, identity[1]!, project.id, readFileSync(file), source);
          assert.ok(readFileSync(file).equals(body));
          assert.equal(git("rev-parse", "HEAD"), head);
          auth.cleanup();
        }
        // The remote must need new bytes. An existing object could hide a no-op upload.
        if (!interrupt) renameSync(join(remote, object), join(temp, "first-version"));
        await click(["上传文件内容"]);
        await click(["确认"], confirm);
        await expectText("文件内容已上传，Git 提交尚未由此操作推送");
        assert.ok(readFileSync(join(remote, object)).equals(body));
        assert.equal(git("ls-remote", "origin"), "");
        console.log("Explicit upload restored remote bytes without publishing a branch");
        crash = interrupt;
        continue;
      }
      await expectText("上次上传已确认，未推送提交");
      assert.ok(readFileSync(local).equals(body));
      assert.ok(readFileSync(file).equals(body));
      console.log("A fresh application process recovered the upload receipt");
      const sentinel = join(project.managementPath, "foreign-fixture.txt");
      if (interrupt) {
        // Only plant the sentinel in this isolated app's synthetic management directory.
        assert.ok(realpathSync(project.managementPath).startsWith(realpathSync(identity[1]!) + "/"));
        writeFileSync(sentinel, "preserve", { flag: "wx" });
      }
      const unregister = () => invoke<{ id: string }>(
        endpoint, id, "unregister_project", { projectId: project!.id }, 120000,
      );
      if (interrupt) await assert.rejects(unregister());
      else assert.equal((await unregister()).id, project.id);
      type Removal = { status: string; phase: string; requestId: string; error?: unknown };
      const removalArgs = { projectId: project.id };
      const removal = () => invoke<Removal>(endpoint, id, "get_project_preparation", removalArgs);
      let receipt = await removal();
      if (interrupt) {
        assert.equal(receipt?.status, "blocked");
        assert.equal(receipt.phase, "Remove");
        assert.equal(readFileSync(sentinel, "utf8"), "preserve");
        assert.ok(readFileSync(file).equals(body));
        assert.ok(readFileSync(local).equals(body));
        renameSync(sentinel, join(temp, "preserved"));
        console.log("Removal refused unknown content and kept source bytes. Resuming the original receipt.");
        const original = receipt.requestId;
        receipt = await invoke<Removal>(endpoint, id, "retry_project_preparation", removalArgs);
        for (let n = 0; n < 240 && receipt?.status === "preparing"; n++) {
          await pause(250);
          receipt = await removal();
        }
        assert.equal(receipt?.requestId, original);
      }
      assert.equal(receipt?.status, "removed", JSON.stringify(safeError(receipt?.error)));
      assert.ok(readFileSync(file).equals(body));
      assert.ok(readFileSync(local).equals(body));
      assert.equal(git("rev-parse", "HEAD"), head);
      assert.deepEqual(readFileSync(config), before);
      const again = await invoke<{ id: string }>(endpoint, id, "register_project", {
        sourcePath: source,
        consentConfirmed: true,
      });
      await waitPreparation(endpoint, id, "get_project_preparation", { projectId: again.id });
      assert.ok(readFileSync(file).equals(body));
      assert.ok(readFileSync(local).equals(body));
      await invoke(endpoint, id, "unregister_project", { projectId: again.id }, 120000);
      console.log("Project removal and re-registration preserved local content and history");
    } catch (error) {
      if (id && !live && !github)
        console.error(
          await read(
            "return [document.body.innerText.slice(0,1100),[...document.querySelectorAll('button,[role=button],[role=tab]')].map(b=>b.getAttribute('aria-label')||b.title||b.innerText).slice(0,40)]",
          ).catch(() => null),
        );
      else if (!live && !github) console.error(log);
      throw error;
    } finally {
      if (child.exitCode === null && child.signalCode === null) {
        const exited = once(child, "exit");
        child.kill(crash ? "SIGKILL" : "SIGTERM");
        await exited;
        if (crash) {
          assert.equal(child.signalCode, "SIGKILL");
          console.log("Terminated only the isolated fixture after", phase === "download" ? "download" : "upload");
        }
      }
    }
  }
}
try {
  await run();
} finally {
  const cleanup = { recursive: true, force: true, maxRetries: 10, retryDelay: 150 };
  try {
    if (profile) rmSync(profile, cleanup);
  } finally {
    rmSync(temp, cleanup);
  }
}
