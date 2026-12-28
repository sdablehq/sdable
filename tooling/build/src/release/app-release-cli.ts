import { updateAssets } from "./update-assets.ts";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { ReleaseCandidateError } from "./candidate.ts";
import { repositoryRoot } from "./framework.ts";
import {
  deliverAppDraft,
  decideAppReleaseDelivery,
  inspectAppReleaseSource,
  isReleaseVersion,
  normalizeCommit,
  parseDeliveryMaterial,
  renderAppDraftBody,
  renderDeliveryMaterial,
  resolveRetainedMaterialSource,
  sha256Hex,
  type AppDraftDeliveryResult,
  type AppDraftMaterial,
  type AppReleaseDecision,
} from "./app-release.ts";
import { createGitHubDraftGateway } from "./app-release-github.ts";
import { installerImages, notarizationCredentials, notarizeInstallerImages } from "./notarize-dmg.ts";

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function record(value: unknown): Readonly<Record<string, unknown>> {
  return isRecord(value) ? value : {};
}

function text(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value.trim() : undefined;
}

function commandOptions(args: readonly string[]): Map<string, string> {
  const options = new Map<string, string>();
  for (let index = 0; index < args.length; index += 2) {
    const name = args[index];
    const value = args[index + 1];
    if (!name?.startsWith("--") || value === undefined) {
      throw new ReleaseCandidateError("invalid_arguments", `无法解析参数：${args.join(" ")}`);
    }
    options.set(name.slice(2), value);
  }
  return options;
}

function requiredOption(options: ReadonlyMap<string, string>, name: string): string {
  const value = options.get(name)?.trim();
  if (!value) throw new ReleaseCandidateError("invalid_arguments", `缺少参数 --${name}`);
  return value;
}

function writeSummary(markdown: string, environment: NodeJS.ProcessEnv): void {
  const file = environment.GITHUB_STEP_SUMMARY;
  if (file) appendFileSync(file, markdown);
}

function writeOutputs(values: Readonly<Record<string, string>>, environment: NodeJS.ProcessEnv): void {
  const file = environment.GITHUB_OUTPUT;
  if (!file) return;
  appendFileSync(file, Object.entries(values).map(([name, value]) => `${name}=${value}\n`).join(""));
}

export function detectAppReleaseDelivery(input: {
  readonly environment: NodeJS.ProcessEnv;
  readonly payload: unknown;
}): AppReleaseDecision {
  const payload = record(input.payload);
  const pull = record(payload.pull_request);
  const head = record(pull.head);
  const headRepository = record(head.repo);
  const base = record(pull.base);
  const repository = record(payload.repository);
  const inputs = record(payload.inputs);
  return decideAppReleaseDelivery({
    eventName: input.environment.GITHUB_EVENT_NAME,
    action: text(payload.action),
    merged: pull.merged === true,
    headRef: text(head.ref),
    baseRef: text(base.ref),
    headRepository: text(headRepository.full_name),
    repository: text(repository.full_name),
    mergeCommitSha: text(pull.merge_commit_sha),
    inputCommit: text(input.environment.SDABLE_DELIVERY_COMMIT) ?? text(inputs.commit),
  });
}

function retainedSource(environment: NodeJS.ProcessEnv): void {
  const source = resolveRetainedMaterialSource({
    eventName: environment.GITHUB_EVENT_NAME,
    materialRunId: environment.SDABLE_MATERIAL_RUN_ID,
    runAttempt: environment.GITHUB_RUN_ATTEMPT,
    runId: environment.GITHUB_RUN_ID,
  });
  writeOutputs({
    restore: String(source.restore),
    ...(source.runId ? { runId: source.runId } : {}),
  }, environment);
  console.log(JSON.stringify(source));
}

