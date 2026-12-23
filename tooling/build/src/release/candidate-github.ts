import { ReleaseCandidateError } from "./candidate.ts";

export interface CandidatePullRequest {
  readonly number: number;
  readonly url: string;
  readonly head: string;
}

export interface CandidatePullRequests {
  find(head: string): Promise<CandidatePullRequest | undefined>;
  upsert(input: {
    readonly head: string;
    readonly base: string;
    readonly title: string;
    readonly body: string;
  }): Promise<CandidatePullRequest>;
}

interface PullResponse {
  number: number;
  html_url: string;
  head: { ref: string };
}

export function githubPullRequests(input: {
  readonly owner: string;
  readonly repo: string;
  readonly token: string;
}): CandidatePullRequests {
  const endpoint = `https://api.github.com/repos/${input.owner}/${input.repo}/pulls`;
  async function request(url: string, init: RequestInit = {}): Promise<unknown> {
    const response = await fetch(url, {
      ...init,
      headers: {
        accept: "application/vnd.github+json",
        authorization: `Bearer ${input.token}`,
        "x-github-api-version": "2022-11-28",
        "content-type": "application/json",
        ...init.headers,
      },
    });
    if (!response.ok) {
      throw new ReleaseCandidateError("github_request_failed", `GitHub ${init.method ?? "GET"} ${url}: ${response.status}`, {
        status: response.status, body: await response.text(),
      });
    }
    return response.json();
  }
  function readPull(value: unknown): PullResponse {
    if (value && typeof value === "object" && "number" in value && typeof value.number === "number"
      && "html_url" in value && typeof value.html_url === "string"
      && "head" in value && value.head && typeof value.head === "object"
      && "ref" in value.head && typeof value.head.ref === "string") {
      return { number: value.number, html_url: value.html_url, head: { ref: value.head.ref } };
    }
    throw new ReleaseCandidateError("github_request_failed", "Invalid GitHub pull request response");
  }
  function convert(pull: PullResponse): CandidatePullRequest {
    return { number: pull.number, url: pull.html_url, head: pull.head.ref };
  }
  const find = async (head: string): Promise<CandidatePullRequest | undefined> => {
    const pulls = await request(`${endpoint}?state=open&head=${encodeURIComponent(`${input.owner}:${head}`)}&per_page=100`);
    if (!Array.isArray(pulls)) throw new ReleaseCandidateError("github_request_failed", "Invalid GitHub pull request list");
    const pull = pulls.map(readPull).find(item => item.head.ref === head);
    return pull ? convert(pull) : undefined;
  };
  return {
    find,
    async upsert({ head, base, title, body }) {
      const existing = await find(head);
      if (existing) {
        const updated = await request(`${endpoint}/${existing.number}`, {
          method: "PATCH",
          body: JSON.stringify({ title, body }),
        });
        return convert(readPull(updated));
      }
      const created = await request(endpoint, {
        method: "POST",
        body: JSON.stringify({ head, base, title, body, draft: true }),
      });
      return convert(readPull(created));
    },
  };
}
