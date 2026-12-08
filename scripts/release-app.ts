import { appendFileSync } from "node:fs";
import { ReleaseCandidateError } from "../tooling/build/src/release/candidate.ts";
import { repositoryRoot } from "../tooling/build/src/release/framework.ts";

const [command] = process.argv.slice(2);

try {
  if (command === "failure") {
    const stage = process.env.SDABLE_FAILED_STAGE?.trim() || "构建准备";
    const commit = process.env.SDABLE_DELIVERY_COMMIT?.trim();
    const runId = process.env.SDABLE_RUN_ID?.trim();
    const file = process.env.GITHUB_STEP_SUMMARY;
    if (file) {
      appendFileSync(file, [
        "",
        "## App 安装包草稿未交付",
        "",
        `- 失败阶段：${stage}`,
        `- 已停止上传。修复运行条件后可对原提交重新运行本工作流${commit ? `：\`${commit}\`` : ""}。`,
        `- 若原运行留有构建材料，可在 workflow_dispatch 中填写相同 commit 与原运行 ID（material-run-id${runId ? `=${runId}` : ""}），复用已验证字节而不重新构建。`,
        "",
      ].join("\n"));
    }
  } else {
    const { runAppReleaseCommand } = await import("../tooling/build/src/release/app-release-cli.ts");
    await runAppReleaseCommand(process.argv.slice(2), repositoryRoot);
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  if (error instanceof ReleaseCandidateError) console.error(JSON.stringify({ code: error.code, data: error.data }));
  process.exitCode = 1;
}