function detect(environment: NodeJS.ProcessEnv): void {
  const path = environment.GITHUB_EVENT_PATH;
  if (!path) throw new ReleaseCandidateError("missing_event", "缺少 GITHUB_EVENT_PATH");
  const decision = detectAppReleaseDelivery({ environment, payload: JSON.parse(readFileSync(path, "utf8")) });
  writeOutputs({
    deliver: String(decision.deliver),
    ...(decision.commit ? { commit: decision.commit } : {}),
  }, environment);
  writeSummary(`- App 安装包草稿：${decision.reason}${decision.commit ? `（\`${decision.commit}\`）` : ""}\n`, environment);
  console.log(JSON.stringify(decision));
}

function verify(args: readonly string[], root: string): void {
  const options = commandOptions(args);
  const commit = normalizeCommit(requiredOption(options, "commit"));
  if (!commit) throw new ReleaseCandidateError("invalid_commit", "需要 40 位交付提交 SHA");
  const containedIn = options.get("contained-in")?.trim();
  const source = inspectAppReleaseSource({
    root,
    commit,
    ...(containedIn ? { containedIn } : {}),
  });
  process.stdout.write(`${source.version}\n`);
}

function material(args: readonly string[], root: string): void {
  const options = commandOptions(args);
  const version = requiredOption(options, "version");
  if (!isReleaseVersion(version)) throw new ReleaseCandidateError("invalid_version", `无效 App 版本：${version}`);
  const commit = normalizeCommit(requiredOption(options, "commit"));
  if (!commit) throw new ReleaseCandidateError("invalid_commit", "需要 40 位交付提交 SHA");
  const runUrl = requiredOption(options, "run-url");
  const directory = options.get("directory") ?? join(root, "target", "release", "bundle", "dmg");
  const output = resolve(root, options.get("output") ?? join(".runtime", "release", "delivery-material.json"));
  const images = installerImages(directory);
  const [image, ...extra] = images;
  if (!image) {
    throw new ReleaseCandidateError("missing_dmg", `未找到已验证 DMG：${directory}`, { directory });
  }
  if (extra.length) {
    throw new ReleaseCandidateError("ambiguous_dmg", `需要恰好一个已验证 DMG，实际 ${images.length} 个：${directory}`, {
      directory,
      images,
    });
  }
  const local = relative(root, image);
  const dmg = local.split(sep).join("/");
  if (!dmg || isAbsolute(local) || dmg.startsWith("..")) {
    throw new ReleaseCandidateError("unsafe_dmg", `DMG 位于仓库之外：${image}`);
  }
  const content = readFileSync(image);
  const value: AppDraftMaterial = {
    version,
    commit,
    assetName: basename(image),
    sha256: sha256Hex(content),
    runUrl,
    dmg,
    ...(options.get("updates") === "required" ? {
      updates: Object.fromEntries(updateAssets(root, version, commit).map(a => [a.assetName, a.sha256])),
    } : {}),
  };
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, renderDeliveryMaterial(value));
  console.log(JSON.stringify(value));
}

function repositoryFromEnvironment(environment: NodeJS.ProcessEnv): { owner: string; repo: string; token: string } {
  const repository = environment.GITHUB_REPOSITORY?.trim();
  const [owner, repo, ...rest] = repository?.split("/") ?? [];
  if (!owner || !repo || rest.length) {
    throw new ReleaseCandidateError("invalid_repository", "GITHUB_REPOSITORY 必须为 OWNER/REPO");
  }
  const token = environment.GH_TOKEN?.trim() || environment.GITHUB_TOKEN?.trim();
  if (!token) throw new ReleaseCandidateError("missing_token", "需要 GH_TOKEN 或 GITHUB_TOKEN");
  return { owner, repo, token };
}

async function deliver(args: readonly string[], root: string, environment: NodeJS.ProcessEnv): Promise<void> {
  const options = commandOptions(args);
  const materialPath = resolve(root, requiredOption(options, "material"));
  const value = parseDeliveryMaterial(JSON.parse(readFileSync(materialPath, "utf8")));
  const image = resolve(root, value.dmg);
  const within = relative(root, image);
  if (!within || within.startsWith("..")) {
    throw new ReleaseCandidateError("unsafe_dmg", `构建材料中的 DMG 位于仓库之外：${value.dmg}`);
  }
  const content = readFileSync(image);
  if (sha256Hex(content) !== value.sha256) {
    throw new ReleaseCandidateError("material_changed", `DMG 字节与构建材料摘要不一致：${value.dmg}`);
  }
  const source = inspectAppReleaseSource({ root, commit: value.commit });
  if (source.version !== value.version) {
    throw new ReleaseCandidateError("material_changed", `构建材料版本 ${value.version} 与检出提交版本 ${source.version} 不一致`);
  }
  const repository = repositoryFromEnvironment(environment);
  const body = renderAppDraftBody({
    version: value.version,
    commit: value.commit,
    notes: source.notes,
    assetName: value.assetName,
    sha256: value.sha256,
    repository: repository.owner + "/" + repository.repo,
  });
  if (options.get("updates") === "required" && !value.updates) {
    throw new ReleaseCandidateError("invalid_material", "Missing App update material");
  }
  const updates = value.updates ? updateAssets(root, value.version, value.commit, value.updates) : [];
  const result = await deliverAppDraft({
    version: value.version,
    commit: value.commit,
    assetName: value.assetName,
    content,
    body,
    updates,
  }, createGitHubDraftGateway({
    ...repository,
    apiUrl: environment.GITHUB_API_URL,
    uploadUrl: environment.SDABLE_RELEASE_UPLOAD_URL,
  }));
  writeSummary(renderDeliverySummary(result), environment);
  console.log(JSON.stringify(result));
}

export function renderDeliverySummary(result: AppDraftDeliveryResult): string {
  const status = result.status === "created"
    ? "已新建草稿"
    : result.status === "completed"
      ? "已补齐缺失附件"
      : "复用既有草稿与附件";
  return [
    "## App 安装包草稿",
    "",
    `- 附件：\`${result.assetName}\``,
    `- SHA-256：\`${result.sha256}\``,
    `- 草稿：${result.releaseUrl}`,
    `- 结果：${status}`,
    "",
    "工作流已回读并校验远端附件摘要。公开由维护者在 Releases 页面点击 Publish release。",
    "",
  ].join("\n");
}

