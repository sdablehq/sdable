import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import { DefinitionReviewActions } from "../chat/DefinitionReviewActions";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { useAgentHistory } from "./useAgentHistory";
import type { AgentEventPage, DefinitionMaterialPage, DefinitionQualification, DefinitionPlanRecord } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

const scenarios = (from: number, to: number, patch?: { number: number; input: string; result: string }) =>
  Array.from({ length: to - from + 1 }, (_, index) => {
    const number = from + index;
    const input = patch?.number === number ? patch.input : "input " + number;
    const result = patch?.number === number ? patch.result : "result " + number;
    return `#### Scenario: S${number}\n\n- **WHEN** ${input}\n- **THEN** ${result}`;
  }).join("\n\n");

const readerBody = "The reader SHALL show the fixed Current Spec.";
const stableBody = "The system SHALL keep the stable promise.";

const currentSpec = `# capability Specification

## Purpose

Read proposals.

## Requirements

### Requirement: Shared reader

${readerBody}

${scenarios(1, 8)}

### Requirement: Stable promise

${stableBody}

#### Scenario: Hold

- **WHEN** the system runs
- **THEN** the promise holds
`;

const delta = `## MODIFIED Requirements

### Requirement: Shared reader

${readerBody}

${scenarios(1, 8, { number: 8, input: "changed input", result: "changed result" })}

### Requirement: Stable promise

${stableBody}

#### Scenario: Hold

- **WHEN** the system runs
- **THEN** the promise holds
`;

const review = {
  version: 1 as const, locale: "zh-CN" as const, title: "方案", description: "目标",
  documents: {
    proposal: "提案", design: "设计", tasks: "任务",
    specs: [{ capability: "capability", content: delta }],
  },
};

const transcript: AgentEventPage = {
  messages: [], messageRevisions: {}, historySnapshotGeneration: 1, steeringBoundaries: [],
  beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [],
};

function page(record: DefinitionPlanRecord): DefinitionMaterialPage {
  return {
    definitionPlans: [record], governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [],
  };
}

async function surface(id: string, record: DefinitionPlanRecord) {
  const projectId = "spec-baseline-project:" + id;
  const session = agentSessionFixture({ id, projectId, adapter: "codex", status: "connected", sessionSpace: "changes", subject: null });
  mockIPC((command, payload) => {
    const args = ipcArguments(payload);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: id, epoch: "e" });
    if (command === "list_agent_events") return transcript;
    if (command === "read_definition_materials") return page(record);
    if (command === "read_definition_qualification") return {
      proposalEventId: String(args.proposalEventId), fingerprint: record.fingerprint,
      state: "eligible", reason: null, basis: "basis", diagnostics: [],
    } satisfies DefinitionQualification;
    throw new Error("Unexpected IPC: " + command);
  }, { shouldMockEvents: true });
  function Reader() {
    const history = useAgentHistory({ projectScope: useProjectScope(projectId), session,
      enabled: true, visibleSessionId: () => id, refreshKey: id, onGovernanceRead: async () => {} });
    return <ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }}
      sessionViews={["definition-plan"]} scope="global" changeContext={null} title="规格基线会话" chatLabel="会话"
      backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={history.definitionPlans} identity={id} locale="zh-CN"
        materialRead={history.materialRead} retainMaterials={history.retainMaterials} retryMaterials={history.retryMaterials}
        refreshMaterials={history.refreshMaterials}
        renderActions={(eventId, value, placement) => <DefinitionReviewActions proposalEventId={eventId} review={value} placement={placement ?? "positioned"}
          projectPlan={history.definitionPlans.find(plan => plan.latestProposalEventId === eventId)}
          projectId={projectId} sessionId={id} commands={history.definitionSaveCommands} results={history.definitionSaveResults}
          actions={[]} onOpenChange={() => {}} creatingChange locale="zh-CN" recoveryFeedback={null} onResume={async () => {}} onSubmit={async () => {}} />}>
        {null}
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  await render(<Reader />);
  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  const dialog = () => document.querySelector<HTMLDialogElement>("dialog[open]");
  const tab = (label: string) => [...(dialog()?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? [])]
    .find(node => node.textContent === label)!;
  return { entry, dialog, tab, open: async () => {
    await expect.poll(() => entry()).toBeTruthy();
    flushSync(() => entry().click());
  } };
}

