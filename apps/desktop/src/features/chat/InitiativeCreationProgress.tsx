import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { ProgressSteps, type ProgressNode } from "../../components/ui/ProgressSteps";
import { toAppResponseError } from "../../lib/errors";
import { locales, type Locale } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import type {
  InitiativeConfirmationMemberProgress, InitiativeConfirmationProgress, InitiativeConfirmationStage,
} from "../../types/session";
import { executionProgressNodes } from "../actions/ExecutionSteps";

export type InitiativeProgressRead = (input: {
  commandId: string; initiativeId: string; versionId: string;
}) => Promise<InitiativeConfirmationProgress>;

const stages: InitiativeConfirmationStage[] = ["prepareBaseline", "createMembers", "associate"];

const copy = {
  "zh-CN": {
    title: "创建专项", prepareBaseline: "准备基线", createMembers: "创建成员", associate: "建立关联",
    completed: "已完成", failed: "未完成", running: "进行中…", waiting: "等待处理",
    requesting: "已发出创建请求，正在读取进度…",
    pending: "等待", inProgress: "进行中", done: "已完成", memberFailed: "未完成",
    existing: "待关联", skipped: "已跳过", openCanvas: "打开专项画布",
    completedCount: (done: number, total: number) => `已完成新 Plan ${done} / ${total}`,
  },
  "en-US": {
    title: "Create initiative", prepareBaseline: "Prepare baseline", createMembers: "Create members",
    associate: "Associate", completed: "Completed", failed: "Unfinished", running: "In progress…",
    waiting: "Awaiting action", requesting: "The creation request was sent; reading progress…",
    pending: "Waiting", inProgress: "In progress", done: "Completed",
    memberFailed: "Unfinished", existing: "To associate", skipped: "Skipped",
    openCanvas: "Open initiative canvas",
    completedCount: (done: number, total: number) => `${done} / ${total} new Plans completed`,
  },
} as const;

function memberStatus(member: InitiativeConfirmationMemberProgress, locale: Locale): Pick<ProgressNode, "status" | "statusLabel"> {
  const c = copy[locale];
  switch (member.status) {
    case "pending": return { status: "pending", statusLabel: c.pending };
    case "running": return { status: "running", statusLabel: c.inProgress };
    case "completed": return { status: "success", statusLabel: c.done };
    case "failed": return { status: "failed", statusLabel: c.memberFailed };
    case "existing": return { status: "skipped", statusLabel: c.existing };
    case "skipped": return { status: "skipped", statusLabel: c.skipped };
  }
}

function stageStatus(index: number, activeIndex: number, completed: boolean, failed: boolean): ProgressNode["status"] {
  if (completed || index < activeIndex) return "success";
  if (index > activeIndex) return "pending";
  return failed ? "failed" : "running";
}

function stageStatusLabel(status: ProgressNode["status"], locale: Locale) {
  const c = copy[locale];
  switch (status) {
    case "success": return c.done;
    case "running": return c.running;
    case "failed": return c.failed;
    case "skipped": return c.skipped;
    default: return c.pending;
  }
}

function progressNodes(progress: InitiativeConfirmationProgress, failed: boolean, locale: Locale): { nodes: ProgressNode[]; errors: string[] } {
  const c = copy[locale];
  const completed = progress.completed;
  const activeIndex = stages.indexOf(progress.stage);
  const skippedMembers = progress.totalNewPlans === 0;
  const errors: string[] = [];
  const members: ProgressNode[] = progress.members.map(member => {
    const status = memberStatus(member, locale);
    const action: ActionExecution | null = member.action;
    const identity = member.commandId ?? member.memberKey;
    const projected = action ? executionProgressNodes({
      executionId: identity,
      steps: action.steps,
      locale,
      groupParallel: false,
      idFor: step => `${identity}:${step.key}`,
      dependencyFor: key => `${identity}:${key}`,
    }) : { items: [], errors: [] };
    const title = member.title ?? member.memberKey;
    errors.push(...projected.errors.map(error => `${title}: ${error}`));
    return {
      id: `member:${identity}`,
      title,
      ...status,
      relations: "known",
      ...(action ? { timing: {
        startedAtMs: action.startedAtMs,
        ...(action.status === "active" ? {} : { finishedAtMs: action.updatedAtMs }),
        observedAtMs: action.updatedAtMs,
      } } : {}),
      ...(member.error != null ? { diagnostic: <ErrorProjection
        error={toAppResponseError(member.error, locales[locale].unknownError)} locale={locale} /> } : {}),
      ...(projected.items.length > 0 ? { children: projected.items } : {}),
    };
  });
  const nodes: ProgressNode[] = stages.map((stage, index) => {
    const status = stage === "createMembers" && skippedMembers
      ? "skipped" : stageStatus(index, activeIndex, completed, failed);
    return {
      id: stage,
      title: c[stage],
      status,
      statusLabel: stageStatusLabel(status, locale),
      relations: "known",
      ...(index === 0 ? {} : { dependsOn: [stages[index - 1]!] }),
      ...(stage === "createMembers" ? {
        detail: <p>{c.completedCount(progress.completedNewPlans, progress.totalNewPlans)}</p>,
        ...(members.length > 0 ? { children: members } : {}),
      } : {}),
    };
  });
  return { nodes, errors };
}

export function InitiativeCreationProgress({ commandId, initiativeId, versionId, read, operationError, locale, onClose, onOpenCanvas }: {
  commandId: string;
  initiativeId: string;
  versionId: string;
  read?: InitiativeProgressRead | undefined;
  operationError?: unknown;
  locale: Locale;
  onClose: () => void;
  onOpenCanvas: (initiativeId: string) => void;
}) {
  const c = copy[locale];
  const [progress, setProgress] = useState<InitiativeConfirmationProgress | null>(null);
  const [readError, setReadError] = useState<unknown>(null);
  const readRef = useRef(read);
  readRef.current = read;
  const hasReader = read !== undefined;
  useEffect(() => {
    if (!hasReader) return;
    const readProgress = readRef.current;
    if (!readProgress) return;
    let alive = true;
    const load = () => {
      void readProgress({ commandId, initiativeId, versionId })
        .then(value => { if (alive) { setProgress(value); setReadError(null); } })
        .catch(error => { if (alive) setReadError(error); });
    };
    load();
    const timer = window.setInterval(load, 500);
    return () => { alive = false; window.clearInterval(timer); };
  }, [commandId, initiativeId, versionId, hasReader]);
  const completed = progress?.completed === true;
  const failed = !completed && (progress?.failed === true || operationError != null);
  const status = completed ? c.completed : failed ? c.failed : progress ? c.running : c.waiting;
  const initiative = progress?.initiative ?? null;
  const projected = progress ? progressNodes(progress, failed, locale) : null;
  const error = operationError ?? readError;
  return <ProgressDialog title={c.title} closeLabel={locales[locale].close} busy={!completed && !failed}
    status={status} onClose={onClose}
    actions={completed && <ActionButton purpose="advance" onClick={() => onOpenCanvas(initiative?.initiativeId ?? initiativeId)}>
      {c.openCanvas}
    </ActionButton>}>
    {projected ? <ProgressSteps identity={`${commandId}:${versionId}`} label={c.title} locale={locale}
      orientation="horizontal" items={projected.nodes} errors={projected.errors} />
      : error == null && <p role="status">{c.requesting}</p>}
    {error != null && <ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />}
  </ProgressDialog>;
}
