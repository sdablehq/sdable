import type { ChangeProjection } from "../../../apps/desktop/src/types/projection";
import { beforeAll } from "vitest";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance";
import { sessionRealtimeSnapshot } from "../../fixtures/data/session-realtime";
import { intentFixture } from "../../fixtures/data/intent";
import { test, type InstallScenarioPageIpc } from "../../fixtures/tauri/scenario-page-ipc.ts";
import { expect } from "@playwright/test";
import { inject } from "vitest";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import { agentSessionFixture, agentTurnFixture } from "../../fixtures/data/domain-data";
import { installProjectWindowFixture } from "../application/fixtures/projectWindowFixture";

test.override("actionTimeout", 5000);
const server = { url: inject("uiApplicationUrl") };
let url: string;
beforeAll(async () => {
  url = `${server.url}?scenario=evidence-long`;
});

async function install(page: import("@playwright/test").Page, installScenarioPageIpc: InstallScenarioPageIpc, empty = false, agentReady = true, stage: "Draft" | "Running" = "Draft", withServices = false, recovery = false, visualRequirements = false, locale: "en-US" | "zh-CN" = "en-US", derivedRequirements = false, activeDiscussion = false, agents?: { source: "codex" | "cursor"; target: "codex" | "cursor" }, measureWindow = false, withReference = false) {
  const nativeWindow = activeDiscussion || measureWindow ? await installProjectWindowFixture(page, installScenarioPageIpc, { locale }) : undefined;
  const session = agentSessionFixture({ id: "session:independent", projectId: "project:evidence-long", adapter: agents?.source ?? "codex", status: "connected", trigger: "changesNewSession", title: "Independent running discussion", model: "model" });
  const turn = agentTurnFixture({ id: "turn:independent", sessionId: session.id, eventId: "event:independent", status: "running", phase: "streaming" });
  await installScenarioPageIpc(page, ({measureWindow, withReference, empty, agentReady, stage, withServices, recovery, visualRequirements, locale, derivedRequirements, intents, snapshot, activeDiscussion, session, turn, agents}) => {
    localStorage.setItem("sdable.locale", locale);
    (window as any).commands=[];
    let prepared = false;
    let playing = false;
    let cleared=empty;
    let currentRef="main";
    let revision=7;
    const transcript = { messages: [], governanceEvents: [], messageRevisions: {}, historySnapshotGeneration: 1,
      beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceReadThroughSequence: null,
      definitionSaveCommands: [], definitionSaveResults: [] };
    if (activeDiscussion) (window as any).startIndependentTurn = async () => {
      await window.scenarioPageIpc.emit("sdable-agent-session-established", { session, streamSessionId: session.id, page: transcript, eventCount: 0 });
      await window.scenarioPageIpc.emit("sdable-agent-turn-started", { session, sessionId: session.id, streamSessionId: session.id, startedAtMs: turn.startedAtMs });
    };
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      (window as any).commands.push({command,args});
      if (command === "get_change_summary_sync_revisions" || command === "read_empty_initiatives") return [];
      if (measureWindow) {
        if (command === "get_application_configuration") return { ...await fallback(command, args) as object, previewEnabled: true };
        if (command === "read_change_delete_impact") return null;
        if (command === "get_work_round_control") return { changeId: args.changeId, playing, updatedAtMs: 1 };
        if (command === "set_work_round_playback") {
          playing = args.playing;
          return { changeId: args.changeId, playing, updatedAtMs: 2 };
        }
        if (command === "set_change_prepared") {
          prepared = args.marked;
          return { changeId: args.changeId, marked: prepared, revision: args.expectedMarkerRevision + 1 };
        }
      }
      if (command === "get_managed_card_markers") return {
        prepared: prepared ? [{ changeId: "change:evidence-long", marked: true, revision: 1 }] : [], merged: [],
      };
      if (command === "query_change_counts") return args.queries.map((query: { stage?: string }) => {
        const count = !query.stage || stage === query.stage ? 1 : 0;
        return { matchedCount: count, totalCount: count };
      });
      if (command === "read_session_realtime_snapshot") return {
        ...snapshot, changeId: args.changeId ?? null, sessionId: args.sessionId ?? null,
        activity: activeDiscussion ? [{ sessionId: session.id, active: true }] : [],
      };
      if(command==="get_agent_catalog" && agentReady && agents) {
        const entries=Object.fromEntries(["codex","cursor"].map(adapter=>[adapter,{adapter,needsRefresh:false,
          models:[{id:"model",name:"Model",isDefault:true,inputModalities: ["text"], imageInput: { accepted: false, reason: null },supportedReasoningEfforts:[],defaultReasoningEffort:null,supportedServiceTiers:[],defaultServiceTier:null}],
          probe:{id:adapter,name:adapter==="codex"?"Codex":"Cursor",state:"ready",chatCapable:true}}]));
        return { entries, definitions:[], permissionModes:{codex:["requestApproval","approveForMe","fullAccess"],cursor:["requestApproval","fullAccess"]},
          configurationTests:{codex:{state:"passed"},cursor:{state:"passed"}},modelDiscovery:{codex:{state:"ready"},cursor:{state:"ready"}},
          connectionStates:{codex:"connected",cursor:"connected"},connectionDetails:{},conversationAvailable:{codex:true,cursor:true} };
      }
      if(command==="get_agent_catalog" && agentReady) return {
        entries:{codex:{adapter:"codex",needsRefresh:false,models:[{id:"model",name:"Model",isDefault:true,inputModalities: ["text"], imageInput: { accepted: false, reason: null },supportedReasoningEfforts:[],defaultReasoningEffort:null,supportedServiceTiers:[],defaultServiceTier:null}],probe:{id:"codex",name:"Codex",state:"ready",chatCapable:true}}},
        definitions:[],permissionModes:{codex:["requestApproval"]},configurationTests:{codex:{state:"passed"}},modelDiscovery:{codex:{state:"ready"}},connectionStates:{codex:"connected"},connectionDetails:{},conversationAvailable:{codex:true}
      };
      if(command==="get_agent_intents" && agentReady) return intents;
      if(command==="get_agent_configuration" && agentReady) return {runtimeSelections:{},authenticationSelections:{},customAgents:[]};
      if ((activeDiscussion || measureWindow) && command.startsWith("plugin:window|")) {
        return (window as any).windowFixtureInvoke(command.split("|")[1], JSON.parse(JSON.stringify(args)));
      }
      if (activeDiscussion) {

        if (["get_startup_diagnostics", "get_agent_interaction", "get_change_interactions"].includes(command)) return [];
        if (command === "list_agent_turns") return args.sessionId === session.id ? [turn] : [];
        if (command === "mark_agent_session_read") return session;
        if (command === "get_project_session_page") return {
          sessions: [{ session }], activeSessionIds: [session.id], nextCursor: null,
        };
        if (command === "get_session_navigation_projection") return {
          session, activeTurn: true, eventCount: 0, unreadCount: 0, sessionViews: [],
        };
        if (command === "list_agent_events") return transcript;
        if (command === "get_preview_runtime_status") return { services: [], operating: false, hasStartTargets: false, configurationChanged: false, execution: null,
          previewContext: { availability: "unavailable", reason: "No Preview in this controlled discussion case", diagnostic: null, services: [], projectServices: [], selection: null } };
      }

      const original = { version: "home-v2", manifest: "pinned" };
      if (withReference && command === "read_exploration" && args.query?.kind === "artifact" && args.query.version === original.version) {
        return args.query.mode === "metadata"
          ? { id: original.version, manifest: original.manifest, title: "首页布局", number: 2, kind: "document", entry: "layout.md", available: true, created: 1798090980000 }
          : { files: [{ path: "layout.md", content: "# 首页布局\n\n最新变更显示在项目名称下方，保留筛选条件。" }], workspace: [] };
      }
      async function readProjection(projectId: string, changeId: string) {
        const base = await fallback("get_change_projection", { projectId, changeId }) as ChangeProjection;
        const projection = structuredClone(base);
        projection.change = {
          ...projection.change,
          revision, stage, destinationRef: currentRef,
          title: "Intent and OpenSpec",
          description: "User vision remains across branches.",
          executionState: "idle", attemptId: null, frozenDefinition: null,
          definitionDocuments: empty ? null : {
            proposal: "## Why\n\nMake the workflow clear.",
            design: "## Decisions\n\nReuse the existing state owner.",
            tasks: "## Implementation\n\n- [ ] Verify the new flow",
            specs: [{ capability: "workflow", content: "## MODIFIED Requirements\n\n### Requirement: Keep intent\n\nSystem SHALL preserve user intent.\n\n#### Scenario: Switch branch\n\n- **WHEN** the branch changes\n- **THEN** retain Description\n\n## REMOVED Requirements\n\n### Requirement: Old flow\n\n**Reason**: replaced" }],
          },
          specImpacts: cleared ? [] : [{ key: "workflow/spec", title: "Workflow", kind: "modified" }],
          requirements: [],
          definitionFingerprint: cleared ? null : "recorded",
        };
        if (withReference) {
          if (projection.change.definitionDocuments) {
            projection.change.definitionDocuments.references = [{ original, requirements: ["保留筛选条件"] }];
          } else projection.change.draftOriginals = [original];
        }
        if (visualRequirements) {
          projection.change.requirements = ["Keep the complete card surface", "Preserve the second boundary"].map((content, index) => ({
            id: `visual-${index + 1}`, changeId, spec: "workflow", operation: "added",
            contentFingerprint: `fixture:visual-${index + 1}`, kind: "visualResult", content, scenarios: [],
          }));
        } else if (derivedRequirements && !cleared) {
          projection.change.requirements = [{
            id: "requirement:keep-intent", changeId, spec: "workflow", operation: "modified", kind: "openSpec",
            content: "System SHALL preserve user intent.", scenarios: ["Switch branch retains Description"],
            contentFingerprint: "fixture:keep-intent",
          }];
        }
        if (derivedRequirements) {
          projection.change.requirementKeys = projection.change.requirements.map(item => item.id);
          (window as any).branchSnapshot = structuredClone(projection.change);
        }
        projection.attempt = null;
        projection.state = stage === "Draft"
          ? { stage: "draft", activity: recovery ? "recoverablePreparation" : "editable" }
          : { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] };
        if (measureWindow) {
          projection.capabilities.delete = { status: "allowed" };
          projection.capabilities.remove = { status: "notApplicable" };
          if (stage === "Running") projection.change.executionState = "active";
          else projection.capabilities.approveAndRun = { status: "allowed" };
        }
        projection.capabilities.editDraft = { status: "allowed" };
        return projection;
      }

      if(command==="query_changes") {
        const projection = await readProjection(args.projectId, "change:evidence-long");
        const query = args.query;
        const matches = (!query.stage || stage === query.stage) && stage !== query.excludeStage;
        const items = matches ? [{ change: projection.change, workRound: null }] : [];
        return {items,nextCursor:null,matchedCount:items.length,totalCount:items.length,version:"fixture:"+revision,page:query.page};
      }
      if(command==="start_and_send_agent_message") return new Promise(()=>{});
      if(command==="list_project_services") return withServices ? [{id:"service:test", name:"Test service"}] : [];
      if(command==="get_project_service_readiness") return withServices ? [{serviceId:"service:test", ready:true, checks:[]}] : [];
      if(command==="get_change_runtime_selection") return null;
      if(command==="get_agent_interaction" || command==="get_change_interactions" || command==="list_action_executions") return [];
      if (command === "update_change_draft") {
        cleared = true;
        currentRef = args.destinationRef;
        revision++;
        const projection = await readProjection(args.projectId, args.changeId);
        return projection.change;
      }
      if (command === "inspect_project_git") return ["main","develop"];
      if (command === "get_change_projection") return readProjection(args.projectId, args.changeId);
      return fallback(command, args);
    });
  },{measureWindow, withReference, empty, agentReady, stage, withServices, recovery, visualRequirements, locale, derivedRequirements,
    snapshot: sessionRealtimeSnapshot(), intents: intentFixture({agent:agents?.target ?? "codex",model:"model",reasoningEffort:null,serviceTier:null,managedExecutionPermission:"requestApproval"}), activeDiscussion, session, turn, agents});
  return nativeWindow;
}

