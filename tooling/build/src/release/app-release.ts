import { createHash } from "node:crypto";
import { ReleaseCandidateError, candidateBranch } from "./candidate.ts";
import { runGit } from "./candidate-git.ts";
import { verifyReleaseProduct } from "./candidate-cli.ts";

export const appReleaseProduct = "app";
export const appReleaseTargetBranch = "main";

const commitPattern = /^[0-9a-f]{40}$/;
const versionPattern = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;

export interface AppReleaseDecision {
  readonly deliver: boolean;
  readonly commit?: string;
  readonly reason: string;
}

export interface AppReleaseSource {
  readonly version: string;
  readonly notes: string;
}

export interface AppDraftAsset {
  readonly id: number;
  readonly name: string;
  readonly size: number;
  readonly digest?: string;
  readonly state: string;
}

export interface AppDraftRelease {
  readonly id: number;
  readonly tag: string;
  readonly draft: boolean;
  readonly targetCommitish: string;
  readonly url: string;
  readonly assets: readonly AppDraftAsset[];
}

export interface AppDraftGateway {
  findRelease(tag: string): Promise<AppDraftRelease | undefined>;
  tagCommit(tag: string): Promise<string | undefined>;
  createDraft(input: {
    readonly tag: string;
    readonly commit: string;
    readonly name: string;
    readonly body: string;
  }): Promise<AppDraftRelease>;
  refreshRelease(releaseId: number): Promise<AppDraftRelease>;
  updateBody(releaseId: number, body: string): Promise<void>;
  uploadAsset(releaseId: number, name: string, content: Uint8Array): Promise<void>;
  downloadAsset(assetId: number): Promise<Uint8Array>;
}

export interface AppDraftDeliveryInput {
  readonly version: string;
  readonly commit: string;
  readonly assetName: string;
  readonly content: Uint8Array;
  readonly updates?: readonly { assetName: string; content: Uint8Array }[];
  readonly body: string;
}

export type AppDraftDeliveryStatus = "created" | "completed" | "reused";

export interface AppDraftDeliveryResult {
  readonly status: AppDraftDeliveryStatus;
  readonly releaseUrl: string;
  readonly assetName: string;
  readonly sha256: string;
}

export interface AppDraftMaterial {
  readonly version: string;
  readonly commit: string;
  readonly assetName: string;
  readonly sha256: string;
  readonly runUrl: string;
  readonly dmg: string;
  readonly updates?: Record<string, string>;
}

export function normalizeCommit(value: string | null | undefined): string | undefined {
  const commit = value?.trim().toLowerCase();
  return commit && commitPattern.test(commit) ? commit : undefined;
}

export function isReleaseVersion(value: string): boolean {
  return versionPattern.test(value);
}

export function appReleaseTag(version: string): string {
  return `v${version}`;
}

export function sha256Hex(content: Uint8Array): string {
  return createHash("sha256").update(content).digest("hex");
}

export function decideAppReleaseDelivery(input: {
  readonly eventName: string | undefined;
  readonly action?: string | undefined;
  readonly merged?: boolean | undefined;
  readonly headRef?: string | undefined;
  readonly baseRef?: string | undefined;
  readonly headRepository?: string | undefined;
  readonly repository?: string | undefined;
  readonly mergeCommitSha?: string | null | undefined;
  readonly inputCommit?: string | null | undefined;
  readonly targetBranch?: string | undefined;
}): AppReleaseDecision {
  const targetBranch = input.targetBranch ?? appReleaseTargetBranch;
  if (input.eventName === "workflow_dispatch") {
    const commit = normalizeCommit(input.inputCommit);
    if (!commit) {
      throw new ReleaseCandidateError("invalid_commit", "手动交付需要已合入 main 的 40 位 App Release 合并提交 SHA");
    }
    return { deliver: true, commit, reason: "手动对原提交重新交付" };
  }
  if (input.eventName !== "pull_request") return { deliver: false, reason: "不是 Pull Request 事件" };
  if (input.action !== "closed") return { deliver: false, reason: "Pull Request 尚未关闭" };
  if (input.merged !== true) return { deliver: false, reason: "Pull Request 未合并" };
  if (input.headRef !== candidateBranch(appReleaseProduct)) return { deliver: false, reason: "不是 App 发布候选" };
  if (input.baseRef !== targetBranch) return { deliver: false, reason: `目标分支不是 ${targetBranch}` };
  if (input.repository && input.repository !== input.headRepository) {
    return { deliver: false, reason: "App 发布候选不来自本仓库" };
  }
  const commit = normalizeCommit(input.mergeCommitSha);
  if (!commit) {
    throw new ReleaseCandidateError("invalid_commit", "App 发布候选合并后缺少合并提交 SHA");
  }
  return { deliver: true, commit, reason: "App 发布候选已合入 main" };
}

