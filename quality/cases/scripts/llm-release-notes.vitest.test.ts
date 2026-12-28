import assert from "node:assert/strict";
import { test } from "vitest";
import { prepareNotesUpdate } from "../../../tooling/build/src/release/release-notes.ts";
import { createLlmNotesGenerator, useLlmNotes } from "../../../tooling/build/src/release/llm-release-notes.ts";

const options = { baseUrl: "https://model.example.com/v1/", model: "fixture", apiKey: "fixture-secret" };
const input = { product: "app", version: "0.2.5", sources: [
  { category: "fix" as const, id: "a", text: "**app:** save keys ([abcdef0](https://github.com/example/app/commit/abcdef0123))" },
  { category: "fix" as const, id: "b", text: "keep keys" },
] };
const change = { category: "fix", sources: ["a", "b"], en: "Save complete keys.", zh: "完整保存密钥。" };
const highlights = { en: "More reliable storage.", zh: "保存更可靠。" };

function response(data: unknown = { highlights, changes: [change] }, finish = "stop") {
  return Response.json({ choices: [{ finish_reason: finish, message: { content: JSON.stringify(data) } }] });
}

function mock(request: typeof fetch, waits: number[] = []) {
  return createLlmNotesGenerator(options, {
    fetch: request, timeoutMs: 50, sleep: async ms => { waits.push(ms); },
  }).generateNotes;
}

test("model access is opt-in, explicit and bound to an HTTPS endpoint", () => {
  for (const mode of [undefined, "", "conventional"]) assert.equal(useLlmNotes(mode), false);
  assert.equal(useLlmNotes("llm"), true);
  assert.throws(() => useLlmNotes("unexpected"));
  for (const baseUrl of ["", "http://example.com", "https://localhost", "https://127.0.0.1",
    "https://user:pass@example.com", "https://example.com/v1?key=x", "https://example.com/v1/chat/completions"]) {
    assert.throws(() => createLlmNotesGenerator({ ...options, baseUrl }), /HTTPS/);
  }
  assert.throws(() => createLlmNotesGenerator({ ...options, apiKey: "" }), /API_KEY/);
  assert.throws(() => createLlmNotesGenerator({ ...options, model: "" }), /MODEL/);
  const key = createLlmNotesGenerator(options).notesCacheScope;
  assert.equal(key, createLlmNotesGenerator({ ...options, apiKey: "rotated" }).notesCacheScope);
  assert.notEqual(key, createLlmNotesGenerator({ ...options, model: "other" }).notesCacheScope);
});

test("chat completions receives only selected release text, authenticates and permits grouping", async () => {
  let observed: { url: string; init?: RequestInit } | undefined;
  const generate = mock(async (url, init) => {
    observed = { url: String(url), ...init && { init } };
    return response();
  });
  assert.deepEqual(await generate(input), { highlights, changes: [change] });
  assert.equal(observed?.url, "https://model.example.com/v1/chat/completions");
  assert.equal(observed.init?.method, "POST");
  assert.equal(observed.init?.redirect, "manual");
  assert.equal(new Headers(observed.init?.headers).get("authorization"), "Bearer fixture-secret");
  const body = JSON.parse(String(observed.init?.body));
  assert.equal(body.model, options.model);
  assert.deepEqual(body.response_format, { type: "json_object" });
  assert.deepEqual(JSON.parse(body.messages[1].content), { ...input, sources: [
    { category: "fix", id: "a", text: "save keys" }, input.sources[1],
  ] });
  assert.doesNotMatch(JSON.stringify(body), /fixture-secret|github\.com/);
});

test("model copy gets links from the original RP entries, identical in both languages", async () => {
  const hashes = ["a".repeat(40), "b".repeat(40)];
  const links = hashes.map(hash => `([${hash.slice(0,7)}](https://github.com/example/app/commit/${hash}))`);
  const update = await prepareNotesUpdate({
    product: "app", version: input.version, targetContent: "# Changelog\n", cacheScope: "mock",
    update: { path: "apps/desktop/CHANGELOG.md", updater: {
      updateContent: () => "## 0.2.5\n\n### Bug Fixes\n\n" + links.map(link => "* keep keys " + link).join("\n"),
    } },
    generate: mock(async (_, init) => {
      const payload = JSON.parse(JSON.parse(String(init!.body)).messages[1].content);
      const sources = payload.sources.map((source: { id: string }) => source.id);
      return response({ highlights, changes: [{ ...change, sources }] });
    }),
  });
  const written = update.updater.updateContent("");
  for (const link of links) assert.equal(written.split(link).length, 3);
  assert.ok(written.includes(change.en) && written.includes(change.zh));
});

test("temporary failures retry twice, permanent responses never redirect or disclose payloads", async () => {
  const waits: number[] = [];
  let calls = 0;
  const generate = mock(async () => {
    calls++;
    if (calls === 1) throw new Error("private network message");
    if (calls === 2) return new Response("private", { status: 429 });
    return response();
  }, waits);
  assert.deepEqual(await generate(input), { highlights, changes: [change] });
  assert.deepEqual(waits, [1000, 2000]);
  for (const status of [302, 400, 401, 403, 503]) {
    calls = 0;
    const fail = mock(async () => {
      calls++;
      return new Response("private response", { status, headers: { location: "https://other.example" } });
    });
    await assert.rejects(fail(input), (error: Error) => {
      assert.match(error.message, new RegExp("HTTP " + status));
      assert.doesNotMatch(error.message, /private|fixture-secret/);
      return true;
    });
    assert.equal(calls, status === 503 ? 3 : 1);
  }
  calls = 0;
  await assert.rejects(mock(async (_, init) => {
    calls++;
    return await new Promise<Response>((_, reject) => init!.signal!.addEventListener("abort", () => reject(new Error("private"))));
  })(input), /超时/);
  assert.equal(calls, 3);
});

test("rejects malformed, incomplete, ungrounded or unsafe output before publication", async () => {
  for (const item of [
    { zh: "" }, { en: "中文" }, { zh: "English" }, { category: "feature" }, { sources: ["a"] },
    { sources: ["b", "b"] }, { sources: ["a", "fake"] }, { zh: "新功能\n## 标题" },
    { en: "Visit https://other.example" }, { en: "Open <details>" }, { zh: "联系 @maintainer" },
    { en: "Update to 1.2.3", zh: "更新至 1.2.3" }, { zh: "字".repeat(501) },
  ]) {
    await assert.rejects(mock(async () => response({ highlights, changes: [{ ...change, ...item }] }))(input), /不合格/);
  }
  await assert.rejects(mock(async () => response({ changes: [change] }))(input), /不合格/);
  await assert.rejects(mock(async () => response({}, "length"))(input), /不合格/);
  await assert.rejects(mock(async () => new Response("not json"))(input), /格式错误/);
  await assert.rejects(mock(async () => new Response("x".repeat(512001)))(input), /过大/);
  await assert.rejects(mock(async () => response())({ ...input, sources: [
    { ...input.sources[0]!, text: "x".repeat(65_000) },
  ] }), /超出/);
  const code = { ...input, sources: [
    { ...input.sources[0]!, text: "Keep `locale` in 1.2.3" }, input.sources[1]!,
  ] };
  await assert.rejects(mock(async () => response())(code), /不合格/);
  const translated = { ...change, en: "Keep `locale` in 1.2.3.", zh: "在 1.2.3 保留 `locale`。" };
  const valid = mock(async () => response({ highlights, changes: [translated] }));
  assert.deepEqual((await valid(code)).changes, [translated]);
});