async function openPlan(page: import("@playwright/test").Page, locale: "en-US" | "zh-CN" = "en-US") {
  await page.goto(url);
  await page.getByRole("button",{name:locales[locale].board,exact:true}).click();
  await page.locator(".board-card").filter({hasText:"Intent and OpenSpec"}).click();
  await page.getByRole("tab",{name:locale==="zh-CN"?"定义":"Definition",exact:true}).click();
}

test("Description stays visible while OpenSpec tabs show the complete authoritative documents",async({page, installScenarioPageIpc, outputPath })=>{
  const errors:string[]=[];page.on("pageerror",e=>errors.push(e.stack ?? e.message));
  await install(page, installScenarioPageIpc);await openPlan(page);
  if (process.env.VITE_CAPTURE_EXPLORATION) await page.screenshot({path: ".test-results/desk-definition.png"});
  const panel=page.locator(".change-openspec");
  await expect(page.locator(".draft-section-title-group")).toContainText("Description");
  await expect(panel.getByRole("heading", { name: "Complete plan", exact: true })).toBeVisible();
  await expect(panel.getByRole("tab")).toHaveText(["Proposal","Design","Specs","Tasks"]);
  await expect(panel.getByRole("tabpanel")).toContainText("Make the workflow clear.");
  const outerSize = await panel.locator(".change-openspec__title").evaluate(node => parseFloat(getComputedStyle(node).fontSize));
  expect(await panel.getByRole("tabpanel").locator("h2").evaluate(node => parseFloat(getComputedStyle(node).fontSize))).toBeLessThan(outerSize);
  expect(await panel.getByRole("tabpanel").evaluate(node => getComputedStyle(node).backgroundColor)).not.toBe(await page.locator(".stage-book__page").evaluate(node => getComputedStyle(node).backgroundColor));
  await panel.getByRole("tab",{name:"Design",exact:true}).click();
  await expect(panel.getByRole("tabpanel")).toContainText("Reuse the existing state owner.");
  await panel.getByRole("tab",{name:"Design",exact:true}).press("ArrowRight");
  await expect(panel.getByRole("tab",{name:"Specs",exact:true})).toBeFocused();
  const disclosure = panel.locator("details");
  const summary = disclosure.locator("summary");
  const document = disclosure.locator(".change-openspec__spec-document");
  await expect(disclosure).not.toHaveAttribute("open", "");
  await expect(document).not.toBeVisible();
  const beforeToggle = await page.evaluate(() => (window as any).commands.length);
  await summary.click();
  await expect(document).toBeVisible();
  const bounds = await panel.getByRole("tabpanel").boundingBox();
  const documentBounds = await document.boundingBox();
  expect(documentBounds!.x - bounds!.x).toBe(16);
  expect(bounds!.width - documentBounds!.width).toBe(32);
  for (const heading of await document.locator("h1, h2, h3, h4, h5, h6").all()) {
    expect(await heading.evaluate(node => parseFloat(getComputedStyle(node).fontSize))).toBeLessThan(outerSize);
  }
  await summary.press("Enter");
  await expect(document).not.toBeVisible();
  await summary.press("Space");
  await expect(document).toBeVisible();
  expect(await page.evaluate(() => (window as any).commands.length)).toBe(beforeToggle);
  await expect(panel.getByRole("tabpanel")).toContainText("Scenario: Switch branch");
  await expect(panel.getByRole("tabpanel")).toContainText("REMOVED Requirements");
  await panel.getByRole("tab",{name:"Tasks",exact:true}).click();
  await expect(panel.getByRole("tabpanel")).toContainText("Verify the new flow");
  await expect(page.getByText("User vision remains across branches.",{exact:true})).toBeVisible();
  expect(await page.evaluate(()=>(window as any).commands.filter((v:any)=>v.command==="update_change_draft"))).toEqual([]);
  expect(errors).toEqual([]);
  await page.screenshot({ path: outputPath("change-description-openspec.png"), fullPage: true });
});