export interface RetainedMaterialSource {
  readonly restore: boolean;
  readonly runId?: string;
  readonly reason: "manual_run" | "rerun" | "fresh_run";
}

const runIdPattern = /^[1-9]\d*$/;

export function resolveRetainedMaterialSource(input: {
  readonly eventName: string | undefined;
  readonly materialRunId: string | undefined;
  readonly runAttempt: string | number | undefined;
  readonly runId: string | undefined;
}): RetainedMaterialSource {
  const materialRunId = input.materialRunId?.trim();
  if (input.eventName === "workflow_dispatch" && materialRunId) {
    if (!runIdPattern.test(materialRunId)) {
      throw new ReleaseCandidateError("invalid_run_id", `material-run-id 必须是工作流运行 ID：${materialRunId}`, { runId: materialRunId });
    }
    return { restore: true, runId: materialRunId, reason: "manual_run" };
  }
  const attempt = typeof input.runAttempt === "number" ? input.runAttempt : Number(input.runAttempt ?? "1");
  if (!Number.isSafeInteger(attempt) || attempt < 1) {
    throw new ReleaseCandidateError("invalid_run_attempt", `无法解析工作流运行次数：${input.runAttempt ?? ""}`);
  }
  if (attempt > 1) {
    if (!input.runId || !runIdPattern.test(input.runId)) {
      throw new ReleaseCandidateError("invalid_run_id", `缺少当前工作流运行 ID：${input.runId ?? ""}`);
    }
    return { restore: true, runId: input.runId, reason: "rerun" };
  }
  return { restore: false, reason: "fresh_run" };
}

export function renderAppDraftBody(input: {
  readonly version: string;
  readonly commit: string;
  readonly notes: string;
  readonly assetName: string;
  readonly sha256: string;
  readonly runUrl: string;
}): string {
  return [
    "**macOS · Apple Silicon**  ·  English / 简体中文",
    "",
    "Open the signed, Apple-notarized DMG and drag Sdable into Applications. Install 0.2.3 manually if you have an older version. From 0.2.3, use Settings → About for future updates.",
    "",
    "打开已签名并通过 Apple 公证的 DMG，将 Sdable 拖入「应用程序」。旧版本用户需手动安装 0.2.3，之后可在「设置 → 关于」中更新。",
    "",
    `- Version · 版本  \`${input.version}\``,
    `- Source · 源码  \`${input.commit}\``,
    `- Installer · 安装包  \`${input.assetName}\``,
    `- SHA-256  \`${input.sha256}\``,
    `- Build · 构建记录  ${input.runUrl}`,
    "",
    input.notes.trim(),
    "",
  ].join("\n");
}

export function inspectAppReleaseSource(input: {
  readonly root: string;
  readonly commit: string;
  readonly containedIn?: string | undefined;
}): AppReleaseSource {
  const head = runGit(input.root, ["rev-parse", "HEAD"]).stdout.trim();
  if (head !== input.commit) {
    throw new ReleaseCandidateError("source_mismatch", `当前检出 ${head} 与交付提交 ${input.commit} 不一致`, {
      head,
      commit: input.commit,
    });
  }
  if (input.containedIn) {
    const contained = runGit(input.root, ["merge-base", "--is-ancestor", input.commit, input.containedIn], { allowFailure: true });
    if (contained.status !== 0) {
      throw new ReleaseCandidateError("commit_not_on_target", `${input.commit} 不在 ${input.containedIn} 上`, {
        commit: input.commit,
        target: input.containedIn,
      });
    }
  }
  const verification = verifyReleaseProduct(input.root, appReleaseProduct);
  if (!verification.ok || !verification.version || !verification.changelogSection) {
    throw new ReleaseCandidateError("release_source_invalid", `App 发布材料不完整：${verification.failures.join("；") || "缺少版本或定稿说明"}`, {
      failures: verification.failures,
    });
  }
  return { version: verification.version, notes: verification.changelogSection };
}

