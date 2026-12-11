import { expect, test } from "vitest";
import { isFullCommitOid, shortCommit } from "./commitIdentity";

test("阅读位置只取前 8 位，原始值不受影响", () => {
  expect(shortCommit("a".repeat(40))).toBe("aaaaaaaa");
  expect(shortCommit("0123456789abcdef")).toBe("01234567");
  expect(shortCommit("abc")).toBe("abc");
});

test("完整提交身份只接受恰好 40 或 64 位十六进制且非全零", () => {
  for (const value of ["a".repeat(40), "A".repeat(40), "0123456789abcdef".repeat(4), "f".repeat(64)]) {
    expect(isFullCommitOid(value)).toBe(true);
  }
  for (const value of [
    "", "a".repeat(39), "a".repeat(41), "a".repeat(63), "a".repeat(65),
    "g".repeat(40), "0".repeat(40), "0".repeat(64),
  ]) {
    expect(isFullCommitOid(value)).toBe(false);
  }
});