test("missing OpenSpec keeps Description and does not invent an empty validated plan",async({ page, installScenarioPageIpc, outputPath })=>{
  await install(page, installScenarioPageIpc,true);await openPlan(page);
  await expect(page.getByText("User vision remains across branches.",{exact:true})).toBeVisible();
  await expect(page.getByRole("heading", { name: "Complete plan", exact: true })).toBeVisible();
  await expect(page.locator(".change-openspec .document-tabs")).toHaveCount(0);
  await expect(page.locator(".change-openspec").getByRole("tab")).toHaveCount(0);
  const header = await page.locator(".change-openspec__heading").boundingBox();
  const status = await page.locator(".change-openspec .draft-plan-status").boundingBox();
  expect(status!.y - header!.y - header!.height).toBeCloseTo(8, 0);
  await page.screenshot({path: outputPath("empty-openspec-expanded.png")});

});

for (const locale of ["en-US", "zh-CN"] as const) test(`branch confirmation names the whole OpenSpec impact and cancellation never writes (${locale})`,async({ page, installScenarioPageIpc, outputPath })=>{
  const t=locales[locale];
  await install(page, installScenarioPageIpc,false,true,"Draft",false,false,false,locale,true);await openPlan(page,locale);
  await page.getByRole("tab",{name:locale==="zh-CN"?"定义":"Definition",exact:true}).click();
  const target=page.locator(".change-definition-context .draft-description-field").filter({hasText:t.targetRef});
  const readState=()=>page.evaluate(()=>{
    const {description,definitionDocuments,destinationRef,requirements,requirementKeys,specImpacts,definitionFingerprint}=(window as any).branchSnapshot;
    return {description,definitionDocuments,destinationRef,requirements,requirementKeys,specImpacts,definitionFingerprint};
  });
  const planTitle = locale === "zh-CN" ? "调整方案" : "Adjust plan";
  async function expectAdjustPlan() {
    const button = page.locator(".change-plan-flow").getByRole("button", { name: planTitle, exact: true });
    await expect(button.locator(":scope > *")).toHaveCount(0);
    await button.click();
    const planDialog = page.getByRole("dialog", { name: planTitle });
    await expect(planDialog).toBeVisible();
    await planDialog.getByRole("button", { name: t.cancel, exact: true }).click();
  }
  const initial=await readState();
  expect(initial.requirements).toHaveLength(1);
  expect(initial.requirements[0].kind).toBe("openSpec");
  expect(initial.requirementKeys).toEqual([initial.requirements[0].id]);
  expect(initial.definitionFingerprint).toBe("recorded");
  async function propose() {
    await target.getByRole("button",{name:t.edit,exact:true}).click();
    await page.getByRole("combobox",{name:t.targetRef}).selectOption("develop");
    await target.getByRole("button",{name:t.saveDraft,exact:true}).click();
  }
  await propose();
  const dialog=page.getByRole("dialog",{name:t.confirmBranchChange});
  await expect(dialog).toContainText(locale === "zh-CN" ? "变更描述和旧方案会保留" : "keeps the change description and the previous plan");
  await expect(dialog).toContainText(locale === "zh-CN" ? "旧方案将不再适用" : "The previous plan will no longer apply");
  await expect(dialog).toContainText(locale === "zh-CN" ? "从中提取的验收项会清空" : "the requirements taken from it will be cleared");
  await dialog.getByRole("button",{name:t.cancel,exact:true}).click();
  expect(await page.evaluate(()=>(window as any).commands.filter((v:any)=>v.command==="update_change_draft"))).toEqual([]);
  await expect(target.locator(".draft-description-field__value")).toHaveText("main");
  expect(await readState()).toEqual(initial);
  await expectAdjustPlan();
  await propose();await dialog.getByRole("button",{name:t.confirmBranchChange,exact:true}).click();
  await expect.poll(()=>page.evaluate(()=>(window as any).commands.filter((v:any)=>v.command==="update_change_draft").length)).toBe(1);
  const args=await page.evaluate(()=>(window as any).commands.find((v:any)=>v.command==="update_change_draft").args);
  expect(args.description).toBe("User vision remains across branches.");
  expect(args.destinationRef).toBe("develop");
  expect(args).not.toHaveProperty("story");expect(args).not.toHaveProperty("contract");
  await expect.poll(async()=>(await readState()).definitionFingerprint).toBeNull();
  const confirmed=await readState();
  expect(confirmed.description).toBe(initial.description);
  expect(confirmed.definitionDocuments).toEqual(initial.definitionDocuments);
  expect(confirmed.destinationRef).toBe("develop");
  expect(confirmed.requirements).toEqual([]);
  expect(confirmed.requirementKeys).toEqual([]);
  expect(confirmed.specImpacts).toEqual([]);
  await page.getByRole("tab",{name:locale==="zh-CN"?"定义":"Definition",exact:true}).click();
  await expect(page.getByText("User vision remains across branches.",{exact:true})).toBeVisible();
  await expect(page.locator(".change-openspec .document-tabs")).toBeVisible();
  await expect(page.getByText("Make the workflow clear.", {exact:true})).toBeVisible();
  await expectAdjustPlan();
  const indicator = page.locator(".change-openspec__title .tooltip-icon");
  await indicator.hover();
  await expect(page.getByRole("heading", { name: locale === "zh-CN" ? /^完整方案/ : /^Complete plan/ })).toBeVisible();
  await expect(page.locator(".tooltip-icon__popup")).toContainText(locale === "zh-CN" ? "这份方案与当前输入不一致" : "This plan no longer matches the current inputs");
  await expect(page.locator(".tooltip-icon__popup")).toBeVisible();
  await page.mouse.move(0, 0);
  await expect(page.locator(".tooltip-icon__popup")).toBeHidden();
  await page.locator(".change-plan-flow").getByRole("button", { name: planTitle, exact: true }).focus();
  await page.keyboard.press("Shift+Tab");
  await expect(indicator).toBeFocused();
  await expect(page.locator(".tooltip-icon__popup")).toBeVisible();
  await page.screenshot({path:outputPath("outdated-openspec.png")});
});

