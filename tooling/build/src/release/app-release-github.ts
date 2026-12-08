import { ReleaseCandidateError } from "./candidate.ts";
import type { AppDraftAsset, AppDraftGateway, AppDraftRelease } from "./app-release.ts";

export interface GitHubDraftGatewayInput {
  readonly owner: string;
  readonly repo: string;
  readonly token: string;
  readonly apiUrl?: string | undefined;
  readonly uploadUrl?: string | undefined;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function invalidResponse(path: string): ReleaseCandidateError {
  return new ReleaseCandidateError("invalid_github_response", `GitHub 响应格式无效：${path}`);
}

function textField(value: Record<string, unknown>, name: string, path: string): string {
  const field = value[name];
  if (typeof field !== "string") throw invalidResponse(`${path}.${name}`);
  return field;
}

function numberField(value: Record<string, unknown>, name: string, path: string): number {
  const field = value[name];
  if (typeof field !== "number" || !Number.isFinite(field)) throw invalidResponse(`${path}.${name}`);
  return field;
}

function booleanField(value: Record<string, unknown>, name: string, path: string): boolean {
  const field = value[name];
  if (typeof field !== "boolean") throw invalidResponse(`${path}.${name}`);
  return field;
}

function recordField(value: Record<string, unknown>, name: string, path: string): Record<string, unknown> {
  const field = value[name];
  if (!isRecord(field)) throw invalidResponse(`${path}.${name}`);
  return field;
}

function arrayField(value: Record<string, unknown>, name: string, path: string): readonly unknown[] {
  const field = value[name];
  if (!Array.isArray(field)) throw invalidResponse(`${path}.${name}`);
  return field;
}

function parseAsset(value: unknown): AppDraftAsset {
  if (!isRecord(value)) throw invalidResponse("asset");
  return {
    id: numberField(value, "id", "asset"),
    name: textField(value, "name", "asset"),
    size: numberField(value, "size", "asset"),
    state: textField(value, "state", "asset"),
    ...(typeof value.digest === "string" ? { digest: value.digest } : {}),
  };
}

function parseRelease(value: unknown): AppDraftRelease {
  if (!isRecord(value)) throw invalidResponse("release");
  return {
    id: numberField(value, "id", "release"),
    tag: textField(value, "tag_name", "release"),
    draft: booleanField(value, "draft", "release"),
    targetCommitish: textField(value, "target_commitish", "release"),
    url: textField(value, "html_url", "release"),
    assets: arrayField(value, "assets", "release").map(parseAsset),
  };
}

export function createGitHubDraftGateway(input: GitHubDraftGatewayInput): AppDraftGateway {
  const apiUrl = (input.apiUrl ?? "https://api.github.com").replace(/\/$/, "");
  const uploadUrl = (input.uploadUrl ?? "https://uploads.github.com").replace(/\/$/, "");
  const repository = `/repos/${encodeURIComponent(input.owner)}/${encodeURIComponent(input.repo)}`;
  const headers = {
    accept: "application/vnd.github+json",
    authorization: `Bearer ${input.token}`,
    "x-github-api-version": "2022-11-28",
  };

  async function request(path: string, init: RequestInit = {}): Promise<unknown> {
    const response = await fetch(`${apiUrl}${path}`, {
      ...init,
      headers: { ...headers, ...(init.body === undefined ? {} : { "content-type": "application/json" }), ...init.headers },
    });
    if (response.status === 404) return undefined;
    if (!response.ok) {
      throw new ReleaseCandidateError("github_request_failed", `GitHub ${init.method ?? "GET"} ${path}: ${response.status}`, {
        status: response.status,
        body: await response.text(),
      });
    }
    return await response.json();
  }

  async function release(id: number): Promise<AppDraftRelease> {
    const value = await request(`${repository}/releases/${id}`);
    if (value === undefined) throw new ReleaseCandidateError("github_request_failed", `GitHub Release ${id} 不存在`);
    return parseRelease(value);
  }

  return {
    async findRelease(tag) {
      const value = await request(`${repository}/releases/tags/${encodeURIComponent(tag)}`);
      return value === undefined ? undefined : parseRelease(value);
    },
    async tagCommit(tag) {
      const reference = await request(`${repository}/git/ref/tags/${encodeURIComponent(tag)}`);
      if (reference === undefined) return undefined;
      if (!isRecord(reference)) throw invalidResponse("tag reference");
      const object = recordField(reference, "object", "tag reference");
      const type = textField(object, "type", "tag reference.object");
      const sha = textField(object, "sha", "tag reference.object");
      if (type !== "tag") return sha;
      const annotated = await request(`${repository}/git/tags/${sha}`);
      if (annotated === undefined) throw new ReleaseCandidateError("github_request_failed", `标签 ${tag} 的注解对象不存在`);
      if (!isRecord(annotated)) throw invalidResponse("tag object");
      return textField(recordField(annotated, "object", "tag object"), "sha", "tag object.object");
    },
    async createDraft(draft) {
      const value = await request(`${repository}/releases`, {
        method: "POST",
        body: JSON.stringify({
          tag_name: draft.tag,
          target_commitish: draft.commit,
          name: draft.name,
          body: draft.body,
          draft: true,
        }),
      });
      if (value === undefined) throw new ReleaseCandidateError("github_request_failed", "GitHub 未返回新建的 Release 草稿");
      return parseRelease(value);
    },
    refreshRelease: release,
    async updateBody(releaseId, body) {
      const value = await request(`${repository}/releases/${releaseId}`, {
        method: "PATCH",
        body: JSON.stringify({ body }),
      });
      if (value === undefined) throw new ReleaseCandidateError("github_request_failed", `GitHub Release ${releaseId} 不存在`);
    },
    async uploadAsset(releaseId, name, content) {
      const response = await fetch(`${uploadUrl}${repository}/releases/${releaseId}/assets?name=${encodeURIComponent(name)}`, {
        method: "POST",
        headers: {
          ...headers,
          accept: "application/vnd.github+json",
          "content-type": "application/octet-stream",
          "content-length": String(content.byteLength),
        },
        body: content.slice(),
      });
      if (!response.ok) {
        throw new ReleaseCandidateError("github_upload_failed", `GitHub 上传 ${name}: ${response.status}`, {
          status: response.status,
          body: await response.text(),
        });
      }
    },
    async downloadAsset(assetId) {
      const path = `${repository}/releases/assets/${assetId}`;
      const response = await fetch(`${apiUrl}${path}`, {
        headers: { ...headers, accept: "application/octet-stream" },
        redirect: "manual",
      });
      if (response.status >= 300 && response.status < 400) {
        const location = response.headers.get("location");
        if (!location) {
          throw new ReleaseCandidateError("github_download_failed", `GitHub 附件 ${assetId} 重定向缺少地址`, { status: response.status });
        }
        const redirected = await fetch(location);
        if (!redirected.ok) {
          throw new ReleaseCandidateError("github_download_failed", `GitHub 附件 ${assetId} 下载失败: ${redirected.status}`, {
            status: redirected.status,
          });
        }
        return new Uint8Array(await redirected.arrayBuffer());
      }
      if (!response.ok) {
        throw new ReleaseCandidateError("github_download_failed", `GitHub 附件 ${assetId} 下载失败: ${response.status}`, {
          status: response.status,
          body: await response.text(),
        });
      }
      return new Uint8Array(await response.arrayBuffer());
    },
  };
}
