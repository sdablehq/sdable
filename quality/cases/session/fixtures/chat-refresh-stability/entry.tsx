import { render } from "vitest-browser-react/pure";
import { useState } from "react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
import type { SessionEvent } from "@desktop/types/session";
import { agentModelFixture, agentTurnFixture, messagePartFixture, sessionEventFixture } from "../../../../fixtures/data/domain-data.ts";
import "@desktop/styles/app.scss";
import "@desktop/styles/button-surfaces.scss";
type Controls = {
  refresh(): void; answer(): void; insert(): void; beginEarlier(): void; finishEarlier(): void;
  failEarlier(): void; failTurn(): void; recoverTurn(): void; switchSession(): void; grow(): void; run(): void;
  pendingNext(): void; splitTail(): void; noFinal(): void; final(): void; many(): void;
};
declare global { interface Window { chatRefresh: Controls; copiedText: string } }
export function mountFixture(container: HTMLElement, search: string) {
mockIPC(async command => {
  if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture",sessionId: "s", interactions: []});
  if (command === "get_agent_interaction") return [];
  if (command === "list_session_messages") return { messages: [], paused: false, error: null, steering: null, pauseReason: null };
  throw new Error(command);
}, { shouldMockEvents: true });
const message = (index: number): SessionEvent => sessionEventFixture({
  eventId: `assistant:${index}`, sequence: index + 30, kind: "assistantMessage", content: "",
  parts: [
    messagePartFixture({ id: `comment:${index}`, kind: "text", status: "complete", text: `检查 ${index}\n\n${"过程说明。".repeat(40)}`, messagePhase: "commentary" }),
    messagePartFixture({ id: `request:${index}`, kind: "toolCall", status: "complete", toolName: "mcp.sdable.sdable_request_user_input", arguments: "{}", result: "已接纳" }),
    messagePartFixture({ id: `after:${index}`, kind: "text", status: "complete", text: `继续检查 ${index}`, messagePhase: "commentary" }),
    messagePartFixture({ id: `final:${index}`, kind: "text", status: "complete", text: `答案 ${index}\n\n${"可阅读的最终结果。".repeat(30)}`, messagePhase: "finalAnswer" }),
  ],
});


function Harness() {
  const [events, setEvents] = useState(() => Array.from({ length: 16 }, (_, index) => message(index)));
  const [answered, setAnswered] = useState(false);
  const [inserted, setInserted] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [running, setRunning] = useState(false);
  const [pending, setPending] = useState(false);
  const [tail, setTail] = useState(false);
  const [session, setSession] = useState("session:fixture");
  window.chatRefresh = {
    refresh: () => setEvents(value => structuredClone(value)),
    answer: () => setAnswered(true), insert: () => setInserted(true),
    beginEarlier: () => { setLoading(true); setError(null); },
    finishEarlier: () => { setEvents(value => [...Array.from({ length: 5 }, (_, index) => message(index - 5)), ...value]); setLoading(false); },
    failEarlier: () => { setLoading(false); setError("读取更早消息失败，可重试"); },
    failTurn: () => setFailed(true), recoverTurn: () => { setFailed(false); setRunning(false); },
    switchSession: () => { setSession("session:other"); setAnswered(false); setInserted(false); setEvents([message(40)]); },
    grow: () => setEvents(value => value.map((event, index) => index === value.length - 1
      ? { ...event, parts: event.parts.map(part => part.kind === "text" && part.messagePhase === "finalAnswer" ? { ...part, text: part.text + "\n\n" + "新增输出。".repeat(80) } : part) } : event)),
    run: () => setRunning(true),
    pendingNext: () => setPending(true),
    many: () => setEvents(Array.from({ length: 45 }, (_, index) => message(index + 100))),
    splitTail: () => {
      setTail(true);
      setEvents(value => value.map((event, index) => index === value.length - 1 ? { ...event, parts: [...event.parts,
        messagePartFixture({ id: "tail-tool", kind: "toolCall", status: "complete", toolName: "Terminal", arguments: "echo done", result: "done" }),
      ] } : event));
    },
    noFinal: () => { setRunning(true); setEvents(value => value.map(event => ({ ...event, parts: event.parts.filter(part => part.messagePhase !== "finalAnswer") }))); },
    final: () => setEvents(value => value.map((event, index) => index === value.length - 1 ? message(15) : event)),
  };
  const turns = events.map(event => agentTurnFixture({ id: `turn:${event.eventId}`, sessionId: session, eventId: event.eventId,
    phase: "terminal", status: "completed", outcome: "completed", startedAtMs: 1000, finishedAtMs: 7000 }));
  const last = turns.at(-1)!;
  if (failed) Object.assign(last, { status: "failed", outcome: "failed", error: "执行失败" });
  else if (running) Object.assign(last, { phase: "streaming", status: "running", outcome: null, finishedAtMs: null });
  const response = sessionEventFixture({ eventId: "user-input:response", sequence: 50, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [
    messagePartFixture({ id: "response", kind: "text", status: "complete", text: "选择紧凑布局", arguments: JSON.stringify({ assistantEventId: "assistant:15", afterPartId: "request:15" }) }),
  ] });
  return <div style={{ height: "100vh", display: "flex", flexDirection: "column" }}>
    <AssistantThread events={events} turns={turns} turn={pending ? null : last} isRunning={running || pending} submissionPending={pending} runningStartedAtMs={Date.now()} sessionId={session}
      governanceEvents={answered ? [response] : []} composerIdentity={session} composerKey="fixture-input"
      interactionActive={false} readOnly={search !== "?compose"} modelSelectionEnabled={search === "?compose"}
      models={[agentModelFixture({ id: "test", name: "Test", inputModalities: ["text"] })]} model="test" permissionModes={["approveForMe"]}
      onSend={async () => { setPending(true); return { kind: "accepted" }; }}
      hasEarlier loadingEarlier={loading} earlierError={error}
      onLoadEarlier={async () => { await window.chatRefresh.beginEarlier(); return true; }}
      insertions={inserted || tail ? [{ id: "creation-result", anchor: { assistantEventId: "assistant:15", afterPartId: tail ? "final:15" : "after:15" }, content: <aside>已创建结果</aside> }] : []}
      renderTurnCapabilities={turn => turn && <span data-turn-capability={turn.id}>轮次操作</span>}
      emptyLabel="空会话" inputPlaceholder="输入" sendLabel="发送" planLabel="计划" toolRunningLabel="执行中" toolCompleteLabel="已完成" stopLabel="停止"
      editLabel="编辑" editCancelLabel="取消" agentLabel="Agent" reasoningEffortLabel="思考" speedLabel="速度" standardSpeedLabel="标准" fastSpeedLabel="快速"
      permissionModeLabel="权限" requestApprovalLabel="请求批准" approveForMeLabel="自动批准" fullAccessLabel="完整权限" attachmentLabel="附件" removeAttachmentLabel="删除附件" copyLabel="复制"
      agents={[]} agent="codex" onAgentChange={() => {}} permissionMode="approveForMe" onPermissionModeChange={() => {}} locale="zh-CN" />
  </div>;
}
return render(<Harness />, { container });
}