test("plan refinement cancels without sending and submits the requested direction", async ({page, installScenarioPageIpc}) => {
  await install(page, installScenarioPageIpc, true); await openPlan(page);
  const action = page.locator(".change-plan-flow__action");
  const dialog = page.getByRole("dialog", { name: "Generate plan" });
  const requests = () => page.evaluate(() => (window as any).commands.filter((item: any) => item.command === "start_and_send_agent_message"));
  await action.click();
  const direction = dialog.getByRole("textbox", { name: "Direction (optional)" });
  await expect(direction).toBeFocused();
  await direction.fill("Discard this direction");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(action).toBeFocused();
  expect(await requests()).toEqual([]);

  await action.click();
  await expect(direction).toHaveValue("");
  const custom = "Focus on the error states.\nKeep the scope small.";
  await direction.fill(custom);
  expect(await requests()).toEqual([]);
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.locator(".assistant-composer textarea")).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).commands.filter((v:any) => v.command === "start_and_send_agent_message").length)).toBe(1);
  const sent = await page.evaluate(() => (window as any).commands.find((v:any) => v.command === "start_and_send_agent_message").args);
  expect(sent.messageSource).toBe("sdable");
  await expect(page.locator(".assistant-message__user-bubble--command")).toContainText("Refine the plan");
  await expect(page.locator(".assistant-message__user-bubble--command .sdable-brand-mark")).toBeVisible();
  expect(sent.content).toBe(`${locales["en-US"].refinePlanInitialMessage}\n\nRequested changes\n\n${custom}`);
  await expect(page.locator(".assistant-message__user-bubble--command")).toContainText("Keep the scope small.");
  expect(sent.trigger).toBe("refinePlan");
  expect(sent.adapter).toBeNull();
  expect(await page.evaluate(() => (window as any).commands.filter((v:any) => /^(approve_and_run_change|revise_running_definition)$/.test(v.command)))).toEqual([]);
});

test("refinement with a whitespace-only direction sends the original default request", async ({page, installScenarioPageIpc}) => {
  await install(page, installScenarioPageIpc);
  await openPlan(page);
  await page.locator(".change-plan-flow__action").click();
  const dialog = page.getByRole("dialog", { name: "Adjust plan" });
  await dialog.getByRole("textbox").fill("  \n  ");
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect.poll(() => page.evaluate(() => (window as any).commands
    .filter((item: any) => item.command === "start_and_send_agent_message")
    .map((item: any) => item.args.content))).toEqual([locales["en-US"].refinePlanInitialMessage]);
});

test("unavailable Agent intent disables refinement and does not animate the target", async ({page, installScenarioPageIpc}) => {
  await install(page, installScenarioPageIpc, true, false); await openPlan(page);
  const action=page.locator(".change-plan-flow__action");
  await expect(action).toBeDisabled();
  await action.hover();
  await expect.poll(()=>page.locator(".change-openspec__title").evaluate(node=>getComputedStyle(node).animationName)).toBe("none");
});

