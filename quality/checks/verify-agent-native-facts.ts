import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { AgentEventPage, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { AgentInteractionRequest } from "../../apps/desktop/src/types/agentInteraction.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import { enqueueNativeMessage, evaluate, reloadNativeDocument, invoke, session, waitPreparation, safeText } from "./native-webdriver.ts";

type AgentTurnEventPage = { sessionId: string; turnId: string; page: AgentEventPage };

export async function openNativeConversation(endpoint: string, id: string, project: Project, sessionId: string) {
  // The acknowledged session may not have its final title until the first turn settles.
  const sessions = await invoke<AgentSession[]>(endpoint, id, "list_agent_sessions", { projectId: project.id, sessionId });
  const target = sessions.find(item => item.id === sessionId);
  assert.ok(target, "Saved conversation is missing from the project");
  await invoke(endpoint, id, "set_global_setup_guide_completed", { completed: true });
  await reloadNativeDocument(endpoint, id);
  async function select(script: string, args: unknown[], message: string) {
    await playwrightExpect.poll(() => evaluate<boolean>(endpoint, id, script, args),
      { timeout: 30_000, intervals: [250], message }).toBe(true);
  }
  await select(`
    const project = [...document.querySelectorAll('.project-item')].find(node => node.querySelector('small')?.textContent === arguments[0]);
    if (!project || project.disabled) return false;
    project.click();
    return true;`, [project.sourcePath], "Open the isolated project");
  await select(`
    const trigger = document.querySelector('[data-conversations-trigger]');
    if (!trigger || trigger.disabled || document.querySelector('.project-opening-dialog')) return false;
    if (trigger.getAttribute('aria-expanded') !== 'true') trigger.click();
    return true;`, [], "Open the conversation drawer");
  await select(`
    const items = [...document.querySelectorAll('.desk-drawer .session-rail-panel:not([inert]) .global-work-item')];
    const matches = items.filter(node => node.querySelector('.global-work-item__title')?.textContent === arguments[0]);
    const item = arguments[0] ? (matches.length === 1 && matches[0]) : (items.length === 1 && items[0]);
    if (!item || item.disabled) return false;
    item.click();
    return true;`, [target.title], "Open the saved conversation");
}

export async function verifyNativeDisplay(endpoint: string, id: string, turns: AgentTurn[]) {
  const expected = [...turns].sort((a, b) => a.startedAtMs - b.startedAtMs);
  assert.ok(expected.length > 0);
  const times = expected.flatMap(turn => {
    assert.ok(turn.providerTurns?.length, "Missing native timing records for " + turn.id);
    return turn.providerTurns.map(native => {
      const ms = native.durationMs ?? (native.startedAtMs !== null && native.completedAtMs !== null
        ? native.completedAtMs - native.startedAtMs : null);
      assert.ok(ms !== null && Number.isFinite(ms) && ms >= 0, "Missing native duration for " + turn.id);
      const seconds = Math.floor(ms / 1000);
      const duration = [seconds >= 3600 && Math.floor(seconds / 3600) + "h",
        seconds >= 60 && Math.floor(seconds / 60) % 60 + "m", seconds % 60 + "s"].filter(Boolean).join(" ");
      return { turnId: turn.id, eventId: turn.eventId, dateTime: "PT" + ms / 1000 + "S", duration };
    });
  });
  // A virtualized message may only have real content after it scrolls into view.
  for (const turn of expected) {
    await playwrightExpect.poll(() => evaluate<boolean>(endpoint, id, `
      const root = document.querySelector('.chat-workspace');
      if (!root) return false;
      const header = [...root.querySelectorAll('[data-turn-header]')].find(node => node.dataset.turnHeader === arguments[0]);
      header?.scrollIntoView({block:'center'});
      return [...root.querySelectorAll('[data-reading-message]:not([data-window-placeholder])')].some(node =>
        (node.dataset.readingMessage === arguments[1] || node.dataset.turnOutput === arguments[1])
        && node.getBoundingClientRect().height > 0 && node.textContent.trim().length > 0);
    `, [turn.id, turn.eventId]), { timeout: 30_000, intervals: [200], message: "Missing output for " + turn.id }).toBe(true);
  }
  type TimeValue = { turnId: string | null; eventId: string | null; text: string; dateTime: string | null };
  const read = () => evaluate<{ timeBlocks: unknown[]; timeValues: TimeValue[] }>(endpoint, id, `
    const all = selector => [...document.querySelectorAll('.chat-workspace ' + selector)];
    return {
      observedAt: Date.now(),
      messages: all('[data-reading-message]:not([data-window-placeholder])').map(node =>
        ({id: node.dataset.readingMessage, eventId: node.dataset.turnOutput, text: node.textContent})),
      timeBlocks: all('.assistant-turn-time').map(node => ({text: node.textContent, rect: node.getBoundingClientRect().toJSON()})),
      timeValues: all('.assistant-turn-time__value').map(node => ({
        turnId: node.closest('[data-turn-header]')?.dataset.turnHeader ?? null,
        eventId: node.closest('[data-turn-output]')?.dataset.turnOutput ?? null,
        text: node.textContent, dateTime: node.getAttribute('datetime'), rect: node.getBoundingClientRect().toJSON(),
      })),
      failureIcons: all('.session-message-queue__failure > summary').map(node => ({label: node.getAttribute('aria-label'), rect: node.getBoundingClientRect().toJSON()})),
      recoveryLabels: all('[role=status]').map(node => node.textContent),
    };`);
  let display = await read();
  await playwrightExpect.poll(async () => {
    display = await read();
    return [display.timeBlocks.length, display.timeValues.length];
  }, { timeout: 30_000, intervals: [150] }).toEqual([times.length, times.length]);
  for (const [index, value] of display.timeValues.entries()) {
    const expectedTime = times[index]!;
    if (value.turnId !== null) assert.equal(value.turnId, expectedTime.turnId);
    else assert.equal(value.eventId, expectedTime.eventId);
    assert.equal(value.dateTime, expectedTime.dateTime);
    assert.ok(["用时 ", "Worked for "].some(prefix => value.text === prefix + expectedTime.duration), value.text);
  }
  return display;
}

export interface NativeFactsContext {
  endpoint: string; webSessionId: string; project: Project; temporary: string;
  selection: { model: string; reasoningEffort: string | null };
  phase: (phase: string) => void;
  restart: () => Promise<string>;
  checkIdentity: (endpoint: string, webSessionId: string) => Promise<unknown>;
  capture: (name: string) => Promise<unknown>;
}
export async function verifyAgentNativeFacts(context: NativeFactsContext) {
  let { endpoint, webSessionId } = context;
  const { project, temporary, selection } = context;
  const observations: Record<string, unknown> = {};
  const gaps: string[] = [];
  const save = () => writeFileSync(join(temporary, "native-facts-observations.json"), JSON.stringify({ observations, gaps }, null, 2));
  const read = () => invoke<AgentEventPage>(endpoint, webSessionId, "list_agent_events", { sessionId: agentSession.id, limit: 1 });
  let agentSession: AgentSession;
  const cancelledNative = new Set<string>();
  async function ended(id: string) {
    let completed!: AgentTurn;
    await playwrightExpect.poll(async () => {
      const turns = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
      const turn = turns.find(item => item.id === id);
      if (turn?.phase === "terminal") { completed = turn; return true; }
      const live = await invoke<AgentInteractionRequest[]>(endpoint, webSessionId, "get_agent_interaction", { sessionId: agentSession.id });
      for (const request of live.filter(item => !item.projectId && !item.processed && (item.payload.kind === "form" || item.payload.kind === "url"))) {
        if (cancelledNative.has(request.requestId)) continue;
        cancelledNative.add(request.requestId);
        observations[`nativeRequest:${request.requestId}`] = request;
        observations[`nativeCancel:${request.requestId}`] = await invoke(endpoint, webSessionId, "respond_agent_interaction", {
          sessionId: agentSession.id, requestId: request.requestId, response: { action: "cancel", content: null },
        }); save();
      }
      return false;
    }, { timeout: 180_000, intervals: [250], message: "Real Codex Turn did not settle within the bounded observation" }).toBe(true);
    return completed;
  }
  try {
    context.phase("facts-first-real-turn");
    const firstId = randomUUID();
    const started = await invoke<{ session: AgentSession }>(endpoint, webSessionId, "start_and_send_agent_message", {
      projectId: project.id, sessionSpace: "changes", subject: null, trigger: "changesNewSession", adapter: "codex", ...selection,
      serviceTier: null, images: [], outputLocale: "zh-CN", permissionMode: "requestApproval", turnId: firstId, messageSource: "composer",
      content: "这是隔离的会话事实验收，只访问当前临时Project。不要创建方案、Change、Definition或修改文件。先用真实文件读取工具读取当前目录中不存在的 native-facts-missing.txt，保留真实失败，再读取README.md并继续。然后使用sdable_request_user_input提出一个包含两个选项的非敏感问题（问题为‘验收选择’，选项为‘保留’、‘取消’），提交后继续总结并结束本轮。不要等待回答，不要请求执行权限或访问其他目录。",
    }, 240_000);
    agentSession = started.session;
    observations.session = { id: agentSession.id, providerSessionId: agentSession.providerSessionId };
    const first = await ended(firstId);
    observations.firstTurn = first; save();
    assert.equal(first.status, "completed", "真实失败工具之后的Turn未成功继续");
    assert.ok(first.providerTurnId, "Core Turn lacks the observed native Turn identity");
    assert.ok(first.providerTurns?.some(item => item.providerTurnId === first.providerTurnId), "Native timing scope was not retained");
    const requests = await invoke<AgentInteractionRequest[]>(endpoint, webSessionId, "get_agent_interaction", { sessionId: agentSession.id });
    observations.requestsBeforeLateAnswer = requests;
    const durable = requests.find(item => item.projectId && !item.processed && item.payload.kind === "questions");
    if (durable?.payload.kind === "questions") {
      observations.durableSourceAnchor = durable.sourceAnchor;
      if (!durable.sourceAnchor) gaps.push("真实持久提问已产生，但原工具来源锚点缺失。");
      const response = { cancelled: false, answers: Object.fromEntries(durable.payload.arguments.questions.map(question => [question.id, { answers: [question.options[0]!.label] }])) };
      const answered = await invoke<AgentInteractionRequest>(endpoint, webSessionId, "process_session_interaction", {
        projectId: project.id, requestId: durable.requestId, response, continueSession: false, outputLocale: "zh-CN",
      });
      observations.lateAnswer = answered;
      if (answered.continuation) {
        assert.ok(answered.continuation.turnId, "Late answer did not start its continuation");
        const continuation = await ended(answered.continuation.turnId);
        observations.lateAnswerTurn = continuation;
        assert.equal(continuation.status, "completed");
      }
    } else gaps.push("真实Codex未产生预期持久问题；迟答与来源关联未验证。");
    save();
    context.phase("facts-followup-real-turn");
    const secondId = randomUUID();
    await enqueueNativeMessage(endpoint, webSessionId, agentSession.id, secondId, { ...selection,
      serviceTier: null, images: [], outputLocale: "zh-CN", permissionMode: "requestApproval",
      content: "继续本临时会话；若上下文包含刚才验收问题的已保存回答，只按实际内容说明。若当前工具确实支持原生request_user_input或ACP elicitation，请用原生临时表单问一个非敏感选择；不得用sdable_request_user_input代替原生请求。若不支持，直接说明限制。不要写文件、修改权限或生成方案，随后结束。",
    });
    const second = await ended(secondId);
    assert.equal(second.status, "completed");
    observations.secondTurn = second;
    const nativeRequests = await invoke<AgentInteractionRequest[]>(endpoint, webSessionId, "get_agent_interaction", { sessionId: agentSession.id });
    observations.requestsAfterFollowup = nativeRequests;
    gaps.push("原生form/url的完整有效回答、拒绝、取消与过期组合尚未由本次真实Agent执行证明；不得用持久问题或协议fixture替代。");
    context.phase("facts-bounded-history");
    const turnsBefore = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
    const page = await read(); observations.latestPage = page;
    if (page.hasMore) {
      assert.ok(page.beforeCursor);
      observations.earlierPage = await invoke<AgentEventPage>(endpoint, webSessionId, "list_agent_events", { sessionId: agentSession.id, limit: 1, beforeCursor: page.beforeCursor });
    } else gaps.push("实际会话未产生可补页窗口；补页未执行。");
    try {
      const refreshed = await invoke<AgentTurnEventPage>(endpoint, webSessionId, "read_agent_turn_events", { sessionId: agentSession.id, turnId: firstId, limit: 1 });
      observations.exactTurnRefresh = refreshed;
      assert.equal(refreshed.turnId, firstId); assert.equal(refreshed.sessionId, agentSession.id);
      for (const event of refreshed.page.messages) {
        if (event.providerTurnId) assert.equal(event.providerTurnId, first.providerTurnId);
      }
    } catch (error) {
      if (!(error instanceof Error) || !error.message.includes("Provider does not support exact native Turn history")) throw error;
      const history = await invoke<AgentEventPage>(endpoint, webSessionId, "list_agent_events", {
        sessionId: agentSession.id, limit: 100, restoreAgentHistory: false,
      });
      const messages = history.messages.filter(event => event.providerTurnId === first.providerTurnId
        || event.providerTurns?.some(native => native.providerTurnId === first.providerTurnId));
      assert.ok(messages.length, "First provider turn is missing from the saved conversation");
      observations.localTurnMessages = messages;
      gaps.push("该连接器不支持原生单轮读取，已从 Sdable 保存的会话核对首轮来源。");
    }
    const turnsAfter = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
    assert.deepEqual(turnsAfter, turnsBefore, "历史读取改变了Core执行事实");
    gaps.push("原生请求只读取目标Turn及未发送Prompt仍需结合Provider请求日志核对；仅IPC回读范围不能单独证明。");
    context.phase("facts-native-conversation");
    await openNativeConversation(endpoint, webSessionId, project, agentSession.id);
    observations.nativeDisplay = await verifyNativeDisplay(endpoint, webSessionId, turnsAfter);
    observations.nativeCapture = await context.capture("native-facts-conversation");
    gaps.push("未单独触发明确消息提交/Turn失败，失败工具不等于失败气泡；气泡失败及永久恢复原触发的完整时序尚未验证。");
    context.phase("facts-native-restart"); save();
    endpoint = await context.restart(); webSessionId = await session(endpoint);
    observations.restartIdentity = await context.checkIdentity(endpoint, webSessionId);
    await waitPreparation(endpoint, webSessionId);
    await invoke(endpoint, webSessionId, "prepare_project", { projectId: project.id });
    await waitPreparation(endpoint, webSessionId, "get_project_preparation", { projectId: project.id });
    const turnsRestarted = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
    assert.deepEqual(turnsRestarted, turnsAfter);
    observations.restartedPage = await read(); observations.turnsEqualAfterRestart = true;
    const thirdId = randomUUID();
    await enqueueNativeMessage(endpoint, webSessionId, agentSession.id, thirdId, { ...selection, serviceTier: null,
      images: [], outputLocale: "zh-CN", permissionMode: "requestApproval", content: "这是隔离App重启后的同一会话。只根据实际恢复上下文简述先前README读取结果，不调用新工具，不修改文件或治理状态，然后结束。" });
    const continued = await ended(thirdId);
    assert.equal(continued.status, "completed");
    observations.continuedAfterRestart = continued;
    const allTurns = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
    assert.deepEqual(allTurns.filter(item => item.id !== thirdId), turnsRestarted);
    await openNativeConversation(endpoint, webSessionId, project, agentSession.id);
    observations.restartedDisplay = await verifyNativeDisplay(endpoint, webSessionId, allTurns);
    assert.deepEqual(await invoke(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id }), allTurns);
    save();
    return { boundary: "真实Codex、隔离原生App及生产IPC；观察与未验证范围分别记录", status: gaps.length ? "partial" : "observed", observations, gaps };
  } catch (error) { observations.failure = safeText(error); save(); throw error; }
}
