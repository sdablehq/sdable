import type { ReleaseBaseline, CandidateAction } from "./candidate.ts";

export interface CandidateVerification {
  readonly ok: boolean;
  readonly failures: readonly string[];
}

export function renderCandidateBody(input: {
  readonly product: string;
  readonly repository: { readonly owner: string; readonly repo: string };
  readonly baseline: ReleaseBaseline;
  readonly targetSha: string;
  readonly targetBranch: string;
  readonly version?: string;
  readonly action: CandidateAction;
  readonly reason: string;
  readonly pendingCommits: readonly string[];
  readonly refreshedCommits: readonly string[];
  readonly changelogSection?: string;
  readonly verification: CandidateVerification;
  readonly manualPaths: readonly string[];
}): string {
  const compareBase = input.baseline.tag ?? input.baseline.sha ?? input.targetSha;
  const compare = `https://github.com/${input.repository.owner}/${input.repository.repo}/compare/${compareBase}...${input.targetSha}`;
  const lines = [
    "## 发布候选",
    "",
    `- 产品：\`${input.product}\``,
    `- 基线：${input.baseline.label}`,
    `- 目标：\`${input.targetBranch}\` @ \`${input.targetSha}\``,
    `- 全仓比较：${compare}`,
    ...(input.version ? [`- 候选版本：\`${input.version}\``] : []),
    `- 处理：${input.reason}`,
    `- 版本一致性：${input.verification.ok ? "通过" : "未通过"}`,
    ...(input.verification.ok ? [] : ["", "### 校验失败", "", ...input.verification.failures.map(item => `- ${item}`)]),
    "",
    `## 交付说明（CHANGELOG${input.version ? ` \`${input.version}\`` : ""}）`,
    "",
    input.changelogSection ?? "_候选 CHANGELOG 尚无对应版本段落；请在候选分支补充版本与说明后重新请求。_",
    "",
    "## 待审提交（基线至目标）",
    "",
    ...(input.pendingCommits.length ? input.pendingCommits.map(subject => `- ${subject}`) : ["- 没有新增提交"]),
    "",
  ];
  if (input.refreshedCommits.length) {
    lines.push("## 上次自动刷新后新增", "", ...input.refreshedCommits.map(subject => `- ${subject}`), "");
  }
  if (input.manualPaths.length) {
    lines.push("## 保留的人工修订", "", ...input.manualPaths.map(path => `- \`${path}\``), "");
  }
  lines.push("---", `Sdable-Release-Candidate: ${input.product}`, "");
  return lines.join("\n");
}

export function candidateTitle(product: string, version: string | undefined): string {
  return version ? `chore(release): ${product} ${version}` : `chore(release): ${product}`;
}
