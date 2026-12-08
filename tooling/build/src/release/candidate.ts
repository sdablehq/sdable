import type { ReleaseFramework, ReleaseProduct } from "./framework.ts";
import type { ReleaseUpdate } from "./updates.ts";

export type OpenReleaseProduct = "app" | "connector-catalog";
export const openReleaseProducts: readonly OpenReleaseProduct[] = ["app", "connector-catalog"];
export const deferredReleaseProducts: readonly string[] = ["preview-web", "preview-tauri"];

export type CandidateTrigger = "push" | "manual";

export interface ReleaseTag {
  readonly name: string;
  readonly sha: string;
}

export interface ReleaseBaseline {
  readonly product: string;
  readonly kind: "released" | "initial" | "missing";
  readonly sha?: string;
  readonly version?: string;
  readonly tag?: string;
  readonly label: string;
  readonly includeStart?: boolean;
  readonly rpBase?: string;
}

export interface ReleasePleaseCandidate {
  readonly version: string;
  readonly updates: readonly ReleaseUpdate[];
}

export type CandidateAction = "create" | "refresh" | "reuse" | "backfill" | "none" | "empty" | "blocked";

export interface CandidatePlan {
  readonly product: string;
  readonly action: CandidateAction;
  readonly version?: string;
  readonly reason: string;
}

export class ReleaseCandidateError extends Error {
  readonly code: string;
  readonly data: Readonly<Record<string, unknown>>;
  constructor(code: string, message: string, data: Readonly<Record<string, unknown>> = {}, options?: ErrorOptions) {
    super(message, options);
    this.name = "ReleaseCandidateError";
    this.code = code;
    this.data = data;
  }
}

const versionPattern = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/;

function tagPrefix(product: string): string {
  return product === "app" ? "v" : `${product}-v`;
}

export function productTagPattern(product: string): RegExp {
  return new RegExp(`^${tagPrefix(product)}(\\d+\\.\\d+\\.\\d+(?:-[0-9A-Za-z.-]+)?)$`);
}

export function compareVersions(left: string, right: string): number {
  const a = versionPattern.exec(left);
  const b = versionPattern.exec(right);
  if (!a || !b) throw new ReleaseCandidateError("invalid_version", `Invalid release version: ${left} or ${right}`);
  for (const index of [1, 2, 3]) {
    const difference = Number(a[index]) - Number(b[index]);
    if (difference) return difference;
  }
  if (a[4] === b[4]) return 0;
  if (!a[4]) return 1;
  if (!b[4]) return -1;
  return a[4].localeCompare(b[4]);
}

export function latestProductTag(product: string, tags: readonly ReleaseTag[]): (ReleaseTag & { version: string }) | undefined {
  const pattern = productTagPattern(product);
  const matches = tags.flatMap(tag => {
    const version = pattern.exec(tag.name)?.[1];
    return version ? [{ ...tag, version }] : [];
  });
  return matches.sort((left, right) => compareVersions(right.version, left.version))[0];
}

export function resolveReleaseBaseline(input: {
  readonly product: ReleaseProduct;
  readonly tags: readonly ReleaseTag[];
  readonly manifestVersion?: string;
  readonly sourceStartVersion?: string;
  readonly rootCommit: string;
}): ReleaseBaseline {
  const tag = latestProductTag(input.product.id, input.tags);
  if (input.manifestVersion) {
    if (tag?.version === input.manifestVersion) {
      return {
        product: input.product.id,
        kind: "released",
        sha: tag.sha,
        version: tag.version,
        tag: tag.name,
        label: `${tag.name}（${tag.sha.slice(0, 12)}）`,
      };
    }
    if (input.sourceStartVersion === input.manifestVersion) {
      return {
        product: input.product.id,
        kind: "released",
        sha: input.rootCommit,
        version: input.manifestVersion,
        label: `公开源码起始提交 ${input.rootCommit.slice(0, 12)}（${input.product.id} ${input.manifestVersion}）`,
        rpBase: input.rootCommit,
      };
    }
    return {
      product: input.product.id,
      kind: "missing",
      version: input.manifestVersion,
      label: `缺少 ${tagPrefix(input.product.id)}${input.manifestVersion} 基线标签`,
    };
  }
  if (tag) {
    return {
      product: input.product.id,
      kind: "released",
      sha: tag.sha,
      version: tag.version,
      tag: tag.name,
      label: `${tag.name}（${tag.sha.slice(0, 12)}）`,
    };
  }
  return {
    product: input.product.id,
    kind: "initial",
    sha: input.rootCommit,
    label: `公开源码起始提交 ${input.rootCommit.slice(0, 12)}（含）`,
    includeStart: true,
  };
}

export function suggestedVersion(baseline: ReleaseBaseline, framework: ReleaseFramework, product: ReleaseProduct): string {
  const config = framework.config.packages[product.root];
  const initial = config?.["initial-version"] ?? product.version;
  if (baseline.kind === "initial") return initial;
  if (baseline.kind !== "released" || !baseline.version) {
    throw new ReleaseCandidateError("missing_baseline", `${product.id}: 缺少可定位的发布基线`);
  }
  const match = versionPattern.exec(baseline.version);
  const major = match?.[1];
  const minor = match?.[2];
  const patch = match?.[3];
  if (!major || !minor || !patch) throw new ReleaseCandidateError("invalid_version", `${product.id}: 无法解析基线版本 ${baseline.version}`);
  return `${major}.${minor}.${Number(patch) + 1}`;
}

export function planReleaseCandidate(input: {
  readonly trigger: CandidateTrigger;
  readonly product: ReleaseProduct;
  readonly baseline: ReleaseBaseline;
  readonly commits: number;
  readonly existingCandidate: boolean;
  readonly releasePlease?: ReleasePleaseCandidate;
}): CandidatePlan {
  const product = input.product.id;
  if (input.baseline.kind === "missing") {
    return { product, action: "blocked", reason: `${product}: ${input.baseline.label}` };
  }
  if (input.releasePlease) {
    return {
      product,
      action: input.existingCandidate ? "refresh" : "create",
      version: input.releasePlease.version,
      reason: input.existingCandidate ? "刷新已有候选" : "新建候选",
    };
  }
  if (input.existingCandidate) {
    return {
      product,
      action: input.trigger === "manual" ? "reuse" : "refresh",
      reason: input.trigger === "manual" ? "复用已有候选" : "刷新已有候选的审阅范围",
    };
  }
  if (input.trigger === "manual") {
    if (input.commits === 0) {
      return { product, action: "empty", reason: "没有新增提交" };
    }
    return { product, action: "backfill", reason: "仅有目录外共享改动，补建候选" };
  }
  return { product, action: "none", reason: "没有可发布的产品变更" };
}

export function candidateBranch(product: string): string {
  return `release-candidate--${product}`;
}

export function openProductIds(): string[] {
  return [...openReleaseProducts];
}

export function isDeferredProduct(product: string): boolean {
  return deferredReleaseProducts.includes(product);
}
