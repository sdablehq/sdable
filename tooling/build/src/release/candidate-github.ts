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
  async function request<T>(url: string, init: RequestInit = {}): Promise<T> {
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
    const parsed: T = await response.json();
    return parsed;
  }
  function convert(pull: PullResponse): CandidatePullRequest {
    return { number: pull.number, url: pull.html_url, head: pull.head.ref };
  }
  const find = async (head: string): Promise<CandidatePullRequest | undefined> => {
    const pulls = await request<PullResponse[]>(`${endpoint}?state=open&head=${encodeURIComponent(`${input.owner}:${head}`)}&per_page=100`);
    const pull = pulls.find(item => item.head.ref === head);
    return pull ? convert(pull) : undefined;
  };
  return {
    find,
    async upsert({ head, base, title, body }) {
      const existing = await find(head);
      if (existing) {
        const updated = await request<PullResponse>(`${endpoint}/${existing.number}`, {
          method: "PATCH",
          body: JSON.stringify({ title, body }),
        });
        return convert(updated);
      }
      const created = await request<PullResponse>(endpoint, {
        method: "POST",
        body: JSON.stringify({ head, base, title, body, draft: true }),
      });
      return convert(created);
    },
  };
}