function notarize(args: readonly string[], root: string, environment: NodeJS.ProcessEnv): void {
  const directory = args[0] ? resolve(root, args[0]) : join(root, "target", "release", "bundle", "dmg");
  const images = notarizeInstallerImages({
    directory,
    credentials: notarizationCredentials(environment),
  });
  console.log(JSON.stringify({ directory, images }));
}

async function validateInputs(root: string, environment: NodeJS.ProcessEnv): Promise<void> {
  const { inspectProductionInputs } = await import("./production-inputs.ts");
  const inspection = await inspectProductionInputs({ repositoryRoot: root, environment });
  if (inspection.missing.length) {
    throw new ReleaseCandidateError("missing_inputs", `Production build inputs are missing: ${inspection.missing.join(", ")}`, {
      missing: inspection.missing,
    });
  }
  console.log("Production configuration and signing inputs validated");
}

export async function runAppReleaseCommand(
  args: readonly string[] = process.argv.slice(2),
  root = repositoryRoot,
  environment: NodeJS.ProcessEnv = process.env,
): Promise<void> {
  const [command = "", ...rest] = args;
  if (command === "detect") {
    if (rest.length) throw new ReleaseCandidateError("invalid_arguments", "detect 不接受参数");
    detect(environment);
    return;
  }
  if (command === "retained-source") {
    if (rest.length) throw new ReleaseCandidateError("invalid_arguments", "retained-source 不接受参数");
    retainedSource(environment);
    return;
  }
  if (command === "verify") {
    verify(rest, root);
    return;
  }
  if (command === "material") {
    material(rest, root);
    return;
  }
  if (command === "deliver") {
    await deliver(rest, root, environment);
    return;
  }
  if (command === "notarize") {
    notarize(rest, root, environment);
    return;
  }
  if (command === "validate-inputs") {
    if (rest.length) throw new ReleaseCandidateError("invalid_arguments", "validate-inputs 不接受参数");
    await validateInputs(root, environment);
    return;
  }
  throw new ReleaseCandidateError("invalid_command", `未知命令：${command || "<empty>"}`);
}
