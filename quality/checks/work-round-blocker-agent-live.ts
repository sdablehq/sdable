import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { realpathSync } from "node:fs";
import type { Change } from "../../apps/desktop/src/types/change.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { ApproveAndRunResult } from "../../apps/desktop/src/types/runtime.ts";
import type { AgentEventPage, AgentMetadataCache } from "../../apps/desktop/src/types/session.ts";
import type { WorkRoundBlocker } from "../../apps/desktop/src/types/projection.ts";
import { sdableMcpToolName } from "../../apps/desktop/src/lib/sdableMcpTool.ts";
import { agentToolFailure } from "../../apps/desktop/src/lib/agentToolResult.ts";
import { prepareDefinitionCodex } from "./definition-agent-preparation.ts";
import { evaluate, invoke } from "./native-webdriver.ts";

type Context = Parameters<typeof prepareDefinitionCodex>[0] & {
  project: Project;
  temporary: string;
  snapshot: (name: string) => Promise<void>;
};

async function observe<T>(label: string, read: () => Promise<T | undefined>, timeout = 90_000) {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await read();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [250], message: label }).toBe(true);
  return result;
}

export async function verifyWorkRoundBlockerLive(ctx: Context) {
  assert.match(ctx.identifier, /^com\.sdable\.desktop\.definitionconfirmationtest\.[a-f0-9]{32}$/);
  const project: Project = ctx.project;
  const source = realpathSync(project.sourcePath);
  assert.ok(source.startsWith(`${realpathSync(ctx.temporary)}/`));
  const { endpoint, id } = ctx.native;
  const call = <T>(command: string, args: Record<string, unknown> = {}, timeout = 30_000) =>
    invoke<T>(endpoint, id, command, args, timeout);
  ctx.phase("work-round-blocker-discover-codex");
  await call("select_node_runtime", { command: process.execPath });
  const useSystem = process.env.SDABLE_WORK_ROUND_CODEX_RUNTIME === "system";
  const optionId = useSystem ? "codex-cli" : "codex-app";
  if (useSystem) {
    await call("use_system_agent_executable", { adapter: "codex" });
  } else {
    await call("use_codex_app_executable");
  }
  await call("check_agent_runtime", { adapter: "codex", optionId });
  const runtimeOption = await observe("Codex runtime discovery", async () => {
    const catalog = await call<AgentMetadataCache>("get_agent_catalog");
    const codex = catalog.connectionLayers?.find(layer => layer.adapter === "codex");
    if (!codex || codex.nextAction === "checking") return undefined;
    return codex.availability.options.find(option => option.id === optionId);
  });
  assert.ok(runtimeOption.available, runtimeOption.detail ?? "Selected Codex runtime is unavailable");
  ctx.save("blocker-codex-runtime.json", { id: runtimeOption.id, version: runtimeOption.version });
  const { model, selection } = await prepareDefinitionCodex(ctx);
  const intents = await call<IntentProjection>("get_agent_intents");
  await call("save_agent_intents", {
    expectedRevision: intents.configuration.revision,
    configuration: { defaultSelections: [selection], subagentModelPreference: "balanced", intents: {
      execute: { selection: null, preferSubagents: false, prompt: [
        "This is an authorized test in an isolated repository. Do not implement, edit files, request Ready or Accept, or delegate.",
        "Two decisions belong to the Human. The Definition does not choose whether legacy configuration remains readable, so the startup config loader cannot be designed. Keeping it lets existing projects start unchanged; dropping it requires an update.",
        "The Definition also leaves the export filename unset, so the export naming step cannot proceed. The choices are report.json and summary.json.",
        "Report both independent blockers in a single sdable_report_blocker tool call, in the above order. Use the tool's field descriptions. Add one separate optional paragraph of background in the first explanation. Finish after the successful tool call.",
        "If later resumed with a Human decision, report it briefly in chat and finish. This test never requests implementation or Ready.",
      ].join(" ") },
    } },
  });
  ctx.phase("work-round-blocker-live");
  const change = await call<Change>("create_change", { projectId: project.id,
    title: `Synthetic WorkRound blockers ${randomUUID()}`,
    description: "Isolated blocker display acceptance for legacy configuration and the export filename.",
    commandId: randomUUID(), outputLocale: "en-US" });
  const expectedCommit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: source, encoding: "utf8" }).trim();
  const scope = { projectId: project.id, changeId: change.id };
  const started = await call<ApproveAndRunResult>("approve_and_run_change", {
    ...scope, expectedCommit, expectedRevision: change.revision, commandId: randomUUID(), outputLocale: "en-US",
  }, 120_000);
  ctx.save("blocker-start.json", started);
  assert.ok("sessionId" in started, "Start the real Coordinator worker");
  const sessionId = started.sessionId;
  const items = await observe("two persisted real worker blockers", async () => {
    const projection = await call<{ round: { roundId: string; workerSessionId: string } | null }>("get_work_round_projection", scope);
    if (!projection.round) return undefined;
    assert.equal(projection.round.workerSessionId, sessionId);
    const rows = await call<WorkRoundBlocker[]>("get_work_round_blockers", { ...scope, roundId: projection.round.roundId });
    return rows.length === 2 ? rows : undefined;
  }, 5 * 60_000);
  ctx.save("blocker-persisted.json", { model: model.id, sessionId, items });
  const [first, second] = items;
  assert.ok(first && second);
  assert.match(first.content.title, /legacy|compatib/i);
  assert.match(first.content.explanation.split(/\r?\n\s*\r?\n/)[0]!, /startup|loader/i);
  assert.match(first.content.humanAction, /keep|retain|preserve/i);
  assert.match(first.content.humanAction, /drop|remove|stop/i);
  assert.match(second.content.humanAction, /report\.json/i);
  assert.match(second.content.humanAction, /summary\.json/i);
  assert.equal(first.originTurnId, second.originTurnId);
  const origin = await observe("original Agent tool call", async () => {
    const events = await call<AgentEventPage>("list_agent_events", { sessionId, beforeCursor: null, limit: 100, retryHistory: false });
    const reports = events.messages.flatMap(event => event.parts).filter(part => sdableMcpToolName(part) === "sdable_report_blocker");
    return reports.find(part => part.result && !agentToolFailure(part.result));
  });
  ctx.save("blocker-agent-tool-call.json", origin);
  await observe("the reporting worker releases its Turn", async () => {
    const navigation = await call<{ activeTurn: boolean }>("get_session_navigation_projection", { projectId: project.id, sessionId });
    return navigation.activeTurn ? undefined : true;
  });
  return verifyWorkRoundBlockerPresentation(ctx, model.id, items);
}

