import type { Change } from "../../types/change";
import type { ChangeReadProjection, ChangeRuntimeView } from "../../types/projection";
import type { ChangeDetailTabId } from "./changeDetailPresentation";

const copy = {
  inconsistent: ["运行状态不一致", "Runtime state is inconsistent"],
  preparation: ["准备过程需要恢复", "Preparation needs recovery"],
  attention: ["有待处理事项", "Attention required"],
  integrating: ["正在集成", "Integrating"],
  finalizing: ["正在收尾", "Finalizing"],
  recoverable: ["验收过程需要恢复", "Acceptance needs recovery"],
} as const;

export const terminalCopy = {
  started: ["启动完成", "Started"],
  accepted: ["已完成验收", "Acceptance completed"],
  cancelled: ["已取消", "Cancelled"],
  ended: ["本次执行已结束", "Execution ended"],
} as const;
export const DETAIL_STATUS_HOLD_MS = 3000;

export function changeDetailStatus(change: Pick<Change, "definitionRevision" | "requirements">, runtime: ChangeRuntimeView | null | undefined, locale: "zh-CN" | "en-US", roundAwaitingHuman?: boolean | null, _proofRead?: ChangeReadProjection | null) {
  void change;
  void roundAwaitingHuman;
  void _proofRead;
  if (!runtime) return null;
  const zh = locale === "zh-CN";
  const state = runtime.state;
  let key: keyof typeof copy;
  let tab: ChangeDetailTabId | null = "runtime";
  if (runtime.integrity.status !== "healthy") key = "inconsistent";
  else if (state.stage === "draft") {
    if (state.activity !== "recoverablePreparation") return null;
    key = "preparation";
  } else if (state.stage === "running") {
    if (state.activity.kind === "inconsistent") key = "inconsistent";
    else if (roundAwaitingHuman ?? Boolean(state.attention)) key = "attention";
    else return null;
  } else if (state.stage === "ready") {
    if (state.acceptance.kind === "awaitingHuman") return null;
    if (state.acceptance.kind === "recoverable") key = "recoverable";
    else if (state.acceptance.kind === "integrating") key = "integrating";
    else if (state.acceptance.kind === "finalizing") key = "finalizing";
    else return null;
    tab = key === "recoverable" ? "runtime" : null;
  } else return null;

  return { text: copy[key][zh ? 0 : 1], reason: null as string | null, tab, attention: tab !== null, proof: "" };
}

export function changeDetailTerminal(previous: ChangeRuntimeView | null | undefined, current: ChangeRuntimeView | null | undefined, wasWorking?: boolean, working?: boolean): keyof typeof terminalCopy | null {
  if (!previous || !current || previous.integrity.status !== "healthy" || current.integrity.status !== "healthy") return null;
  const before = previous.state;
  const after = current.state;
  if (before.stage === "ready" && after.stage === "done") return "accepted";
  if (before.stage !== "done" && before.stage !== "cancelled" && after.stage === "cancelled") return "cancelled";
  if (before.stage !== "running" || after.stage !== "running" || before.attention || after.attention) return null;
  const beforeWorking = wasWorking ?? before.activity.kind === "executing";
  const afterWorking = working ?? after.activity.kind === "executing";
  if (!beforeWorking && afterWorking) return "started";
  if (beforeWorking && !afterWorking) return "ended";
  return null;
}
