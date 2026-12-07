import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { useState } from "react";
import {
  InitiativePlanDialogs, InitiativePlanEntries, type InitiativeEntry, type OpenedInitiative,
} from "./InitiativePlanView";
import { DefinitionPlanContext, type DefinitionPlanReader } from "./DefinitionPlanContext";
import { InitiativePlanAnchor, ProjectPlanAnchor } from "./DefinitionPlanAnchor";
import type {
  InitiativePlanProposalMaterial, InitiativeRecord,
} from "../../types/session";

function reader(overrides: Partial<DefinitionPlanReader> = {}): DefinitionPlanReader {
  return {
    plans: [], revisions: [], open: () => {}, status: () => null,
    openRevision: () => {}, revisionAnchor: () => null, ownsRevision: () => false,
    ...overrides,
  };
}

afterEach(async () => { await cleanup(); });

const review = {
  version: 1 as const,
  locale: "zh-CN" as const,
  title: "成员方案",
  description: "成员方案目标",
  documents: { proposal: "P", design: "D", tasks: "T", specs: [] },
};

const proposal: InitiativePlanProposalMaterial = {
  initiativeId: "initiative:draft",
  target: { kind: "create" },
  destinationRef: "refs/heads/main",
  baseCommit: "commit:base",
  confirmed: false,
  versions: [{
    versionId: "version:one",
    sequence: 1,
    title: "专项目标",
    description: "同一专项内的成员按依赖成立",
    fingerprint: "initiative-plan:exact",
    members: [{
      member: { kind: "plan", planId: "plan:a", versionId: "version:a" },
      dependsOn: [],
      title: "成员方案",
      description: "成员方案目标",
      review,
      changeStage: null,
    }],
    confirmed: false,
    check: {
      checkId: "check:one", initiativeId: "initiative:draft", versionId: "version:one",
      targetCommit: "commit:base", destinationRef: "refs/heads/main", workflow: "sdable-schema-v1",
      fingerprint: "check:fingerprint", status: "passed",
      members: [{ memberKey: "plan:a", basisFingerprint: "basis:a", status: "passed", reused: false }],
      progress: { total: 1, passed: 1, conflict: 0, notExecuted: 0, reused: 0 },
    },
    canConfirm: true,
  }],
};

const initiative: InitiativeRecord = {
  initiativeId: "initiative:accepted",
  title: "执行中的专项",
  description: "已确认的专项目标",
  abandoned: false,
  ready: false,
  canSetPrepared: true,
  source: { initiativePlanId: "initiative:draft", versionId: "version:one", fingerprint: "initiative-plan:exact" },
  members: [{ changeId: "change:a", dependsOn: [], title: "成员变更", description: "已创建的变更", stage: "Draft" }],
  versions: [{ versionId: "initiative-version:one", sequence: 1, title: "执行中的专项", fingerprint: "fingerprint", memberCount: 1 }],
  currentVersion: null,
  mappings: [{ planId: "plan:a", planVersionId: "version:a", changeId: "change:a" }],
};

function Harness({ onConfirm, initiatives = [] }: {
  onConfirm: (input: { initiativeId: string; versionId: string; fingerprint: string; commandId: string }) => Promise<unknown>;
  initiatives?: InitiativeRecord[];
}) {
  const [opened, setOpened] = useState<OpenedInitiative | null>(null);
  const entries: InitiativeEntry[] = [
    { kind: "proposal", initiativeId: "initiative:draft", title: "专项目标", versionId: "version:one", submitted: true },
    ...initiatives.map(initiative => ({ kind: "initiative" as const, initiativeId: initiative.initiativeId, title: initiative.title })),
  ];
  return <>
    <InitiativePlanEntries entries={entries} locale="zh-CN" onOpen={setOpened} />
    <InitiativePlanDialogs opened={opened} proposals={[proposal]} initiatives={initiatives} locale="zh-CN"
      onClose={() => setOpened(null)} onConfirm={onConfirm} />
  </>;
}

test("专项入口打开同一版本的成员与整组确认", async () => {
  const confirm = vi.fn(async () => ({}));
  const view = await render(<Harness onConfirm={confirm} />);
  const entry = view.container.querySelector<HTMLButtonElement>('[data-interaction-id="initiative:draft"] button')!;
  expect(entry.textContent).toContain("专项方案");
  await userEvent.click(entry);
  const dialog = document.querySelector("dialog")!;
  expect(dialog.textContent).toContain("专项目标");
  expect(dialog.textContent).toContain("整图检查通过");
  const member = dialog.querySelector<HTMLDetailsElement>('[data-initiative-member="plan:a"]')!;
  expect(member.querySelector("summary")?.textContent).toContain("成员方案");
  await userEvent.click(member.querySelector("summary")!);
  expect(member.open).toBe(true);
  expect(member.textContent).toContain("成员方案目标");
  const confirmButton = [...dialog.querySelectorAll("button")]
    .find(button => button.textContent?.includes("确认整组"))!;
  await userEvent.click(confirmButton);
  expect(confirm).toHaveBeenCalledWith({
    initiativeId: "initiative:draft",
    versionId: "version:one",
    fingerprint: "initiative-plan:exact",
    commandId: "initiative:draft:version:one",
  });
});

