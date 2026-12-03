import { expect, test } from "vitest";
import {
  MarkdownWorkerClient,
  type MarkdownWorker,
} from "./markdownWorkerClient";
import { markdownFailure } from "./markdownFailure";
import { AppResponseError } from "../../../lib/errors";
import type { MarkdownReply, MarkdownRequest } from "./markdownWorkerProtocol";
class WorkerFixture implements MarkdownWorker {
  onmessage: MarkdownWorker["onmessage"] = null;
  onerror: MarkdownWorker["onerror"] = null;
  onmessageerror: MarkdownWorker["onmessageerror"] = null;
  posted: MarkdownRequest[] = [];
  stopped = false;
  postMessage(value: MarkdownRequest) {
    this.posted.push(value);
  }
  terminate() {
    this.stopped = true;
  }
  reply(data: MarkdownReply) {
    this.onmessage?.(new MessageEvent("message", { data }));
  }
}
test("cancellation removes queued work, restarts an active worker and preserves other owners", async () => {
  const workers: WorkerFixture[] = [];
  const client = new MarkdownWorkerClient(() => {
    const worker = new WorkerFixture();
    workers.push(worker);
    return worker;
  });
  const a = new AbortController(),
    b = new AbortController(),
    c = new AbortController();
  const first = client.parse("old", a.signal).catch((error) => error);
  const discarded = client.parse("discard", b.signal).catch((error) => error);
  const next = client.parse("current", c.signal);
  expect(workers[0]!.posted.map((value) => value.source)).toEqual(["old"]);
  const late = workers[0]!.onmessage!;
  b.abort();
  a.abort();
  expect(workers[0]!.stopped).toBe(true);
  expect(workers[1]!.posted.map((value) => value.source)).toEqual(["current"]);
  late(
    new MessageEvent("message", {
      data: { id: 1, tree: { type: "root", value: "stale" } },
    }),
  );
  workers[1]!.reply({ id: 3, tree: { type: "root", value: "current" } });
  expect((await next).value).toBe("current");
  expect(await first).toBe(a.signal.reason);
  expect(await discarded).toBe(b.signal.reason);
});
test("parser failures preserve their producer identity and a subsequent request can recover", async () => {
  const workers: WorkerFixture[] = [];
  const client = new MarkdownWorkerClient(() => {
    const worker = new WorkerFixture();
    workers.push(worker);
    return worker;
  });
  const source = markdownFailure(new Error("upstream parser"), "parse-body");
  const failed = client
    .parse("body", new AbortController().signal)
    .catch((error) => error);
  workers[0]!.reply({ id: 1, error: structuredClone(source) });
  const error = await failed;
  expect(error).toBeInstanceOf(AppResponseError);
  expect(error.data).toEqual(source.data);
  const recovered = client.parse("next", new AbortController().signal);
  workers.at(-1)!.reply({ id: 2, tree: { type: "root" } });
  expect(await recovered).toEqual({ type: "root" });
});
test.each(["creation", "send", "response"])(
  "Worker %s failure rejects only its job and recreates for recovery",
  async (stage) => {
    const workers: WorkerFixture[] = [];
    let attempt = 0;
    const client = new MarkdownWorkerClient(() => {
      attempt++;
      if (attempt === 1 && stage === "creation")
        throw Error("cannot create worker");
      const worker = new WorkerFixture();
      workers.push(worker);
      if (attempt === 1 && stage === "send")
        worker.postMessage = () => {
          throw Error("cannot send");
        };
      return worker;
    });
    const failed = client
      .parse("bad", new AbortController().signal)
      .catch((error) => error);
    if (stage === "response")
      workers[0]!.onmessageerror?.(new MessageEvent("messageerror"));
    expect(await failed).toBeInstanceOf(AppResponseError);
    const next = client.parse("good", new AbortController().signal);
    workers.at(-1)!.reply({ id: 2, tree: { type: "root" } });
    expect(await next).toEqual({ type: "root" });
    expect(attempt).toBe(2);
  },
);
