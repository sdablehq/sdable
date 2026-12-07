import { useEffect, useId, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { DefinitionPlanDialog } from "../chat/DefinitionPlanDialog";
import { getChangeProjection, invoke } from "../../lib/desktop";
import { locales, type Locale } from "../../i18n/locales";
import type { InitiativeChangeMaterial, InitiativeCheckResult, InitiativeRecord } from "../../types/session";
import { InitiativeGraph } from "./InitiativeGraph";
import { graphChanges, graphMembers } from "./initiativeGraphState";
import "./initiative.scss";

type CleanupResult = { cleanup: { changeId: string; status: "deleted" | "retained" | "failed"; reason?: string }[] };
type CheckOperation = {
  started: number;
  finished?: number;
  result: InitiativeCheckResult | null;
  error: unknown;
};

type Props = {
  projectId?: string | undefined;
  initiativeId: string;
  locale: Locale;
  initial?: InitiativeRecord | undefined;
  open: boolean;
  onClose: () => void;
  onOpenChange?: ((changeId: string) => void | Promise<void>) | undefined;
};

export function InitiativeWorkspace({ projectId, initiativeId, locale, initial, open, onClose, onOpenChange }: Props) {
  const zh = locale === "zh-CN";
  const t = locales[locale];
  const confirmTitle = useId();
  const [record, setRecord] = useState(initial);
  const [draft, setDraft] = useState<InitiativeChangeMaterial[]>();
  const [conflict, setConflict] = useState<InitiativeRecord>();
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [reviewSave, setReviewSave] = useState(false);
  const [saveId, setSaveId] = useState<string>();
  const [prepareRequest, setPrepareRequest] = useState<{ marked: boolean; commandId: string }>();
  const [addId, setAddId] = useState("");
  const [showProgress, setShowProgress] = useState(false);
  const [operation, setOperation] = useState<CheckOperation>();
  const [matched, setMatched] = useState<InitiativeCheckResult | null>(null);
  const [previouslyChecked, setPreviouslyChecked] = useState(false);
  const [cleanup, setCleanup] = useState<InitiativeChangeMaterial[]>();
  const [cleanupResult, setCleanupResult] = useState<CleanupResult>();
  const [abandonCommand, setAbandonCommand] = useState<{ id: string; removing: boolean }>();
  const members = draft ?? record?.members ?? [];
  const graphKey = JSON.stringify(graphMembers(members));
  const writable = Boolean(projectId && record && !record.abandoned);
  const changes = record ? graphChanges(record.members, members) : [];
  const args = { projectId, initiativeId };
  const read = () => invoke<InitiativeRecord>("read_initiative_canvas", args, { reportFailure: false });
  const setPrepared = async (marked: boolean) => {
    const request = prepareRequest?.marked === marked
      ? prepareRequest
      : { marked, commandId: crypto.randomUUID() };
    setPrepareRequest(request);
    setBusy(true);
    setError(null);
    try {
      await invoke("set_initiative_prepared", { ...args, ...request }, { reportFailure: false });
      setRecord(await read());
      setPrepareRequest(undefined);
    } catch (reason) {
      setError(reason);
    } finally {
      setBusy(false);
    }
  };
  const edit = (next: InitiativeChangeMaterial[]) => {
    setDraft(next);
    setSaveId(undefined);
    setMatched(null);
  };

  useEffect(() => {
    if (open && operation && !operation.finished) setShowProgress(true);
    if (!open || !projectId || draft || cleanupResult || operation && !operation.finished) return;
    let active = true;
    void read().then(value => { if (active) setRecord(value); }, reason => { if (active) setError(reason); });
    return () => { active = false; };
  }, [open, projectId, initiativeId]);

  useEffect(() => {
    if (!open || !projectId || !record || record.abandoned || operation && !operation.finished) return;
    let active = true;
    void invoke<InitiativeCheckResult | null>("check_initiative_canvas",
      { ...args, members: graphMembers(members), readOnly: true }, { reportFailure: false })
      .then(value => {
        if (!active) return;
        setMatched(value);
        if (value) setPreviouslyChecked(true);
      }, () => { if (active) setMatched(null); });
    return () => { active = false; };
  }, [open, projectId, initiativeId, record, graphKey, operation?.started, operation?.finished]);

  const runCheck = () => {
    if (operation && !operation.finished) { setShowProgress(true); return; }
    const started = Date.now();
    setOperation({ started, result: null, error: null });
    setMatched(null);
    setShowProgress(true);
    const finish = (result: InitiativeCheckResult | null, reason: unknown) => {
      setOperation({ started, finished: Date.now(), result, error: reason });
      if (result) {
        setMatched(result);
        setPreviouslyChecked(true);
      }
    };
    void invoke<InitiativeCheckResult>("check_initiative_canvas", { ...args, members: graphMembers(members), readOnly: false },
      { reportFailure: false }).then(result => finish(result, null), reason => finish(null, reason));
  };

  const save = async () => {
    if (!record || !draft) return;
    setBusy(true);
    setError(null);
    const requestId = saveId ?? crypto.randomUUID();
    setSaveId(requestId);
    try {
      await invoke("update_initiative", {
        ...args, requestId, title: record.title, description: record.description,
        members: graphMembers(draft),
        basis: { title: record.title, description: record.description, members: graphMembers(record.members) },
      }, { reportFailure: false });
      setRecord(await read());
      setDraft(undefined);
      setSaveId(undefined);
      setConflict(undefined);
      setReviewSave(false);
    } catch (reason) {
      setError(reason);
      setReviewSave(false);
      try {
        const current = await read();
        if (current.title !== record.title || current.description !== record.description ||
            graphChanges(record.members, current.members).length) setConflict(current);
      } catch (readError) {
        setError(new AggregateError([reason, readError], zh ? "保存失败，且无法读取当前图" : "Save failed and the current graph could not be read"));
      }
    } finally {
      setBusy(false);
    }
  };

  const add = async () => {
    const id = addId.trim();
    if (!projectId || !id || members.some(member => member.changeId === id)) return;
    setBusy(true);
    setError(null);
    try {
      const { change } = await getChangeProjection(projectId, id);
      edit([...members, { changeId: id, dependsOn: [], title: change.title, description: change.description, stage: change.stage }]);
      setAddId("");
    } catch (reason) { setError(reason); }
    finally { setBusy(false); }
  };

  const prepareAbandon = async () => {
    setBusy(true);
    setError(null);
    try {
      const current = await read();
      setCleanup(current.members.filter(member => member.canCleanup));
    } catch (reason) { setError(reason); }
    finally { setBusy(false); }
  };

  const abandon = async (removing: boolean) => {
    if (!cleanup) return;
    const command = abandonCommand ?? { id: crypto.randomUUID(), removing };
    setAbandonCommand(command);
    setBusy(true);
    setError(null);
    try {
      const result = await invoke<CleanupResult>("abandon_initiative", {
        ...args, commandId: command.id, cleanup: removing ? cleanup.map(member => member.changeId) : null,
      }, { reportFailure: false });
      setCleanupResult(result);
      if (record) setRecord({ ...record, abandoned: true });
      setDraft(undefined);
      if (!removing) setCleanup([]);
      if (result.cleanup.every(item => item.status !== "failed")) setAbandonCommand(undefined);
    } catch (reason) { setError(reason); }
    finally { setBusy(false); }
  };

  if (!open) return null;
  const checkRunning = Boolean(operation && !operation.finished);
  const names = new Map([...record?.members ?? [], ...members, ...conflict?.members ?? []].map(member => [member.changeId, member.title ?? member.changeId]));
  const dependencies = (member: InitiativeChangeMaterial | undefined) => member
    ? member.dependsOn.map(id => names.get(id) ?? id).join("、") || (zh ? "无前序" : "No predecessors")
    : (zh ? "不在专项" : "Outside initiative");
  const diff = (list: ReturnType<typeof graphChanges>) => <ul>
    {list.map(({ id, previous, current }) => <li key={id}>{names.get(id) ?? id} <span>{dependencies(previous)} → {dependencies(current)}</span></li>)}
  </ul>;
  const errorView = error ? <div role="alert"><ErrorProjection error={error} fallback={t.unknownError} /></div> : null;

  return <>
    <DefinitionPlanDialog locale={locale} title={record?.title ?? initiativeId} onClose={onClose}>
      <div className="initiative-workspace" data-initiative-id={initiativeId}>
        {!record && !error && <p role="status">{t.loading}</p>}
        {!cleanup && errorView}
        {!record && error ? <ActionButton purpose="assist" onClick={() => { setError(null); void read().then(setRecord, setError); }}>{t.changePageRetry}</ActionButton> : null}
        {record && <>
          <p className="initiative-workspace__description">{record.description}</p>
          {!record.abandoned && <p role="status">{record.ready
            ? (zh ? "专项已准备" : "Initiative ready")
            : (zh ? "专项未准备" : "Initiative not ready")}</p>}
          <InitiativeGraph members={members} check={matched} stale={!matched && previouslyChecked} zh={zh} onOpen={onOpenChange ? id => { void Promise.resolve().then(() => onOpenChange(id)).catch(setError); } : undefined}
            onEdit={writable && !busy && !checkRunning ? edit : undefined} />
          {members.length === 0 && <p>{zh ? "此专项暂无成员。" : "This initiative has no members."}</p>}
          {record.mappings.length > 0 && <details><summary>{zh ? "成员映射" : "Member mappings"}</summary>
            <ul>{record.mappings.map(mapping => <li key={mapping.planId}><code>{mapping.planId}</code> → <code>{mapping.changeId}</code></li>)}</ul>
          </details>}
          {writable && <>
            <div className="initiative-workspace__actions">
              {record.canSetPrepared && <>
                <ActionButton purpose="assist" disabled={busy || Boolean(draft)}
                  onClick={() => void setPrepared(true)}>{zh ? "全部标为已准备" : "Mark all prepared"}</ActionButton>
                <ActionButton purpose="assist" disabled={busy || Boolean(draft)}
                  onClick={() => void setPrepared(false)}>{zh ? "清除全部准备标记" : "Clear all preparation marks"}</ActionButton>
              </>}
              <form onSubmit={event => { event.preventDefault(); void add(); }}>
                <input aria-label={zh ? "Change 编号" : "Change ID"} placeholder={zh ? "Change 编号" : "Change ID"}
                  value={addId} onChange={event => setAddId(event.target.value)} disabled={busy || checkRunning} />
                <ActionButton type="submit" purpose="assist" disabled={!addId.trim() || busy || checkRunning}>{zh ? "纳入 Change" : "Add Change"}</ActionButton>
              </form>
              <ActionButton purpose="assist" onClick={runCheck} disabled={busy}>
                {checkRunning ? (zh ? "查看检查进度" : "View check progress") : (zh ? "检查 Spec" : "Check Spec")}
              </ActionButton>
              {operation?.finished !== undefined && <ActionButton purpose="assist" onClick={() => setShowProgress(true)}>{zh ? "查看上次检查" : "View last check"}</ActionButton>}
              <ActionButton purpose="advance" disabled={!changes.length || busy || checkRunning || Boolean(conflict)}
                onClick={() => setReviewSave(true)}>{zh ? "保存" : "Save"}</ActionButton>
              <ActionButton purpose="destructive" disabled={busy || checkRunning} onClick={() => void prepareAbandon()}>
                {zh ? "放弃专项" : "Abandon initiative"}
              </ActionButton>
            </div>
            {conflict && <section role="alert" className="initiative-workspace__review">
              <p>{zh ? "专项已被其他操作更新，你的编辑已保留。核对当前变化后可继续编辑。" : "The initiative changed. Your edits are preserved. Review the current changes before continuing."}</p>
              {diff(graphChanges(record.members, conflict.members))}
              <ActionButton purpose="assist" onClick={() => { setRecord(conflict); setConflict(undefined); setSaveId(undefined); setError(null); }}>
                {zh ? "以当前图为基准，保留我的候选图" : "Keep my candidate against the current graph"}
              </ActionButton>
            </section>}
          </>}
        </>}
      </div>
    </DefinitionPlanDialog>
    {reviewSave && <Dialog className="initiative-confirm" labelledBy={confirmTitle} onClose={() => { if (!busy) setReviewSave(false); }}>
      <div className="confirmation-card"><h2 id={confirmTitle}>{zh ? "核对成员与直接前序变更" : "Review member and dependency changes"}</h2>
        {diff(changes)}
        <div className="confirmation-actions">
          <ActionButton purpose="assist" disabled={busy} onClick={() => setReviewSave(false)}>{t.cancel}</ActionButton>
          <ActionButton purpose="advance" busy={busy} onClick={() => void save()}>{zh ? "保存变更" : "Save changes"}</ActionButton>
        </div>
      </div>
    </Dialog>}
    {showProgress && operation && <ProgressDialog title={zh ? "专项 Spec 检查" : "Initiative Spec check"}
      context={record?.title} startedAtMs={operation.started} finishedAtMs={operation.finished} busy={checkRunning}
      closeLabel={t.close} onClose={() => setShowProgress(false)}
      status={checkRunning ? (zh ? "正在检查候选依赖图" : "Checking candidate dependencies") : undefined}>
      {operation.error != null && <div role="alert"><ErrorProjection error={operation.error} fallback={t.unknownError} /></div>}
      {operation.result && <>
        <p>{zh ? "已通过 / 冲突 / 未执行" : "Passed / conflicts / not executed"} {operation.result.progress.passed} / {operation.result.progress.conflict} / {operation.result.progress.notExecuted}</p>
        {operation.result.diagnostics?.length ? <pre>{JSON.stringify(operation.result.diagnostics, null, 2)}</pre> : null}
      </>}
    </ProgressDialog>}
    {cleanup && <Dialog className="initiative-confirm" labelledBy={confirmTitle} onClose={() => { if (!busy && !abandonCommand) { setCleanup(undefined); setCleanupResult(undefined); } }}>
      <div className="confirmation-card">
        <h2 id={confirmTitle}>{cleanupResult ? (zh ? "专项放弃结果" : "Initiative abandonment result") : (zh ? "放弃专项" : "Abandon initiative")}</h2>
        <ul>{cleanup.map(member => {
          const outcome = cleanupResult?.cleanup.find(item => item.changeId === member.changeId);
          const label = outcome?.status === "deleted" ? (zh ? "已删除" : "Deleted") : outcome?.status === "retained" ? (zh ? "已保留" : "Retained")
            : outcome?.status === "failed" ? (zh ? "清理失败" : "Cleanup failed") : null;
          return <li key={member.changeId}><code>{member.changeId}</code> {member.title} {label && <strong>{label}</strong>} {outcome?.reason}</li>;
        })}</ul>
        {errorView}
        <div className="confirmation-actions">
          {cleanupResult ? <>
            {abandonCommand && <ActionButton purpose="assist" busy={busy} onClick={() => void abandon(abandonCommand.removing)}>{t.changePageRetry}</ActionButton>}
            <ActionButton purpose="assist" disabled={busy} onClick={() => { setCleanup(undefined); setCleanupResult(undefined); setAbandonCommand(undefined); }}>{t.close}</ActionButton>
          </> : <>
            <ActionButton purpose="assist" disabled={busy || Boolean(abandonCommand)} onClick={() => setCleanup(undefined)}>{t.cancel}</ActionButton>
            <ActionButton purpose="destructive" busy={busy && abandonCommand?.removing === true}
              disabled={!cleanup.length || busy || abandonCommand?.removing === false} onClick={() => void abandon(true)}>
              {zh ? `放弃专项并删除 ${cleanup.length} 个未开工的 Change` : `Abandon and delete ${cleanup.length} unstarted Changes`}
            </ActionButton>
            <ActionButton purpose="destructive" busy={busy && abandonCommand?.removing === false}
              disabled={busy || abandonCommand?.removing === true} onClick={() => void abandon(false)}>{zh ? "放弃专项" : "Abandon initiative"}</ActionButton>
          </>}
        </div>
      </div>
    </Dialog>}
  </>;
}