test("已入组的普通方案入口定位专项方案，专属 pill 打开同一版本", async () => {
  const openInitiativePlan = vi.fn();
  const openProjectAnchor = vi.fn();
  const open = vi.fn();
  const view = await render(<DefinitionPlanContext.Provider value={reader({
    openInitiativePlan, openProjectAnchor,
  })}>
    <ProjectPlanAnchor locale="zh-CN" plan={{
      planId: "plan:a", proposalEventId: "version:a", title: "成员方案", confirmed: false,
      sourceAnchor: { assistantEventId: "event", afterPartId: "part" },
      initiative: {
        kind: "draft", initiativeId: "initiative:draft", title: "专项目标", versionId: "version:one",
        initiativePlanId: "initiative:draft", initiativePlanVersionId: "version:one",
      },
    }} />
    <InitiativePlanAnchor locale="zh-CN" anchor={{
      initiativeId: "initiative:draft", versionId: "version:one", title: "专项目标",
      fingerprint: "initiative-plan:exact",
      sourceAnchor: { assistantEventId: "event", afterPartId: "part" },
    }} />
  </DefinitionPlanContext.Provider>);
  await userEvent.click(view.container.querySelectorAll<HTMLButtonElement>(".definition-plan-anchor button")[0]!);
  expect(openInitiativePlan).toHaveBeenCalledWith("initiative:draft", "version:one");
  expect(openProjectAnchor).not.toHaveBeenCalled();
  expect(open).not.toHaveBeenCalled();
  await userEvent.click(view.container.querySelectorAll<HTMLButtonElement>(".definition-plan-anchor button")[1]!);
  expect(openInitiativePlan).toHaveBeenLastCalledWith("initiative:draft", "version:one");
});

test("已确认专项显示成员阶段与映射", async () => {
  const view = await render(<Harness onConfirm={async () => ({})} initiatives={[initiative]} />);
  const entry = view.container.querySelector<HTMLButtonElement>('[data-interaction-id="initiative:accepted"] button')!;
  expect(entry.textContent).toContain("专项");
  await userEvent.click(entry);
  const dialog = document.querySelector("dialog")!;
  expect(dialog.textContent).toContain("执行中的专项");
  expect(dialog.textContent).toContain("成员变更");
  expect(dialog.textContent).toContain("Draft");
  expect(dialog.textContent).toContain("change:a");
});

test("已确认成组的旧方案打开确切的专项方案版本", async () => {
  const openInitiativePlan = vi.fn();
  const openInitiative = vi.fn();
  const view = await render(<DefinitionPlanContext.Provider value={reader({
    openInitiativePlan, openInitiative,
  })}>
    <ProjectPlanAnchor locale="zh-CN" plan={{
      planId: "plan:a", proposalEventId: "version:a", title: "成员方案", confirmed: false,
      sourceAnchor: { assistantEventId: "event", afterPartId: "part" },
      initiative: {
        kind: "initiative", initiativeId: "initiative:accepted", title: "执行中的专项",
        versionId: "initiative-version:one",
        initiativePlanId: "initiative:revision", initiativePlanVersionId: "version:one",
      },
    }} />
  </DefinitionPlanContext.Provider>);
  await userEvent.click(view.getByRole("button", { name: "方案 · 成员方案" }));
  expect(openInitiativePlan).toHaveBeenCalledWith("initiative:revision", "version:one");
  expect(openInitiative).not.toHaveBeenCalled();
});

test("历史专项方案保持确切版本，未确认的后续版本保有自己的确认动作", async () => {
  const confirm = vi.fn(async () => ({}));
  const historical = { ...proposal.versions[0]!, confirmed: true, canConfirm: false };
  const newer = {
    ...proposal.versions[0]!, title: "后续专项目标", versionId: "version:two",
    sequence: 2, fingerprint: "initiative-plan:newer",
  };
  await render(<InitiativePlanDialogs
    opened={{ kind: "proposal", initiativeId: proposal.initiativeId, versionId: historical.versionId }}
    proposals={[{ ...proposal, versions: [historical, newer] }]} initiatives={[]} locale="zh-CN"
    onClose={() => {}} onConfirm={confirm}
  />);
  const dialog = document.querySelector("dialog")!;
  expect(dialog.querySelector("[data-initiative-version]")?.getAttribute("data-initiative-version")).toBe("version:one");
  expect(dialog.textContent).not.toContain("确认整组并创建专项");
  await userEvent.click([...dialog.querySelectorAll("button")].find(button => button.textContent === "版本 2")!);
  expect(dialog.querySelector("[data-initiative-version]")?.getAttribute("data-initiative-version")).toBe("version:two");
  await userEvent.click([...dialog.querySelectorAll("button")].find(button => button.textContent === "确认整组并创建专项")!);
  expect(confirm).toHaveBeenCalledWith({
    initiativeId: proposal.initiativeId, versionId: "version:two", fingerprint: "initiative-plan:newer",
    commandId: `${proposal.initiativeId}:version:two`,
  });
});