const plan = (patch: Partial<DefinitionPlanRecord> = {}) => planRecord("plan", "plan:proposal", {
  fingerprint: "plan:fp", review, currentSpecs: [{ capability: "capability", content: currentSpec }],
  qualificationBasis: "commit", ...patch,
});

test("Host material page currentSpecs reaches the reader and the requirements page keeps the single-column R/S hierarchy", async () => {
  const h = await surface("baseline", plan());
  await h.open();
  await expect.poll(() => h.dialog()?.querySelector<HTMLButtonElement>('[role="tab"]')).toBeTruthy();
  expect(h.dialog()!.querySelector(".definition-plan-dialog__title small")?.textContent).toBe("plan");
  expect(h.dialog()!.querySelector(".definition-plan-dialog__refresh")).not.toBeNull();
  expect([...h.dialog()!.querySelectorAll('[role="tab"]')].map(tab => tab.textContent))
    .toEqual(expect.arrayContaining(["总览", "Specs"]));
  await userEvent.click(h.tab("Specs"));

  const spec = h.dialog()!.querySelector(".definition-spec-reading")!;
  expect(spec.querySelector(".definition-spec-reading__capability")?.tagName).toBe("H3");
  const requirements = [...spec.querySelectorAll(".definition-spec-reading__requirement")];
  expect(requirements).toHaveLength(2);
  expect(requirements[0]!.querySelector("h4")?.textContent).toContain("验收项：Shared reader");
  expect(requirements[0]!.querySelector(".definition-spec-reading__scenario h5")?.textContent).toContain("场景：S8");
  expect(requirements[0]!.textContent).toContain("查看沿用的 7 个场景");
  expect(requirements[1]!.textContent).toContain("查看沿用的 1 个场景");
  expect(getComputedStyle(requirements[1]!).borderTopWidth).not.toBe("0px");
  const scenario = requirements[0]!.querySelector<HTMLElement>(".definition-spec-reading__scenario")!;
  expect(getComputedStyle(scenario).marginInlineStart).not.toBe("0px");

  await userEvent.click(h.tab("总览"));
  const overview = h.dialog()!.querySelector(".definition-spec-reading")!;
  expect(overview.querySelector(".definition-spec-reading__capability")?.tagName).toBe("H3");
  expect(overview.querySelector(".definition-spec-reading__requirement h4")?.textContent).toContain("验收项：Shared reader");
  expect(overview.querySelector(".definition-spec-reading__scenario h5")?.textContent).toContain("场景：S1");
});

test("a Host baseline failure reaches the reader as the registered proposal text plus that plan's diagnostic", async () => {
  const h = await surface("baseline-failure", plan({
    currentSpecs: [], currentSpecsError: {
      code: 90001,
      data: { technicalDetail: "Definition material commit is unavailable" },
      message: "操作失败。",
    },
  }));
  await h.open();
  await expect.poll(() => h.dialog()?.querySelector<HTMLButtonElement>('[role="tab"]')).toBeTruthy();
  await userEvent.click(h.tab("Specs"));

  expect(h.dialog()!.textContent).toContain("无法读取该方案固定的 Current Spec；以下为已登记的提案原文。");
  expect(h.dialog()!.textContent).toContain("Definition material commit is unavailable");
  expect(h.dialog()!.textContent).toContain("场景：S8");
  expect(h.dialog()!.querySelector(".definition-spec-reading__toolbar")).toBeNull();
  expect(h.dialog()!.querySelector(".definition-spec-reading__carried")).toBeNull();
});