export function renderDeliveryMaterial(material: AppDraftMaterial): string {
  return `${JSON.stringify(material, null, 2)}\n`;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

export function parseDeliveryMaterial(value: unknown): AppDraftMaterial {
  if (!isRecord(value)) {
    throw new ReleaseCandidateError("invalid_material", "构建材料不是对象");
  }
  const version = typeof value.version === "string" ? value.version : undefined;
  const commit = normalizeCommit(typeof value.commit === "string" ? value.commit : undefined);
  const assetName = typeof value.assetName === "string" ? value.assetName : undefined;
  const sha256 = typeof value.sha256 === "string" ? value.sha256 : undefined;
  const runUrl = typeof value.runUrl === "string" ? value.runUrl : undefined;
  const dmg = typeof value.dmg === "string" ? value.dmg : undefined;
  if (!version || !isReleaseVersion(version)) {
    throw new ReleaseCandidateError("invalid_material", "构建材料缺少有效版本");
  }
  if (!commit) throw new ReleaseCandidateError("invalid_material", "构建材料缺少有效合并提交");
  if (!assetName || !assetName.endsWith(".dmg")) {
    throw new ReleaseCandidateError("invalid_material", "构建材料缺少 DMG 附件名");
  }
  if (!sha256 || !/^[0-9a-f]{64}$/.test(sha256)) {
    throw new ReleaseCandidateError("invalid_material", "构建材料缺少有效 SHA-256");
  }
  if (!runUrl?.trim()) {
    throw new ReleaseCandidateError("invalid_material", "构建材料缺少构建记录");
  }
  if (!dmg?.trim()) {
    throw new ReleaseCandidateError("invalid_material", "构建材料缺少 DMG 路径");
  }
  if (value.updates !== undefined) {
    if (!isRecord(value.updates) || Object.values(value.updates).some(hash => typeof hash !== "string" || !/^[0-9a-f]{64}$/.test(hash))) {
      throw new ReleaseCandidateError("invalid_material", "Invalid updater digests");
    }
    return { version, commit, assetName, sha256, runUrl, dmg, updates: value.updates as Record<string, string> };
  }
  return { version, commit, assetName, sha256, runUrl, dmg };
}

function conflict(kind: string, message: string, data: Readonly<Record<string, unknown>>): ReleaseCandidateError {
  return new ReleaseCandidateError("release_conflict", message, { kind, ...data });
}

function assetMatches(asset: AppDraftAsset, expected: string): boolean {
  if (asset.state !== "uploaded") return false;
  if (asset.digest) {
    const [algorithm, digest] = asset.digest.split(":");
    return algorithm === "sha256" && digest?.toLowerCase() === expected;
  }
  return true;
}

async function verifyRemoteAsset(
  gateway: AppDraftGateway,
  asset: AppDraftAsset,
  input: AppDraftDeliveryInput,
  expected: string,
): Promise<void> {
  if (asset.state !== "uploaded") {
    throw conflict("asset_state", `远端附件 ${asset.name} 状态为 ${asset.state}，无法确认完整上传`, {
      asset: asset.name,
      state: asset.state,
    });
  }
  if (asset.size !== input.content.byteLength) {
    throw conflict("asset_size", `远端附件 ${asset.name} 大小与本次验证材料不一致`, {
      asset: asset.name,
      remote: asset.size,
      material: input.content.byteLength,
    });
  }
  if (!assetMatches(asset, expected)) {
    throw conflict("asset_digest", `远端附件 ${asset.name} 摘要与本次验证材料不一致`, {
      asset: asset.name,
      remote: asset.digest,
      material: expected,
    });
  }
  const downloaded = await gateway.downloadAsset(asset.id);
  if (downloaded.byteLength !== input.content.byteLength || sha256Hex(downloaded) !== expected) {
    throw conflict("asset_bytes", `远端附件 ${asset.name} 下载字节与本次验证材料不一致`, {
      asset: asset.name,
      material: expected,
    });
  }
}

const uploadAttempts = 2;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

async function refreshAfterUpload(
  gateway: AppDraftGateway,
  release: AppDraftRelease,
  primary: unknown,
): Promise<AppDraftRelease> {
  try {
    return await gateway.refreshRelease(release.id);
  } catch (refreshError) {
    throw new ReleaseCandidateError("upload_failed", `上传后无法回读远端 Release：${release.url}`, {
      release: release.url,
      refresh: errorMessage(refreshError),
    }, { cause: primary });
  }
}

async function uploadAndVerify(
  gateway: AppDraftGateway,
  release: AppDraftRelease,
  input: AppDraftDeliveryInput,
  expected: string,
): Promise<void> {
  let primary: unknown;
  for (let attempt = 0; attempt < uploadAttempts; attempt++) {
    let uploadFailed = false;
    try {
      await gateway.uploadAsset(release.id, input.assetName, input.content);
    } catch (error) {
      uploadFailed = true;
      primary ??= error;
    }
    const refreshed = await refreshAfterUpload(gateway, release, primary);
    const asset = refreshed.assets.find(item => item.name === input.assetName);
    if (asset) {
      await verifyRemoteAsset(gateway, asset, input, expected);
      return;
    }
    if (!uploadFailed) {
      throw new ReleaseCandidateError("upload_unconfirmed", `上传后回读不到附件 ${input.assetName}`, {
        asset: input.assetName,
        release: release.url,
      });
    }
  }
  throw new ReleaseCandidateError("upload_failed", `上传 ${input.assetName} 失败且远端没有该附件`, {
    asset: input.assetName,
    release: release.url,
    attempts: uploadAttempts,
  }, primary === undefined ? undefined : { cause: primary });
}

export async function deliverAppDraft(
  input: AppDraftDeliveryInput,
  gateway: AppDraftGateway,
): Promise<AppDraftDeliveryResult> {
  const tag = appReleaseTag(input.version);
  const expected = sha256Hex(input.content);
  const tagged = await gateway.tagCommit(tag);
  if (tagged && tagged.toLowerCase() !== input.commit) {
    throw conflict("tag_target", `标签 ${tag} 指向 ${tagged}，不是合并提交 ${input.commit}`, {
      tag,
      tagged,
      commit: input.commit,
    });
  }
  const existing = await gateway.findRelease(tag);
  let release: AppDraftRelease;
  let status: AppDraftDeliveryStatus;
  if (!existing) {
    release = await gateway.createDraft({
      tag,
      commit: input.commit,
      name: `Sdable ${input.version}`,
      body: input.body,
    });
    status = "created";
  } else {
    if (!existing.draft) {
      throw conflict("published_release", `版本 ${tag} 的 Release 已公开，不能覆盖或改回草稿`, {
        tag,
        release: existing.url,
      });
    }
    if (existing.targetCommitish.toLowerCase() !== input.commit) {
      throw conflict("target_commit", `版本 ${tag} 的草稿目标为 ${existing.targetCommitish}，不是合并提交 ${input.commit}`, {
        tag,
        remote: existing.targetCommitish,
        commit: input.commit,
      });
    }
    release = existing;
    status = "reused";
  }
  const batch = [input, ...(input.updates ?? []).map(update => ({ ...input, ...update }))];
  // Check all existing attachments before filling gaps on a retry.
  for (const item of batch) {
    const asset = release.assets.find(asset => asset.name === item.assetName);
    if (asset) await verifyRemoteAsset(gateway, asset, item, sha256Hex(item.content));
  }
  for (const item of batch) {
    if (release.assets.some(asset => asset.name === item.assetName)) continue;
    await uploadAndVerify(gateway, release, item, sha256Hex(item.content));
    if (status === "reused") status = "completed";
  }
  if (existing) {
    await gateway.updateBody(release.id, input.body);
  }
  return { status, releaseUrl: release.url, assetName: input.assetName, sha256: expected };
}
