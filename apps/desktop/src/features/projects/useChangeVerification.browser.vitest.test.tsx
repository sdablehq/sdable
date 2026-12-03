import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { expect, test, vi } from "vitest";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { evidenceLongVerification } from "../../fixtures/evidence-long";
import { useChangeVerification } from "./useChangeVerification";

test("proofs load when opened, stay available across tabs, and reject an older basis", async () => {
  const node = document.createElement("div");
  document.body.append(node);

  const calls: Record<string, unknown>[] = [];
  const pending: ((basis: string) => void)[] = [];
  mockIPC((command, args) => {
    if (command === "get_projection_invalidation_revision") return 0;
    if (command !== "get_change_verification") throw new Error(command);
    calls.push(args as Record<string, unknown>);
    return new Promise(resolve => pending.push(recordedBasis => resolve({
      projection: { ...evidenceLongVerification, recordedBasis }, diagnostic: null,
    })));
  }, { shouldMockEvents: true });
  const change = changeFixture({ id: "verification:c", projectId: "verification:p", stage: "Ready", attemptId: "verification:a", revision: 1 });
  function Pane({ revision, visible }: { revision: number; visible: boolean }) {
    const read = useChangeVerification({ ...change, revision }, true, visible);
    return <span>{read.value?.recordedBasis ?? "empty"}</span>;
  }
  const render = async (revision: number, visible: boolean) => await renderReact(<Pane revision={revision} visible={visible} />, { container: node! });
  try {
    await render(1, false);
    expect(calls).toHaveLength(0);
    await render(1, true);
    await vi.waitFor(() => expect(calls).toEqual([{ projectId: change.projectId, changeId: change.id, revision: 1 }]));
    pending.shift()!("basis:1");
    await vi.waitFor(() => expect(node.textContent).toBe("basis:1"));
    await render(1, false);
    expect(node.textContent).toBe("basis:1");
    await render(1, true);
    expect(calls).toHaveLength(1);
    await render(2, true);
    await vi.waitFor(() => expect(calls).toHaveLength(2));
    await render(3, true);
    pending.shift()!("stale");
    await vi.waitFor(() => expect(calls.map(call => call.revision)).toEqual([1, 2, 3]));
    expect(node.textContent).toBe("empty");
    pending.shift()!("basis:3");
    await vi.waitFor(() => expect(node.textContent).toBe("basis:3"));
  } finally {
    await cleanupReact();
    clearMocks();

  }
});
