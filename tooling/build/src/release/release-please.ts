import { Manifest } from "release-please";
import { ReleaseCandidateError, type ReleasePleaseCandidate } from "./candidate.ts";
import type { ReleaseProduct } from "./framework.ts";

export type ReleasePleaseScm = Parameters<typeof Manifest.fromManifest>[0];

export async function createReleasePleaseGithub(input: {
  readonly owner: string;
  readonly repo: string;
  readonly defaultBranch: string;
  readonly token: string;
}): Promise<ReleasePleaseScm> {
  const { GitHub } = await import("release-please");
  return await GitHub.create({
    owner: input.owner,
    repo: input.repo,
    defaultBranch: input.defaultBranch,
    token: input.token,
  });
}

export async function buildReleasePleaseCandidate(
  product: ReleaseProduct,
  scm: ReleasePleaseScm,
  targetBranch: string,
  lastReleaseSha?: string,
): Promise<ReleasePleaseCandidate | undefined> {
  const manifest = await Manifest.fromManifest(
    scm,
    targetBranch,
    undefined,
    undefined,
    lastReleaseSha ? { lastReleaseSha } : {},
    product.root,
  );
  const candidates = await manifest.buildPullRequests();
  if (candidates.length > 1) {
    throw new ReleaseCandidateError("release_please_ambiguous", `${product.id}: Release Please 返回了多个候选`);
  }
  const candidate = candidates[0];
  if (!candidate?.version) return undefined;
  return {
    version: candidate.version.toString(),
    updates: candidate.updates,
  };
}