for (const agents of [undefined, {source:"codex",target:"cursor"}, {source:"cursor",target:"codex"}] as const) {
test(`a selected independent running discussion does not disable refinement of a Draft Change${agents ? ` (${agents.source} to ${agents.target})` : ""}`, async ({page, installScenarioPageIpc}) => {
  const nativeWindow = await install(page, installScenarioPageIpc, true, true, "Draft", false, false, false, "en-US", false, true, agents);
  await page.goto(url);
  await expect(page.locator(".board-shell")).toBeVisible();
  await nativeWindow!.settled();
  await nativeWindow!.manualSize(1400, 900);
  const independent = page.locator(".global-work-item").filter({ hasText: "Independent running discussion" });
  const drawer = page.locator("[data-conversations-trigger]");
  await drawer.click();
  await expect(independent.locator(".global-work-item__running")).toBeVisible();
  await independent.click();
  await page.evaluate(() => (window as any).startIndependentTurn());
  await expect(page.locator(".assistant-composer")).toBeVisible();
  if (agents) await expect(page.locator(".assistant-composer")).toContainText(agents.source === "codex" ? locales["en-US"].agentPermissionApproveForMe : locales["en-US"].agentPermissionRequestApproval);
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.locator(".board-card").filter({ hasText: "Intent and OpenSpec" }).click();
  await page.getByRole("tab", { name: "Definition", exact: true }).click();
  await drawer.click();
  await expect(independent.locator(".global-work-item__running")).toBeVisible();
  await page.keyboard.press("Escape");
  const action = page.locator(".change-plan-flow__action");
  await expect(action).toBeEnabled();
  await action.click();
  const dialog = page.getByRole("dialog", { name: "Generate plan" });
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect.poll(() => page.evaluate(() => (window as any).commands.filter((item: any) => item.command === "start_and_send_agent_message").length)).toBe(1);
  const sent = await page.evaluate(() => (window as any).commands.find((item: any) => item.command === "start_and_send_agent_message").args);
  expect(sent).toMatchObject({ projectId: "project:evidence-long", trigger: "refinePlan", adapter: null, model: null, subject: { kind: "change", changeId: "change:evidence-long" },
    content: locales["en-US"].refinePlanInitialMessage,
    permissionMode: agents?.target === "codex" ? "approveForMe" : "requestApproval" });
  await expect(page.locator(".assistant-message__user-bubble--command")).toContainText("Refine the plan");
  expect(await page.evaluate(() => (window as any).commands.filter((item: any) => ["send_agent_message", "stop_agent_turn", "approve_and_run_change", "confirm_definition_review"].includes(item.command)))).toEqual([]);
});
}

for (const stage of ["Draft", "Running"] as const) {
  test(`${stage} description edits in place with matching width and icon decisions`, async ({page, installScenarioPageIpc, outputPath}) => {
    await install(page, installScenarioPageIpc, false, true, stage); await openPlan(page);
    const description = page.locator(".draft-description-field__description");
    await page.locator(".change-workspaces__view:visible").evaluate(el => Promise.all(el.getAnimations().map(a => a.finished)));
    const before = await description.boundingBox();
    const heading = page.locator(".draft-plan-heading");
    await heading.getByRole("button", {name: stage === "Draft" ? "Edit" : "Edit Description", exact: true}).click();
    const editor = page.locator(".draft-description-field__editor .line-numbered-textarea");
    await expect(editor).toBeVisible();
    await expect(description).toHaveCount(0);
    const after = await editor.boundingBox();
    if (stage === "Draft") await expect(page.getByRole("button", {name: "Add references"})).toHaveCount(0);
    expect(Math.abs(before!.x - after!.x)).toBeLessThan(1);
    expect(Math.abs(before!.y - after!.y)).toBeLessThan(1);
    expect(Math.abs(before!.width - after!.width)).toBeLessThan(1);
    const actions = heading.locator(".edit-decision-group button");
    await expect(actions).toHaveCount(2);
    await editor.getByRole("textbox").fill("Unsaved description");
    await page.screenshot({path: outputPath(`description-edit-${stage}.png`)});
    await heading.getByRole("button", {name: stage === "Draft" ? "Cancel" : locales["en-US"].definitionCancelEdit, exact: true}).click();
    await expect(description).toHaveText("User vision remains across branches.");
    expect(await page.evaluate(() => (window as any).commands.filter((item: any) => ["update_change_draft", "revise_running_definition"].includes(item.command)))).toEqual([]);
  });
}

