import { expect, test } from "vitest";
import { BoundaryQueue } from "./boundary.ts";
const input = (sessionId = "one") => ({ sessionId, prompt: [{ type: "text", text: "follow up" }] });
test("a claim waits for its boundary and settles once without a new prompt", async () => {
  const queue = new BoundaryQueue(); queue.begin("one");
  let delivered = false;
  const result = queue.enqueue(input()).then(value => { delivered = true; return value; });
  await Promise.resolve(); expect(delivered).toBe(false);
  expect(queue.take("other")).toBeUndefined();
  const claim = queue.take("one")!;
  expect(claim.params).toEqual(input());
  expect(queue.take("one")).toBeUndefined();
  await expect(queue.enqueue(input())).rejects.toThrow("already pending");
  queue.settle("one", claim, { outcome: "injected" });
  expect(await result).toEqual({ outcome: "injected" });
  const second = queue.enqueue(input());
  const nextClaim = queue.take("one")!;
  expect(nextClaim.params).toEqual(input());
  queue.settle("one", nextClaim, { outcome: "injected" });
  expect(await second).toEqual({ outcome: "injected" });
});
test("end before consumption is unconsumed; end during consumption is uncertain", async () => {
  const queue = new BoundaryQueue();
  expect(await queue.enqueue(input())).toMatchObject({ outcome: "promptRequired" });
  queue.begin("one"); const unconsumed = queue.enqueue(input()); queue.end("one");
  expect(await unconsumed).toMatchObject({ outcome: "promptRequired", reason: "noRunningTurn" });
  queue.begin("one"); const consuming = queue.enqueue(input()); queue.take("one"); queue.end("one");
  await expect(consuming).rejects.toThrow("without a confirmed");
  queue.begin("one"); const disconnected = queue.enqueue(input()); queue.close();
  await expect(disconnected).rejects.toThrow("closed");
});
test("ordered attachments are admitted and consumed like ordinary prompt content", async () => {
  const queue = new BoundaryQueue(); queue.begin("one");
  const params = { sessionId: "one", prompt: [{ type: "text", text: "before" }, { type: "image", data: "AA==", mimeType: "image/png" }, { type: "text", text: "after" }] };
  const result = queue.enqueue(params);
  const claim = queue.take("one")!;
  expect(claim.params).toEqual(params);
  queue.settle("one", claim, { outcome: "injected" });
  expect(await result).toEqual({ outcome: "injected" });
});

test("admission runs only for an accepted queue item", async () => {
  const queue = new BoundaryQueue();
  let admitted = 0;
  expect(await queue.enqueue(input(), () => { admitted++; })).toMatchObject({ outcome: "promptRequired", reason: "noRunningTurn" });
  expect(admitted).toBe(0);
  queue.begin("one");
  const accepted = queue.enqueue(input(), () => { admitted++; });
  expect(admitted).toBe(1);
  await expect(queue.enqueue(input(), () => { admitted++; })).rejects.toThrow("already pending");
  expect(admitted).toBe(1);
  const claim = queue.take("one")!;
  queue.settle("one", claim, { outcome: "injected" });
  expect(await accepted).toEqual({ outcome: "injected" });
});

test("late native receipts cannot settle a new claim in the same Session", async () => {
  const queue = new BoundaryQueue();
  const oldPrompt = queue.begin("one");
  const oldResult = queue.enqueue(input());
  const old = queue.take("one")!;
  queue.end("one");
  await expect(oldResult).rejects.toThrow("without a confirmed");

  queue.begin("one");
  const currentResult = queue.enqueue(input());
  expect(queue.end("one", oldPrompt)).toBe(false);
  expect(queue.settle("one", old, { outcome: "injected" })).toBe(false);
  queue.fail("one", old, new Error("late failure"));
  const current = queue.take("one")!;
  expect(current).not.toBe(old);
  expect(queue.settle("one", current, { outcome: "promptRequired", reason: "noRunningTurn" })).toBe(true);
  await expect(currentResult).resolves.toMatchObject({ outcome: "promptRequired", reason: "noRunningTurn" });
});
