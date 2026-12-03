import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { AgentEventPage, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { AgentInteractionRequest } from "../../apps/desktop/src/types/agentInteraction.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import { evaluate, invoke, session, waitPreparation, safeText } from "./native-webdriver.ts";

type AgentTurnEventPage = { sessionId: string; turnId: string; page: AgentEventPage };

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
  async function showConversation() {
    await invoke(endpoint, webSessionId, "set_global_setup_guide_completed", { completed: true });
    await evaluate(endpoint, webSessionId, "setTimeout(() => location.reload(), 25); return true;");
    let selected = false;
    let probeFailed = false;
    try {
      await playwrightExpect.poll(async () => {
        try {
      selected = await evaluate<boolean>(endpoint, webSessionId, `
        const project = [...document.querySelectorAll('.project-item')].find(node => node.querySelector('small')?.textContent === arguments[0]);
        if (project) project.click();
        const item = [...document.querySelectorAll('.global-work-item')].find(node => node.textContent.includes(arguments[1]));
        if (item) { item.click(); return true; } return false;
      `, [project.sourcePath, agentSession.title ?? agentSession.id]);
          return selected;
        } catch (error) { probeFailed = true; throw error; }
      }, { timeout: 30_000, intervals: [250] }).toBe(true);
    } catch (error) {
      if (probeFailed) throw error;
    }
    if (!selected) gaps.push("原生聊天入口未定位，不能把IPC读取当成原生聊天渲染证明。");
    return selected;
  }
  try {
    context.phase("facts-first-real-turn");
    const firstId = randomUUID();
    const started = await invoke<{ session: AgentSession }>(endpoint, webSessionId, "start_and_send_agent_message", {
      projectId: project.id, sessionSpace: "changes", subject: null, trigger: "changeNewSession", adapter: "codex", ...selection,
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
      observations.lateAnswer = await invoke(endpoint, webSessionId, "process_session_interaction", { projectId: project.id, requestId: durable.requestId, response, continueSession: false, outputLocale: "zh-CN" });
    } else gaps.push("真实Codex未产生预期持久问题；迟答与来源关联未验证。");
    save();
    context.phase("facts-followup-real-turn");
    const secondId = randomUUID();
    await invoke(endpoint, webSessionId, "send_agent_message", { sessionId: agentSession.id, turnId: secondId, ...selection,
      serviceTier: null, images: [], outputLocale: "zh-CN", permissionMode: "requestApproval", messageSource: "composer",
      content: "继续本临时会话；若上下文包含刚才验收问题的已保存回答，只按实际内容说明。若当前工具确实支持原生request_user_input或ACP elicitation，请用原生临时表单问一个非敏感选择；不得用sdable_request_user_input代替原生请求。若不支持，直接说明限制。不要写文件、修改权限或生成方案，随后结束。",
    }, 240_000);
    const second = await ended(secondId);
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
    const refreshed = await invoke<AgentTurnEventPage>(endpoint, webSessionId, "read_agent_turn_events", { sessionId: agentSession.id, turnId: firstId, limit: 1 });
    observations.exactTurnRefresh = refreshed;
    assert.equal(refreshed.turnId, firstId); assert.equal(refreshed.sessionId, agentSession.id);
    for (const event of refreshed.page.messages) {
      if (event.providerTurnId) assert.equal(event.providerTurnId, first.providerTurnId);
    }
    const turnsAfter = await invoke<AgentTurn[]>(endpoint, webSessionId, "list_agent_turns", { sessionId: agentSession.id });
    assert.deepEqual(turnsAfter, turnsBefore, "历史读取改变了Core执行事实");
    gaps.push("原生请求只读取目标Turn及未发送Prompt仍需结合Provider请求日志核对；仅IPC回读范围不能单独证明。");
    const selected = await showConversation();
    if (selected) {
      const readDisplay = () => evaluate<{ messages: { id: string | null; eventId: string | null }[]; timeValues: unknown[] }>(endpoint, webSessionId, `return {
        observedAt: Date.now(), messages: [...document.querySelectorAll('[data-reading-message]')].map(node => ({id:node.getAttribute('data-reading-message'),eventId:node.getAttribute('data-turn-output'),text:node.textContent})),
        timeBlocks: [...document.querySelectorAll('.assistant-turn-time')].map(node => ({text:node.textContent,rect:node.getBoundingClientRect().toJSON()})),
        timeValues: [...document.querySelectorAll('.assistant-turn-time__value')].map(node => ({text:node.textContent,dateTime:node.getAttribute('datetime'),rect:node.getBoundingClientRect().toJSON()})),
        failureIcons: [...document.querySelectorAll('.session-message-queue__failure > summary')].map(node => ({label:node.getAttribute('aria-label'),rect:node.getBoundingClientRect().toJSON()})),
        recoveryLabels: [...document.querySelectorAll('[role=status]')].map(node => node.textContent),
      };`);
      const expectedMessages = new Set(page.messages.map(message => message.eventId));
      let display = await readDisplay();
      const hasCurrentMessage = () => display.messages.some(message => expectedMessages.has(message.id ?? "") || expectedMessages.has(message.eventId ?? ""));
      let probeFailed = false;
      try {
        await playwrightExpect.poll(async () => {
          try { display = await readDisplay(); }
          catch (error) { probeFailed = true; throw error; }
          return hasCurrentMessage() && display.timeValues.length > 0;
        }, { timeout: 1500, intervals: [100] }).toBe(true);
      } catch (error) {
        if (probeFailed) throw error;
      }
      observations.nativeDisplay = display;
      if (!hasCurrentMessage()) gaps.push("未在原生聊天 DOM 观察到当前会话已回读消息，不能把旧会话内容当作本次渲染证据。");
      if (!display.messages.length) gaps.push("实际聊天DOM未匹配任何消息；原生聊天渲染未验证。");
      if (!display.timeValues.length) gaps.push("实际聊天DOM未匹配任何时间值；原生时间块展示未验证。");
      observations.nativeCapture = await context.capture("native-facts-conversation");
      gaps.push("已保存原生DOM查询结果与截图调用结果；每轮唯一时间块、格式与原生时间数值的逐项视觉比对仍需审阅有效观察。");
    }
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
    await invoke(endpoint, webSessionId, "send_agent_message", { sessionId: agentSession.id, turnId: thirdId, ...selection, serviceTier: null,
      images: [], outputLocale: "zh-CN", permissionMode: "requestApproval", messageSource: "composer", content: "这是隔离App重启后的同一会话。只根据实际恢复上下文简述先前README读取结果，不调用新工具，不修改文件或治理状态，然后结束。" }, 240_000);
    observations.continuedAfterRestart = await ended(thirdId);
    save();
    return { boundary: "真实Codex、隔离原生App及生产IPC；观察与未验证范围分别记录", status: gaps.length ? "partial" : "observed", observations, gaps };
  } catch (error) { observations.failure = safeText(error); save(); throw error; }
}