test("workspace rail toggles return focus on Escape", async ({ page, installScenarioPageIpc }) => {
  await install(page, installScenarioPageIpc); await openPlan(page);
  await page.setViewportSize({width:900,height:850});
  await expect(page.locator(".chat-session-rail")).not.toBeVisible();
  const rightToggle = page.locator("[data-conversations-trigger]");
  await rightToggle.click();
  await expect(page.locator(".chat-session-rail")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(rightToggle).toBeFocused();
  await expect(page.locator(".chat-session-rail")).not.toBeVisible();
  await page.setViewportSize({width:380,height:850});
  const leftToggle = page.locator(".desk-toggle");
  await expect(page.locator(".desk-level")).not.toBeVisible();
  await leftToggle.click();
  await expect(page.locator(".desk-level")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(leftToggle).toBeFocused();
  await page.setViewportSize({width:1400,height:850});
  await expect(page.locator(".desk-level")).toBeVisible();
  await expect(page.locator(".chat-session-rail")).toBeHidden();
  await expect(leftToggle).toHaveAttribute("aria-expanded", "true");
  await expect(rightToggle).toHaveAttribute("aria-expanded", "false");
});

for (const theme of ["light", "dark"] as const) for (const custom of [false, true]) test(`production ${theme} ${custom ? "custom" : "default"} cards preserve roles through hover`, async ({page, installScenarioPageIpc, outputPath }) => {
  await install(page, installScenarioPageIpc, false, true, "Draft", false, false, true);
  await page.emulateMedia({colorScheme: theme});
  if (custom) {
    const appearance = defaultAppearance();
    appearance[theme] = {accent: "#ffffff", background: theme === "light" ? "#f5eeee" : "#101820", foreground: theme === "light" ? "#221111" : "#f4f2e8", contrast: 100};
    await installScenarioPageIpc(page, value => localStorage.setItem("sdable.appearance.v1", JSON.stringify(value)), appearance);
  }
  await page.goto(url);
  await page.getByRole("button", {name: "Board", exact: true}).click();
  const boardCard = page.locator(".board-card-shell").filter({hasText: "Intent and OpenSpec"});
  const boardShadow = await boardCard.evaluate(node => getComputedStyle(node).boxShadow);
  if (theme === "dark") expect(boardShadow).toBe("none");
  else expect(boardShadow).not.toBe("none");
  const boundary = page.locator(".board-workspace-surface > .desk-edge");
  const shadow = await boundary.evaluate(node => getComputedStyle(node).boxShadow);
  expect(shadow).not.toBe("none");
  if (theme === "dark") expect(shadow).toContain("inset");
  else expect(shadow).not.toContain("inset");
  await expect(page.locator(".project-navigation")).toHaveCSS("border-right-width", "0px");
  await boardCard.hover();
  if (theme === "dark") await expect(boardCard).toHaveCSS("box-shadow", "none");
  else await expect(boardCard).not.toHaveCSS("box-shadow", boardShadow);
  await page.locator(".board-main__header h1").hover();
  await expect(boardCard).toHaveCSS("box-shadow", boardShadow);

  await page.screenshot({path: outputPath(`visual-system/board-${theme}-${custom ? "custom" : "default"}.png`)});
  await boardCard.locator(".board-card").click();
  await page.getByRole("tab", {name: "Requirements & review", exact: true}).click();
  const units = page.locator(".requirement-proof-list > .requirement-proof");
  await expect(units).toHaveCount(2);
  const card = page.locator(".stage-book__page");
  const surface = await card.evaluate(node => ({background: getComputedStyle(node).backgroundColor, shadow: getComputedStyle(node).boxShadow}));
  for (const selector of [".stage-book__tabs", ".detail-workspace__footer"]) {
    await expect(page.locator(selector)).toHaveCSS("background-color", surface.background);
  }
  for (const unit of await units.all()) {
    await expect(unit).toHaveCSS("background-color", surface.background);
    await expect(unit).toHaveCSS("box-shadow", surface.shadow);
    await unit.hover();
    await expect(unit).toHaveCSS("background-color", surface.background);
    await expect(unit).toHaveCSS("box-shadow", surface.shadow);
  }
  await page.screenshot({path: outputPath(`visual-system/draft-requirements-${theme}-${custom ? "custom" : "default"}.png`)});
});

test("Change creation and definition share a responsive settings column", async ({ page, installScenarioPageIpc, outputPath }) => {
  const t = locales["zh-CN"];
  await install(page, installScenarioPageIpc, false, true, "Draft", true, false, false, "zh-CN");
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
  await page.goto(url);
  await page.getByRole("button", { name: t.board, exact: true }).click();
  const checkLayout = async (name: string, main: string, settings: string) => {
    for (const width of [1280, 700]) {
      await page.setViewportSize({ width, height: 800 });
      const content = page.locator(main);
      const sidebar = page.locator(settings);
      await expect(sidebar).toBeVisible();
      await page.screenshot({ path: outputPath(`visual-system/${name}-${width}.png`) });
      const a = (await content.boundingBox())!;
      const b = (await sidebar.boundingBox())!;
      if (width === 1280) expect(b.x).toBeGreaterThanOrEqual(a.x + a.width - 1);
      else expect(b.y).toBeGreaterThanOrEqual(a.y + a.height - 1);
      expect(await sidebar.evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
    }
  };
  await page.locator(".board-draft-add").click();
  await checkLayout("create", ".change-drawer__content", ".creation-inspector");
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.locator(".board-card").filter({ hasText: "Intent and OpenSpec" }).click();
  await page.getByRole("tab", { name: "定义", exact: true }).click();
  await checkLayout("definition", ".change-definition > .draft-description-fields", ".change-definition-context");
  const sidebar = page.locator(".change-definition-context");
  await expect(sidebar.locator(".detail-principles")).toHaveText("暂无");
  await expect(sidebar.getByRole("region", { name: "参考材料" })).toContainText("暂无");
});

for (const draft of [true, false]) test(`Change sidebar opens the pinned original from ${draft ? "a draft" : "a saved plan"}`, async ({ page, installScenarioPageIpc, outputPath }) => {
  await install(page, installScenarioPageIpc, draft, true, "Draft", false, false, false, "zh-CN", false, false, undefined, false, true);
  await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1280, height: 880 });
  await openPlan(page, "zh-CN");
  const materials = page.locator(".change-definition-context").getByRole("region", { name: "参考材料" });
  await expect(materials.locator(".change-thumbnail")).toContainText("保留筛选条件");
  await expect(materials.getByRole("button", { name: "编辑参考材料" })).toHaveCount(draft ? 1 : 0);
  if (!draft) {
    await materials.getByText("关联验收项", { exact: false }).click();
    await expect(materials.getByRole("listitem")).toHaveText("保留筛选条件");
  }
  await page.screenshot({ path: outputPath(`visual-system/materials-${draft ? "draft" : "saved"}.png`) });
  await materials.getByRole("button", { name: /首页布局 定稿/ }).click();
  const reader = page.getByRole("dialog", { name: "首页布局 · V2" });
  await expect(reader).toContainText("保留筛选条件");
  await page.keyboard.press("Escape");
  await expect(reader).toHaveCount(0);
});

for (const uiSize of [12, 14]) test(`workspace aligns both edges and restores the directory and conversations at UI ${uiSize}`, async ({ page, installScenarioPageIpc, outputPath }) => {
  const locale = uiSize === 12 ? "zh-CN" : "en-US";
  const nativeWindow = await install(page, installScenarioPageIpc, false, true, "Draft", false, false, false, locale, false, false, undefined, true);
  await installScenarioPageIpc(page, value => localStorage.setItem("sdable.appearance.v1", JSON.stringify(value)),
    { ...defaultAppearance(), uiSize, reducedMotion: "on" });
  await page.goto(url);
  await expect(page.locator(".board-shell")).toBeVisible();
  await nativeWindow!.manualSize(1440, 900);
  await page.getByRole("button", { name: locales[locale].board, exact: true }).click();
  await expect(page.locator(".board-columns")).toBeVisible();
  await nativeWindow!.settled();
  await nativeWindow!.manualSize(1440, 900);
  const main = page.locator(".board-main");
  const left = page.locator(".desk-toggle");
  const right = page.locator("[data-conversations-trigger]");
  const entry = page.locator(".desk-create .chat-rail-new-session");
  const board = page.locator(".board-columns");
  await expect(page.locator(".project-window-error")).toHaveCount(0);
  await expect(board.locator(".board-card__title").first()).toHaveCSS("font-size", uiSize + "px");
  await expect(main.locator("h1")).toHaveCSS("font-size", (uiSize + 6) + "px");
  await expect(entry).toHaveCSS("height", "40px");
  const controlRadius = await entry.evaluate(node => getComputedStyle(node).getPropertyValue("--radius-control").trim());
  await expect(entry).toHaveCSS("border-radius", controlRadius);
  await expect(board.locator(".board-card-shell").first()).toHaveCSS("border-radius", "6px");
  const trackWidth = locale === "zh-CN" ? 56 : 68;
  for (const width of [3440, 1440, 1136, 1104, 960, 760]) {
    await nativeWindow!.manualSize(width, width === 3440 ? 1440 : 900);
    const expanded = width > 960;
    const nav = expanded ? Math.max(232, Math.min(268, width * .17)) + trackWidth - 56 : trackWidth;
    const content = width - nav;
    await expect(left).toHaveAttribute("aria-expanded", String(expanded));
    await expect(right).toHaveAttribute("aria-expanded", "false");
    await expect.poll(async () => Math.abs((await main.boundingBox())!.width - content)).toBeLessThan(.1);
    expect((await main.boundingBox())!.x).toBeCloseTo(nav, 1);
    const columns = (await board.boundingBox())!;
    const viewportWidth = Math.min(content - 40, 1866);
    expect(columns.width).toBeCloseTo(Math.max(viewportWidth, 1008), 1);
    const tracks = await board.locator(":scope > .board-column").evaluateAll(nodes =>
      nodes.map(node => { const { left, right, width } = node.getBoundingClientRect(); return { left, right, width }; }));
    expect(tracks.map(track => track.width)).toEqual([240, 240, 240, 240]);
    expect(tracks[0]!.left).toBe(columns.x);
    expect(tracks[3]!.right).toBeCloseTo(columns.x + columns.width, 1);
    console.info("board tracks", { uiSize, width, content, tracks });
    expect((await main.locator("h1").boundingBox())!.x).toBe(columns.x);
    const filter = (await main.locator(".board-time-filter__trigger").boundingBox())!;
    // A folded macOS sidebar reserves the traffic lights on the leading edge only.
    expect(filter.x + filter.width).toBeCloseTo(width - (content - viewportWidth) / 2, 1);
    const button = (await entry.boundingBox())!;
    expect(button.x).toBeGreaterThanOrEqual(0);
    expect(button.x + button.width).toBeLessThanOrEqual(nav + 1);
    await expect(page.locator(".chat-session-rail")).toBeHidden();
    if (width !== 1104 && width !== 1136) await page.screenshot({ path: outputPath(`layout/${uiSize}-${width}.png`) });
  }
  await right.click();
  await expect(page.locator(".chat-session-rail")).toBeVisible();
  await page.locator(".desk-dismiss").click({position:{x:16,y:100}});
  await expect(right).toBeFocused();
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(left).toHaveAttribute("aria-expanded", "true");
  await left.press("Enter");
  await expect(page.locator(".desk-level")).toBeHidden();
  await expect(main).toHaveCSS("width", (1440-trackWidth) + "px");
  await expect(entry).toBeVisible();
  await entry.click();
  const input = page.locator(".assistant-composer textarea");
  await expect(input).toBeFocused();
  await input.fill("preserve draft");
  await right.press("Space");
  await expect(page.locator(".chat-session-rail")).toBeVisible();
  await page.keyboard.press("Escape");
  await left.click();
  await expect(page.locator(".desk-level")).toBeVisible();
  await expect(input).toHaveValue("preserve draft");
  await expect(page.locator(".project-window-error")).toHaveCount(0);
  await page.locator('[data-section="ship"]').press("ArrowRight");
  await page.getByRole("button", { name: locales[locale].board, exact: true }).click();
  await board.locator(".board-card").first().click();
  await expect(page.locator(".workspace-view-back:visible")).toHaveCSS("height", "36px");
  await expect(page.locator(".workspace-view-tabs__modes button:visible").first()).toHaveCSS("height", "28px");
  await nativeWindow!.manualSize(3440, 1440);
  const back = (await page.locator(".workspace-view-back:visible").boundingBox())!;
  const end = (await page.locator(".detail-workspace__header .work-links").boundingBox())!;
  const surface = (await main.boundingBox())!;
  expect(back.x - surface.x).toBeCloseTo((surface.width - 1866) / 2, 1);
  expect(end.x + end.width).toBeCloseTo(back.x + 1866, 1);
});

test("without an available Agent the fixed entry opens Agent settings from a covered rail", async ({ page, installScenarioPageIpc }) => {
  await install(page, installScenarioPageIpc, false, false);
  await page.goto(url);
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.locator(".desk-toggle").click();
  const entry = page.locator(".chat-rail-new-session");
  await expect(entry).toHaveAccessibleName(locales["en-US"].configureAgent);
  await expect(entry).not.toHaveAttribute("data-draggable", "true");
  await entry.click();
  await expect(page.locator(".settings-frame")).toBeVisible();
  await expect(page.locator(".assistant-composer")).toHaveCount(0);
  await expect(page.locator(".board-columns")).toHaveCount(0);
});

for (const stage of ["Draft", "Running"] as const) for (const width of [700, 720, 760, 761]) {
  test(`Change header tabs, stage line and action bar at ${width}px in ${stage}`, async ({ page, installScenarioPageIpc, outputPath }) => {
    const t = locales["zh-CN"];
    const win = await install(page, installScenarioPageIpc, false, true, stage, false, false, false, "zh-CN", false, false, undefined, true);
    await page.goto(url);
    await expect(page.locator(".board-shell")).toBeVisible();
    await win!.manualSize(1440, 900);
    await page.getByRole("button", { name: t.board, exact: true }).click();
    await page.locator(".board-card").filter({ hasText: "Intent and OpenSpec" }).click();
    await page.getByRole("tab", { name: "定义", exact: true }).click();
    await win!.settled();
    await win!.manualSize(width, 800);
    const subject = { projectId: "project:evidence-long", changeId: "change:evidence-long" };
    const calls = (name: string) => page.evaluate(name => (window as any).commands
      .filter((item: { command: string }) => item.command === name).map((item: { args: object }) => item.args), name);
    const header = page.locator(".change-workspaces > .workspace-page-header:visible, .conversation-layer .chat-workspace__header:visible");
    const footer = page.locator(".detail-workspace__footer:visible");
    const hits = async (locator: import("@playwright/test").Locator) => locator.evaluate((el: HTMLElement) => {
      const { x, y, width: w, height: h } = el.getBoundingClientRect();
      const points = [[w/2, h/2], [2, h/2], [w-2, h/2], [w/2, 2], [w/2, h-2]];
      return points.map(([dx, dy]) => el.contains(document.elementFromPoint(x + dx!, y + dy!)));
    });
    const checkShell = async (view: "detail" | "chat" | "preview") => {
      if (view === "chat") {
        await expect(page.locator("main.board-main")).toHaveAttribute("inert", "");
        await expect(page.locator(".conversation-layer")).toBeVisible();
        await expect(header.getByRole("tab", { name: t.discussion, exact: true })).toHaveAttribute("aria-selected", "true");
      } else {
        await expect(page.locator(".conversation-layer")).toHaveCount(0);
        await expect(page.locator(".change-workspaces")).toHaveAttribute("data-view", view);
      }
      await expect(header.locator("h2")).toHaveText("Intent and OpenSpec");
      await expect(header.locator(".workspace-entity-title")).toBeVisible();
      await expect(header.getByRole("tab", { name: t.changeDetail, exact: true })).toBeVisible();
      const controls = header.locator("button, [role=tab]");
      expect(await controls.count()).toBeGreaterThanOrEqual(3);
      for (const item of await controls.all()) expect(await hits(item)).toEqual([true, true, true, true, true]);
      const stage = page.locator(".stage-book__chrome:visible");
      const footerVisible = page.locator(".detail-workspace__footer:visible");
      if (view === "detail") {
        await expect(stage).toHaveCount(1);
        await expect(footerVisible).toHaveCount(1);
        const geometry = await header.evaluate(node => {
          const rect = node.getBoundingClientRect();
          const next = node.parentElement!.querySelector(".stage-book__chrome")!;
          const actionBar = node.parentElement!.querySelector<HTMLElement>(".detail-workspace__footer")!;
          return { bottom: rect.bottom, nextTop: next.getBoundingClientRect().top, actionTop: actionBar.getBoundingClientRect().top, actionHit: actionBar.contains(document.elementFromPoint(actionBar.getBoundingClientRect().left + 10, actionBar.getBoundingClientRect().top + 10)) };
        });
        expect(geometry.nextTop).toBeGreaterThanOrEqual(geometry.bottom);
        expect(geometry.actionHit).toBe(true);
      } else {
        await expect(stage).toHaveCount(0);
        await expect(footerVisible).toHaveCount(0);
      }
    };
    await checkShell("detail");
    const footerButton = (name: string) => footer.getByRole("button", { name, exact: true });
    const primary = stage === "Running" ? t.workRoundPlay : t.startChange;
    for (const label of [t.deleteChange, t.newSession, primary]) {
      const item = footerButton(label);
      await expect(item).toBeEnabled();
      expect(await hits(item)).toEqual([true, true, true, true, true]);
      const box = (await item.boundingBox())!;
      const bar = (await footer.boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual(bar.y + bar.height + 1);
    }
    const order = await footer.locator("button").evaluateAll(nodes => nodes.map(node => node.getAttribute("aria-label") ?? node.getAttribute("title") ?? node.textContent ?? ""));
    expect(order.findIndex(name => name.includes(t.newSession))).toBeGreaterThanOrEqual(0);
    expect(order.findIndex(name => name.includes(t.newSession))).toBeLessThan(order.findIndex(name => name.includes(primary)));
    await page.screenshot({ path: outputPath(`toolbar/${stage}-${width}.png`) });
    const remove = footerButton(t.deleteChange);
    await remove.click();
    const dialog = page.getByRole("dialog", { name: t.deleteChangeTitle });
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: t.cancel, exact: true }).press("Enter");
    await expect(dialog).toHaveCount(0);
    await remove.press("Enter");
    await dialog.getByRole("button", { name: t.cancel, exact: true }).click();
    expect(await calls("read_change_delete_impact")).toEqual([subject, subject]);
    expect(await calls("delete_change")).toEqual([]);
    if (stage === "Running") {
      await footerButton(t.workRoundPlay).click();
      await footerButton(t.workRoundPause).press("Space");
      await expect(footerButton(t.workRoundPlay)).toBeEnabled();
      expect(await calls("set_work_round_playback")).toMatchObject([{ ...subject, playing: true }, { ...subject, playing: false }]);
    } else {
      const prepared = page.locator(".draft-plan-heading").getByRole("checkbox");
      const label = await page.locator(".draft-plan-heading .prepared-control__label").boundingBox();
      const help = await page.locator(".draft-plan-heading > .tooltip-icon").boundingBox();
      expect(Math.min(help!.width, help!.height)).toBeGreaterThanOrEqual(24);
      expect(help!.x).toBeGreaterThanOrEqual(label!.x + label!.width);
      expect(Math.abs(help!.y + help!.height / 2 - label!.y - label!.height / 2)).toBeLessThan(1);
      await page.locator(".draft-plan-heading .prepared-control__box").click();
      await expect(prepared).toBeChecked();
      await prepared.press("Space");
      await expect(prepared).not.toBeChecked();
      expect(await calls("set_change_prepared")).toMatchObject([{ ...subject, marked: true }, { ...subject, marked: false }]);
      expect(await calls("set_work_round_playback")).toEqual([]);
    }
    await footerButton(t.newSession).click();
    await checkShell("chat");
    const composer = page.locator(".assistant-composer textarea:visible");
    await expect(composer).toBeFocused();
    await composer.fill(`subject ${stage} ${width}`);
    for (const selector of ["[data-conversations-trigger]", ".desk-toggle"]) {
      const trigger = page.locator(selector);
      await trigger.click();
      await expect(trigger).toHaveAttribute("aria-expanded", "true");
      await page.keyboard.press("Escape");
      await expect(trigger).toHaveAttribute("aria-expanded", "false");
      await expect(trigger).toBeFocused();
      await expect(composer).toHaveValue(`subject ${stage} ${width}`);
      await checkShell("chat");
    }
    expect(await calls("start_and_send_agent_message")).toEqual([]);
    await composer.fill("subject receipt");
    await composer.press("Enter");
    await expect.poll(() => calls("start_and_send_agent_message")).toMatchObject([{
      projectId: subject.projectId, trigger: "changeNewSession", subject: { kind: "change", changeId: subject.changeId },
    }]);
    await header.getByRole("tab", { name: t.preview }).click();
    await checkShell("preview");
  });
}
