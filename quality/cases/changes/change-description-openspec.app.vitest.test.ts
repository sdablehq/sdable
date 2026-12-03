import type { ChangeProjection } from "../../../apps/desktop/src/types/projection";
import { beforeAll } from "vitest";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance";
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

async function install(page: import("@playwright/test").Page, installScenarioPageIpc: InstallScenarioPageIpc, empty = false, agentReady = true, stage: "Draft" | "Running" = "Draft", withServices = false, recovery = false, visualRequirements = false, locale: "en-US" | "zh-CN" = "en-US", derivedRequirements = false, activeDiscussion = false, agents?: { source: "codex" | "cursor"; target: "codex" | "cursor" }) {
  const nativeWindow = activeDiscussion ? await installProjectWindowFixture(page, installScenarioPageIpc, { locale }) : undefined;
  const session = agentSessionFixture({ id: "session:independent", projectId: "project:evidence-long", adapter: agents?.source ?? "codex", status: "connected", trigger: "changesNewSession", title: "Independent running discussion", model: "model" });
  const turn = agentTurnFixture({ id: "turn:independent", sessionId: session.id, eventId: "event:independent", status: "running", phase: "streaming" });
  await installScenarioPageIpc(page, ({empty, agentReady, stage, withServices, recovery, visualRequirements, locale, derivedRequirements, intents, activeDiscussion, session, turn, agents}) => {
    localStorage.setItem("sdable.locale", locale);
    (window as any).commands=[];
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
      if(command==="get_agent_configuration" && agentReady) return {runtimeSelections:{},authenticationSelections:{},customAgents:[],preferredAgents:["codex"]};
      if (activeDiscussion) {
        if (command.startsWith("plugin:window|")) return (window as any).windowFixtureInvoke(command.split("|")[1], JSON.parse(JSON.stringify(args)));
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
      if(command==="get_project_service_readiness") return withServices ? [{serviceId:"service:test", ready:true, blockers:[]}] : [];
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
  },{empty, agentReady, stage, withServices, recovery, visualRequirements, locale, derivedRequirements,
    intents: intentFixture({agent:agents?.target ?? "codex",model:"model",reasoningEffort:null,serviceTier:null,managedExecutionPermission:"requestApproval"}), activeDiscussion, session, turn, agents});
  return nativeWindow;
}

async function openPlan(page: import("@playwright/test").Page, locale: "en-US" | "zh-CN" = "en-US") {
  await page.goto(url);
  await page.getByRole("button",{name:locales[locale].board,exact:true}).click();
  await page.locator(".board-card").filter({hasText:"Intent and OpenSpec"}).click();
  await page.getByRole("tab",{name:locale==="zh-CN"?"定义":"Definition",exact:true}).click();
}

test("Description stays visible while OpenSpec tabs show the complete authoritative documents",async({page, installScenarioPageIpc, outputPath })=>{
  const errors:string[]=[];page.on("pageerror",e=>errors.push(e.message));
  await install(page, installScenarioPageIpc);await openPlan(page);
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
  const title = await page.locator(".change-openspec__title").boundingBox();
  const nextSection = await page.locator(".change-definition-context").boundingBox();
  expect(nextSection!.y - title!.y - title!.height).toBeLessThanOrEqual(8);
  await page.screenshot({path: outputPath("empty-openspec-expanded.png")});

});

for (const locale of ["en-US", "zh-CN"] as const) test(`branch confirmation names the whole OpenSpec impact and cancellation never writes (${locale})`,async({ page, installScenarioPageIpc, outputPath })=>{
  const t=locales[locale];
  await install(page, installScenarioPageIpc,false,true,"Draft",false,false,false,locale,true);await openPlan(page,locale);
  await page.getByRole("tab",{name:locale==="zh-CN"?"定义":"Definition",exact:true}).click();
  const target=page.locator("details.draft-description-field").filter({hasText:t.targetRef});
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
  await expect(dialog).toContainText(locale === "zh-CN" ? "从中提取的需求会清空" : "the requirements taken from it will be cleared");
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
  await indicator.focus();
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
  await independent.click();
  await expect(independent.locator(".global-work-item__running")).toBeVisible();
  await page.evaluate(() => (window as any).startIndependentTurn());
  await expect(page.locator(".assistant-composer")).toBeVisible();
  if (agents) await expect(page.locator(".assistant-composer")).toContainText(agents.source === "codex" ? locales["en-US"].agentPermissionApproveForMe : locales["en-US"].agentPermissionRequestApproval);
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.locator(".board-card").filter({ hasText: "Intent and OpenSpec" }).click();
  await page.getByRole("tab", { name: "Definition", exact: true }).click();
  await expect(independent.locator(".global-work-item__running")).toBeVisible();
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
    const before = await description.boundingBox();
    const heading = page.locator(".draft-plan-heading");
    await heading.getByRole("button", {name: stage === "Draft" ? "Edit" : "Edit Description", exact: true}).click();
    const editor = page.locator(".draft-description-field__editor .line-numbered-textarea");
    await expect(editor).toBeVisible();
    await expect(description).toHaveCount(0);
    const after = await editor.boundingBox();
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
  const rightToggle = page.locator(".workspace-rail--right > .workspace-rail__trigger");
  await rightToggle.click();
  await expect(page.locator(".chat-session-rail")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(rightToggle).toBeFocused();
  await expect(page.locator(".chat-session-rail")).not.toBeVisible();
  await page.setViewportSize({width:380,height:850});
  const leftToggle = page.locator(".workspace-rail--left > .workspace-rail__trigger");
  await expect(page.locator(".board-nav")).not.toBeVisible();
  await leftToggle.click();
  await expect(page.locator(".board-nav")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(leftToggle).toBeFocused();
  await page.setViewportSize({width:1400,height:850});
  await expect(page.locator(".board-nav")).toBeVisible();
  await expect(page.locator(".chat-session-rail")).toBeVisible();
  await expect(leftToggle).not.toBeVisible();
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
  const navigationShadow = await page.locator(".board-nav").evaluate(node => getComputedStyle(node).boxShadow);
  if (theme === "dark") expect(navigationShadow).toBe("none");
  else expect(navigationShadow).not.toBe("none");
  await expect(page.locator(".board-nav")).toHaveCSS("border-right-width", "0px");
  await boardCard.hover();
  expect(await boardCard.evaluate(node => getComputedStyle(node).boxShadow)).toBe(boardShadow);

  await page.screenshot({path: outputPath(`visual-system/board-${theme}-${custom ? "custom" : "default"}.png`)});
  await boardCard.locator(".board-card").click();
  await page.getByRole("tab", {name: "Requirements & review", exact: true}).click();
  const units = page.locator(".requirement-proof-list > .requirement-proof");
  await expect(units).toHaveCount(2);
  const card = page.locator(".stage-book__page");
  const surface = await card.evaluate(node => ({background: getComputedStyle(node).backgroundColor, shadow: getComputedStyle(node).boxShadow}));
  for (const unit of await units.all()) {
    await expect(unit).toHaveCSS("background-color", surface.background);
    await expect(unit).toHaveCSS("box-shadow", surface.shadow);
    await unit.hover();
    await expect(unit).toHaveCSS("background-color", surface.background);
    await expect(unit).toHaveCSS("box-shadow", surface.shadow);
  }
  await page.screenshot({path: outputPath(`visual-system/draft-requirements-${theme}-${custom ? "custom" : "default"}.png`)});
});
