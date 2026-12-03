import { expect, test } from "vitest";
import { ChatRenderCache } from "./chatRenderCache";

test("render cache evicts least recently used entries within byte and entry budgets", () => {
  const cache = new ChatRenderCache(10, 2);
  cache.set("a", "A", 4);
  cache.set("b", "B", 4);
  expect(cache.get("a")).toBe("A");
  cache.set("c", "C", 4);
  expect(cache.get("b")).toBeUndefined();
  expect(cache.get("a")).toBe("A");
  expect(cache.get("c")).toBe("C");
  cache.set("oversize", "X", 11);
  expect(cache.get("oversize")).toBeUndefined();
});

test("exact content is reused across source identities through bounded content lookup", () => {
  const cache = new ChatRenderCache(16, 2),
    first = {},
    second = {},
    third = {};
  const put = (source: string, id: object, value: unknown) =>
    cache.setContent(cache.prepareContent("hast", source, id), value, 8);
  put("first", first, { value: 1 });
  put("second", second, { value: 2 });
  expect(cache.getContent("hast", first)).toEqual({ value: 1 });
  put("third", third, { value: 3 });
  expect(cache.getContent("hast", second)).toBeUndefined();
  const otherIdentity = {};
  const prepared = cache.prepareContent("hast", "first", otherIdentity);
  expect(cache.getContent("hast", otherIdentity)).toEqual({ value: 1 });
  cache.setContent(prepared, { value: 4 }, 8);
  expect(cache.getContent("hast", first)).toEqual({ value: 4 });
  expect(cache.getContent("hast", first, "new-theme")).toBeUndefined();
});
test("observed results stay pinned and missing results invalidate the existing retained window", () => {
  const cache = new ChatRenderCache(20, 3),
    readable = {},
    unobserved = {},
    replacement = {},
    oversized = {};
  const put = (source: string, id: object, value: unknown, size: number) =>
    cache.setContent(cache.prepareContent("hast", source, id), value, size);
  const close = cache.openSurface();
  put("readable", readable, { value: "old" }, 12);
  const release = cache.observeContent("hast", readable);
  put("unobserved", unobserved, { value: "other" }, 8);
  put("replacement", replacement, { value: "new" }, 12);
  expect(cache.getContent("hast", readable)).toEqual({ value: "old" });
  expect(cache.getContent("hast", replacement)).toBeUndefined();
  release();
  close();
  expect(cache.retainedBytes()).toBe(12 + 64);
  const reopen = cache.openSurface();
  const missing = cache.observeContent("hast", oversized);
  put("oversized", oversized, {}, 21);
  missing();
  reopen();
  expect(cache.retainedBytes()).toBeNull();
});