export async function verifyWorkRoundBlockerPresentation(ctx: Context, model: string, items: WorkRoundBlocker[]) {
  const { endpoint, id } = ctx.native;
  const source = realpathSync(ctx.project.sourcePath);
  const [first, second] = items;
  assert.ok(first && second);
  const changeId = first.changeId;
  const scope = { projectId: ctx.project.id, changeId };
  const call = <T>(command: string, args: Record<string, unknown>) => invoke<T>(endpoint, id, command, args);
  ctx.phase("work-round-blocker-native-summary");
  await invoke(endpoint, id, "set_global_setup_guide_completed", { completed: true });
  const documentMarker = randomUUID();
  await evaluate(endpoint, id,
    "window.__workRoundBlockerDocument=arguments[0];setTimeout(()=>location.reload(),25);return true;",
    [documentMarker]);
  await observe("reloaded project library", async () => await evaluate<boolean>(endpoint, id,
    "return window.__workRoundBlockerDocument!==arguments[0]&&document.readyState==='complete';",
    [documentMarker]) ? true : undefined);
  const projectSelector = `[...document.querySelectorAll('.project-item')].find(node=>node.querySelector('small')?.textContent===arguments[0])`;
  await observe("project library", async () => await evaluate<boolean>(endpoint, id, `return Boolean(${projectSelector});`, [source]) ? true : undefined);
  await evaluate(endpoint, id, `${projectSelector}.click();return true;`, [source]);
  const workspaceReadiness = () => evaluate<{ ready: boolean; text: string }>(endpoint, id,
    "const node=document.querySelector('.projects-shell--workspace');return {ready:!!node&&node.getAttribute('aria-hidden')!=='true'&&getComputedStyle(node).visibility==='visible',text:document.body.innerText.slice(0,4000)};");
  try {
    await observe("project workspace ready", async () => (await workspaceReadiness()).ready ? true : undefined, 45_000);
  } catch (cause) {
    ctx.save("blocker-workspace-readiness.json", await workspaceReadiness());
    throw cause;
  }
  const summarySelector = `[...document.querySelectorAll(arguments[0])].find(node=>node.title===arguments[1])`;
  const summary = (selector: string, title: string) => evaluate<string | null>(endpoint, id, `return ${summarySelector}?.textContent??null;`, [selector, title]);
  const board = await observe("Board summary names the first decision", async () =>
    (await summary(".board-card__blocker-entry", first.content.title)) || undefined);
  assert.match(board, /2 pending items|2 项待处理/);
  const rail = await observe("Rail summary names the same decision", async () =>
    (await summary(".chat-change-group__work-round", first.content.title)) || undefined);
  assert.match(rail, /2 pending items|2 项待处理/);
  ctx.save("blocker-native-summary.json", { board, rail });
  await evaluate(endpoint, id, `${summarySelector}.click();return true;`, [".board-card__blocker-entry", first.content.title]);
  const focused = await observe("direct navigation focuses the original blocker", async () =>
    (await evaluate<string | null>(endpoint, id,
      "const node=document.activeElement;return node?.matches('.work-round-blocker')&&node.closest('.change-card-surface .change-runtime-panel')?node.innerText:null;")) || undefined);
  assert.ok(focused.includes(first.content.title));
  assert.match(focused, /startup|loader/i);
  assert.match(focused, /keep|retain|preserve/i);
  await observe("Change card retains its attention state", async () =>
    await evaluate<boolean>(endpoint, id, "return !!document.querySelector('.change-detail-status[data-attention]');") ? true : undefined);
  await ctx.snapshot("work-round-blocker-pending");
  await evaluate(endpoint, id, `
    const tab=[...document.querySelectorAll('.workspace-view-tabs__modes button')].find(button=>/^(讨论|Discussion)$/.test(button.textContent.trim()));
    if(!tab||tab.disabled)throw new Error('Discussion tab unavailable');
    tab.click();
    return true;
  `);
  await observe("original report has a compact pill inside the transcript", async () =>
    await evaluate<boolean>(endpoint, id, `
      const pill=document.querySelector('.assistant-message-window .assistant-work-round-blocker-pill');
      if(!pill||pill.closest('[hidden]'))return false;
      if(pill.closest('.assistant-thread__viewport').querySelector('.work-round-blocker'))throw new Error('Full blocker in transcript');
      pill.click();
      return true;
    `) ? true : undefined);
  await observe("pill returns to the original item in the Change card", async () =>
    await evaluate<boolean>(endpoint, id,
      "const node=document.activeElement;return node?.closest('.change-card-surface .change-runtime-panel')&&node.getAttribute('aria-label')===arguments[0];",
      [first.content.title]) ? true : undefined);

  ctx.phase("work-round-blocker-native-answer");
  await evaluate(endpoint, id, `
    const node=document.activeElement, input=node.querySelector('textarea');
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set.call(input,arguments[0]);
    input.dispatchEvent(new Event('input',{bubbles:true}));
    return true;
  `, ["Keep legacy configuration"]);
  await observe("Submit response is enabled", async () =>
    await evaluate<boolean>(endpoint, id, `
      const card=[...document.querySelectorAll('.work-round-blocker')].find(node=>node.getAttribute('aria-label')===arguments[0]);
      const submit=[...(card?.querySelectorAll('button')??[])].find(button=>/Submit response|提交答复/.test(button.textContent));
      if(!submit||submit.disabled)return false;submit.click();return true;
    `, [first.content.title]) ? true : undefined);
  const after = await observe("only the selected blocker gets a decision", async () => {
    const rows = await call<WorkRoundBlocker[]>("get_work_round_blockers", { ...scope, roundId: first.roundId });
    return rows.find(item => item.id === first.id)?.decision ? rows : undefined;
  });
  assert.deepEqual(after.find(item => item.id === first.id)?.decision, { kind: "handled", resolution: "Keep legacy configuration" });
  assert.equal(after.find(item => item.id === second.id)?.decision, null);
  const remaining = await observe("Rail summary switches to the remaining item", async () =>
    (await summary(".chat-change-group__work-round", second.content.title)) || undefined);
  assert.match(remaining, /Awaiting your response|待你答复/);
  await ctx.snapshot("work-round-blocker-partially-answered");
  ctx.phase("work-round-blocker-native-runtime");
  const runtime = await observe("Runtime shows the remaining blocker", async () => {
    const value = await evaluate<string | null>(endpoint, id,
      "return document.querySelector('.change-runtime-panel .work-round-blockers.change-runtime-attention')?.innerText??null;");
    return value?.includes(second.content.title) ? value : undefined;
  });
  assert.match(runtime, /Answered|已答复/);
  assert.ok(!runtime.includes(first.content.title), "The answered blocker is collapsed");
  ctx.phase("work-round-blocker-native-stop");
  const { change } = await call<{ change: Change }>("get_change_projection", scope);
  const stopError = await call<Change>("stop_change_execution", {
    ...scope, expectedRevision: change.revision, commandId: randomUUID(),
  }).then(() => null, (error: unknown) => String(error));
  const currentRound = () => call<{ round: { roundId: string } | null }>("get_work_round_projection", scope);
  assert.equal((await currentRound()).round, null, stopError ?? "Stop must close the WorkRound");
  await observe("the unresolved blocker stays actionable after Stop", async () =>
    await evaluate<boolean>(endpoint, id, `
      const card = [...document.querySelectorAll('.work-round-blocker')].find(node => node.getAttribute('aria-label') === arguments[0]);
      return Boolean(card?.querySelector('textarea') && !card.innerText.match(/Stopped|已停止/));
    `, [second.content.title]) ? true : undefined);
  await ctx.snapshot("work-round-blocker-runtime");
  await evaluate(endpoint, id, `
    const section=document.querySelector('.change-runtime-panel .work-round-blockers');
    const ignore=[...section.querySelectorAll('button')].find(button=>/^(Ignore|忽略)$/.test(button.textContent.trim()));
    if(!ignore||ignore.disabled)throw new Error('Expected an enabled Ignore button');
    ignore.click();
    return true;
  `);
  const complete = await observe("both blocker decisions are durable", async () => {
    const rows = await call<WorkRoundBlocker[]>("get_work_round_blockers", { ...scope, roundId: first.roundId });
    return rows.every(item => item.decision) && rows.length === 2 ? rows : undefined;
  });
  assert.deepEqual(complete.find(item => item.id === second.id)?.decision, { kind: "ignored" });
  await observe("the last decision clears attention and retains both collapsed Runtime blockers", async () =>
    await evaluate<boolean>(endpoint, id,
      `const section = document.querySelector('.change-runtime-panel .work-round-blockers');
       return section?.querySelectorAll('.work-round-blocker > details:not([open])').length === 2 &&
         !section.hasAttribute('data-enter-highlight') && !document.querySelector('.change-detail-status[data-attention]');`) ? true : undefined);
  assert.equal((await currentRound()).round, null, "The saved decision must not reopen or start a WorkRound");
  const result = { model, items, board, rail, focused, after, remaining, runtime, complete, stopError };
  ctx.save("work-round-blocker-live.json", result);
  return result;
}
