import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test } from "vitest";
import { mockIPC } from "@tauri-apps/api/mocks";
import {
  executeQualifiedAccept,
  type AcceptPendingCommand,
} from "../../../apps/desktop/src/features/projects/acceptExecution";
import type { AcceptProgress } from "../../../apps/desktop/src/types/change";
import { errorReporter } from "../../../apps/desktop/src/lib/errorReporting";
import { acceptPreflightFixture } from "../../fixtures/data/domain-data";

const progress: AcceptProgress = {
  projectId: "project",
  changeId: "change",
  commandId: "original-command",
  revision: 4,
  done: true,
  failed: false,
  failure: null,
  steps: [],
};
let commands: Array<{
  commandId: string;
  resolve: (value: unknown) => void;
  reject: (reason: unknown) => void;
}>;
let reads: string[];
let observed: AcceptProgress[];
let pending: Array<AcceptPendingCommand | null>;
let durable: AcceptProgress | null;
let readFailure: Error | null;
beforeEach(() => {
  commands = [];
  reads = [];
  observed = [];
  pending = [];
  durable = null;
  readFailure = null;
  const observation = (commandId: string, value: AcceptProgress | null) =>
    value && {
      requestCommandId: commandId,
      progress: value,
      actionExecution: null,
      closingState: "notClosing",
      closingObservation: null,
      observationRevision: 9,
    };
  mockIPC((command, args) => {
    const commandId = String(args && "commandId" in args ? args.commandId : "");
    if (command === "accept_change")
      return new Promise((resolve, reject) =>
        commands.push({
          commandId,
          resolve: (value) =>
            resolve(observation(commandId, value as AcceptProgress)),
          reject,
        }),
      );
    if (command === "get_accept_progress") {
      reads.push(commandId);
      if (readFailure) throw readFailure;
      return observation(commandId, durable);
    }
    throw new Error(`Unexpected transport command: ${command}`);
  });
});
function run() {
  return executeQualifiedAccept(
    { projectId: "project", id: "change", revision: 4 },
    acceptPreflightFixture({
      projectId: "project",
      changeId: "change",
      revision: 4,
      eligible: true,
      acceptanceBasis: "basis",
      operation: "accept",
      basisChanges: null,
    }),
    "basis changed",
    null,
    (value) => observed.push(value.progress),
    (value) => pending.push(value),
  );
}

test("confirmed Accept consumes its observation without readback or replay", async () => {
  const result = run();
  await expect.poll(() => commands.length).toBe(1);
  commands[0]!.resolve(progress);
  await result;
  expect(observed).toEqual([progress]);
  expect(reads).toEqual([]);
  expect(commands).toHaveLength(1);
  expect(errorReporter.report).not.toHaveBeenCalled();
});

test.each(["completed", "active", "unconfirmed"] as const)(
  "lost Accept response retains the original command with %s readback",
  async (state) => {
    durable =
      state === "unconfirmed"
        ? null
        : { ...progress, done: state === "completed" };
    const result = run();
    await expect.poll(() => commands.length).toBe(1);
    commands[0]!.reject(new Error("connection lost"));
    await result;
    expect(reads).toEqual([commands[0]!.commandId]);
    expect(observed).toEqual(durable ? [durable] : []);
    expect(pending).toHaveLength(state === "completed" ? 0 : 1);
    expect(commands).toHaveLength(1);
    expect(errorReporter.report).not.toHaveBeenCalled();
  },
);

test("readback failure keeps the original uncertain command pending without replay", async () => {
  readFailure = new Error("readback unavailable");
  const result = run();
  await expect.poll(() => commands.length).toBe(1);
  commands[0]!.reject(new Error("connection lost"));
  await result;
  expect(pending).toHaveLength(1);
  expect(pending[0]?.commandId).toBe(commands[0]!.commandId);
  expect(observed).toEqual([]);
  expect(commands).toHaveLength(1);
});

test("explicit Host refusal rejects Accept without manufacturing a pending command", async () => {
  const result = run();
  const rejection = expect(result).rejects.toMatchObject({ code: 90801 });
  await expect.poll(() => commands.length).toBe(1);
  commands[0]!.reject({
    code: 90801,
    message: "原生明确拒绝",
    data: { errorId: "native-refusal" },
  });
  await rejection;
  expect(pending).toEqual([]);
  expect(commands).toHaveLength(1);
  expect(errorReporter.report).not.toHaveBeenCalled();
});
