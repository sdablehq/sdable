import { Manifest, type PullRequest, type ReleasePullRequest } from "release-please";
import type { ReleaseFramework, ReleaseImpact } from "./framework.ts";

export type ReleasePleaseScm = Parameters<typeof Manifest.fromManifest>[0];

export async function runSelectedReleasePlease(
  framework: ReleaseFramework,
  impact: ReleaseImpact,
  scm: ReleasePleaseScm,
  targetBranch: string,
  dryRun: boolean,
): Promise<{ candidates: ReleasePullRequest[]; pullRequests: PullRequest[] }> {
  if (impact.unknown.length) throw new Error(`Unknown changed input: ${impact.unknown.join(", ")}`);
  const batches: Array<{ manifest: Manifest; candidates: ReleasePullRequest[] }> = [];
  for (const id of impact.selectedReleaseSet) {
    const product = framework.products.get(id);
    if (!product) throw new Error(`Unknown selected release product: ${id}`);
    const manifest = await Manifest.fromManifest(scm, targetBranch, undefined, undefined, {}, product.root);
    const candidates = await manifest.buildPullRequests();
    batches.push({ manifest, candidates });
  }
  const pullRequests: PullRequest[] = [];
  if (!dryRun) for (const { manifest } of batches) {
    pullRequests.push(...(await manifest.createPullRequests()).filter((pr): pr is PullRequest => pr !== undefined));
  }
  return { candidates: batches.flatMap(batch => batch.candidates), pullRequests };
}
