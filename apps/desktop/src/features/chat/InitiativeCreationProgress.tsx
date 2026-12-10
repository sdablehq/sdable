import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { toAppResponseError } from "../../lib/errors";
import { locales, type Locale } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import type {
  InitiativeConfirmationMemberProgress, InitiativeConfirmationProgress, InitiativeConfirmationStage,
} from "../../types/session";
import { ExecutionContent } from "../actions/ExecutionContent";

export type InitiativeProgressRead = (input: {
  commandId: string; initiativeId: string; versionId: string;
}) => Promise<InitiativeConfirmationProgress>;

const stages: InitiativeConfirmationStage[] = ["prepareBaseline", "createMembers", "associate"];

const copy = {
  "zh-CN": {
    title: "创建专项", prepareBaseline: "准备基线", createMembers: "创建成员", associate: "建立关联",
    completed: "已完成", failed: "未完成", running: "进行中…", waiting: "等待处理",
    pending: "等待", inProgress: "进行中", done: "已完成", memberFailed: "未完成",
    existing: "待关联", skipped: "已跳过", openCanvas: "打开专项画布", details: "详情", collapse: "收起",
    completedCount: (done: number, total: number) => `已完成新 Plan ${done} / ${total}`,
    readFailed: "读取专项创建进度失败",
  },
  "en-US": {
    title: "Create initiative", prepareBaseline: "Prepare baseline", createMembers: "Create members",
    associate: "Associate", completed: "Completed", failed: "Unfinished", running: "In progress…",
    waiting: "Awaiting action", pending: "Waiting", inProgress: "In progress", done: "Completed",
    memberFailed: "Unfinished", existing: "To associate", skipped: "Skipped",
    openCanvas: "Open initiative canvas", details: "Details", collapse: "Hide",
    completedCount: (done: number, total: number) => `${done} / ${total} new Plans completed`,
    readFailed: "The initiative creation progress could not be read",
  },
} as const;

function memberStatusLabel(member: InitiativeConfirmationMemberProgress, locale: Locale) {
  const c = copy[locale];
  switch (member.status) {
    case "pending": return c.pending;
    case "running": return c.inProgress;
    case "completed": return c.done;
    case "failed": return c.memberFailed;
    case "existing": return c.existing;
    case "skipped": return c.skipped;
  }
}

function currentStep(action: ActionExecution | null | undefined, locale: Locale) {
  if (!action) return null;
  const failed = action.steps.find(step => step.status === "failed");
  const active = action.steps.find(step => step.status === "active");
  const settled = [...action.steps].reverse().find(step => step.status !== "pending");
  const step = failed ?? active ?? settled;
  if (!step) return null;
  const known = locales[locale].actionExecutionStepLabel(step.key);
  return known !== step.key ? known : step.label ?? null;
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
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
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
  const activeIndex = progress ? stages.indexOf(progress.stage) : 0;
  const error = operationError ?? readError;
  const initiative = progress?.initiative ?? null;
  return <ProgressDialog title={c.title} closeLabel={locales[locale].close} busy={!completed && !failed}
    status={status} onClose={onClose}
    actions={completed && <ActionButton purpose="advance" onClick={() => onOpenCanvas(initiative?.initiativeId ?? initiativeId)}>
      {c.openCanvas}
    </ActionButton>}>
    <ol className="initiative-creation__stages">
      {stages.map((stage, index) => <li key={stage}
        data-state={progress?.stage === "completed" || index < activeIndex ? "done"
          : index === activeIndex ? "active" : "pending"}>
        <span>{c[stage]}</span>
      </li>)}
    </ol>
    {progress && <p className="initiative-creation__count" role="status">
      {c.completedCount(progress.completedNewPlans, progress.totalNewPlans)}
    </p>}
    {progress && <ul className="initiative-creation__members">
      {progress.members.map(member => {
        const step = currentStep(member.action, locale);
        const open = expanded[member.memberKey] === true;
        const hasDetails = !!member.action && member.action.steps.length > 0;
        return <li key={member.memberKey} data-status={member.status}>
          <div className="initiative-creation__member-heading">
            <strong>{member.title ?? member.memberKey}</strong>
            <span className="initiative-creation__member-status" role="status">{memberStatusLabel(member, locale)}</span>
            {step && <small>{step}</small>}
            {hasDetails && <ActionButton purpose="assist" onClick={() =>
              setExpanded(current => ({ ...current, [member.memberKey]: !open }))}>
              {open ? c.collapse : c.details}
            </ActionButton>}
          </div>
          {open && member.action && <ExecutionContent execution={member.action} locale={locale}
            orientation="vertical" groupParallel={false} showOutputs={false} />}
          {member.error != null && <ErrorProjection
            error={toAppResponseError(member.error, locales[locale].unknownError)} locale={locale} />}
        </li>;
      })}
    </ul>}
    {completed && initiative && <section className="initiative-creation__result">
      <strong>{initiative.title}</strong>
    </section>}
    {error != null && <ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />}
    {!progress && !error && <p role="status">{c.waiting}</p>}
  </ProgressDialog>;
}
