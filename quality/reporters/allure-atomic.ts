import { createHash } from "node:crypto";
import { coverageForDefinitions } from "../coverage-report.ts";
import path from "node:path";
import { publishBytes } from "@sdable/node-operations/publication";
import { attachmentBudget, escapeMarkdown, readRunFile, safeMetadata } from "./report-files.ts";
import { planLabel, layerLabel } from "./report-labels.ts";

import type { BinaryLike } from "node:crypto";
import type { CaseReceipt } from "../runner/types.ts";
import type { AllureResult, AllureStatus, AtomicReportRun, ReportEvent, AttachmentPublisher, ReportAttachment } from "./types.ts";

const hash = (value: BinaryLike) => createHash("sha256").update(value).digest("hex");
const time = (value: string | null | undefined) => Number.isFinite(Date.parse(value ?? '')) ? Date.parse(value ?? '') : undefined;
const statuses = new Set(["passed", "failed", "skipped", "unimplemented", "incomplete", "environment-unavailable", "cancelled", "timed-out"]);
const projectedStatus = (value: unknown): AllureStatus => value === "passed" ? "passed" : value === "failed" ? "failed" : value === "skipped" || value === "unimplemented" ? "skipped" : "broken";
const expectedLeaf = (leaf: CaseReceipt) => leaf.status === "passed" || (leaf.status === "skipped" && leaf.expectedSkipped === true);
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export function inspectAtomicEvidence(run: AtomicReportRun, events: ReportEvent[], limitations: string[] = []) {
  const definitions = new Map(run.definitions.map(item => [item.id, item]));
  const summaries = new Map((run.results ?? []).map(item => [item.definitionId, item]));
  const terminals = events.filter(event => event.type === "run.finished");
  const ends = events.filter(event => event.type === "definition.finished");
  const terminal = terminals[0];
  const issues = [...limitations];
  if (terminals.length !== 1 || time(run.endedAt) === undefined || terminal?.outcome !== run.outcome
    || terminal?.total !== run.total || terminal?.completed !== run.completed
    || run.total !== definitions.size || run.completed !== ends.length
    || run.results.length !== definitions.size || summaries.size !== definitions.size
    || [...summaries.keys()].some(id => !definitions.has(id))) issues.push("运行摘要与终态事件不一致");
  if (!(["passed", "failed", "cancelled"].includes(run.outcome))
    || (run.outcome === "passed" && (run.completed !== run.total || run.results.some(item => item.status !== "passed")))) issues.push("运行结论与测试组结果不一致");
  const caseEvents = events.filter(event => event.type === "case.finished");
  const ids = run.caseResults.map(item => item.caseId);
  if (new Set(ids).size !== ids.length || caseEvents.length !== ids.length
    || new Set(caseEvents.map(item => item.caseId)).size !== ids.length
    || caseEvents.some(event => !ids.includes(event.caseId!))) issues.push("原子结果身份重复、缺失或与事件流不一致");
  for (const definition of run.definitions) {
    const summary = summaries.get(definition.id);
    const finished = ends.filter(event => event.definitionId === definition.id);
    const leaves = run.caseResults.filter(item => item.definitionIds?.includes(definition.id));
    if (!summary || !statuses.has(summary.status) || finished.length > 1
      || (finished.length && finished[0]!.status !== summary.status)) issues.push(`${definition.id}：测试组摘要与事件不一致`);
    if (summary?.status === "passed") {
      const steps = events.filter(event => event.type === "step.finished" && event.definitionId === definition.id);
      if (finished.length !== 1 || !leaves.length || leaves.some(leaf => !expectedLeaf(leaf))
        || steps.length !== definition.steps.length || steps.some(step => step.status !== "passed")
        || new Set(steps.map(step => step.stepIndex)).size !== definition.steps.length) issues.push(`${definition.id}：通过结论缺少完整执行依据`);
    }
    if (summary?.status === "failed" && leaves.length && !leaves.some(leaf => leaf.status === "failed")) {
      issues.push(`${definition.id}：失败结论缺少失败用例或命令步骤记录`);
    }
    if (summary?.caseCounts) {
      const actual = Object.fromEntries([...new Set(leaves.map(item => item.status))].sort().map(status => [status, leaves.filter(item => item.status === status).length]));
      const declared = Object.fromEntries(Object.entries(summary.caseCounts).sort(([a], [b]) => a.localeCompare(b)));
      if (!same(actual, declared)) issues.push(`${definition.id}：原子结果计数不一致`);
    }
  }
  return { definitions, summaries, issues };
}

export function exportAtomicResults({ run, events, limitations, directory, output, attach, basis }: { run: AtomicReportRun; events: ReportEvent[]; limitations: string[]; directory: string; output: string; attach: AttachmentPublisher; basis: unknown }) {
  const { definitions, summaries, issues } = inspectAtomicEvidence(run, events, limitations);
  limitations.push(...issues.filter(issue => !limitations.includes(issue)));
  const results: AllureResult[] = [];
  const logs = new Map<string, { attachments: ReportAttachment[]; notes: string[]; valid: boolean }>();
  const coverageAttachments = new Map<string, ReportAttachment | null>();
  const coverageAttachment = (definitionIds: string[]) => {
    const ids = [...new Set(definitionIds)].sort();
    const key = JSON.stringify(ids);
    if (!coverageAttachments.has(key)) {
      const bindings = coverageForDefinitions(run.definitions, ids);
      coverageAttachments.set(key, attach("覆盖关联（不复制结果）", JSON.stringify(bindings, null, 2), "application/json"));
    }
    return coverageAttachments.get(key);
  };
  const basisAttachment = attach("运行基础", JSON.stringify(basis, null, 2), "application/json");
  const attachmentsFor = (definitionId: string, stepIndex: number) => {
    const key = `${definitionId}:${stepIndex}`;
    if (logs.has(key)) return logs.get(key)!;
    const attachments: ReportAttachment[] = [], notes: string[] = [];
    let valid = true;
    for (const stream of ["stdout", "stderr"]) {
      const relative = `${stream}/${definitionId}-${String(stepIndex + 1).padStart(2, "0")}.log`;
      try {
        const file = readRunFile(directory, relative, attachmentBudget.perFile);
        if (file.truncated) notes.push(`${relative}：附件按报告大小上限截断，原始文件仍保留`);
        const attachment = attach(stream === "stdout" ? "标准输出（stdout）" : "标准错误（stderr）", file.text, "text/plain", relative);
        if (attachment) attachments.push(attachment);
      } catch {
        valid = false;
        notes.push(`${relative}：执行输出缺失或不在允许边界内`);
      }
    }
    const entry = { attachments, notes, valid };
    logs.set(key, entry);
    return entry;
  };
  const writeResult = (result: AllureResult) => {
    publishBytes(path.join(output, `${result.uuid}-result.json`), JSON.stringify(safeMetadata(result), null, 2), { mode: "createNew" });
    results.push(result);
  };
  for (const leaf of new Map(run.caseResults.map(item => [item.caseId, item])).values()) {
    const notes = [...issues];
    const owner = definitions.get(leaf.definitionId);
    const associated = leaf.definitionIds ?? [];
    const caseEvents = events.filter(event => event.type === "case.finished" && event.caseId === leaf.caseId);
    const event = caseEvents[0];
    const starts = events.filter(event => event.type === "step.started" && event.definitionId === leaf.definitionId && event.stepIndex === leaf.stepIndex);
    const ends = events.filter(event => event.type === "step.finished" && event.definitionId === leaf.definitionId && event.stepIndex === leaf.stepIndex);
    if (!owner || !associated.includes(leaf.definitionId) || !associated.length || new Set(associated).size !== associated.length
      || associated.some(id => !definitions.has(id)) || !owner.steps[leaf.stepIndex]
      || !statuses.has(leaf.status) || !["case", "step"].includes(leaf.granularity)
      || !Number.isInteger(leaf.attempt) || leaf.attempt < 1 || !Number.isFinite(leaf.durationMs) || leaf.durationMs < 0
      || caseEvents.length !== 1 || (["definitionId", "stepIndex", "status", "attempt", "granularity"] as const).some(key => event?.[key] !== leaf[key])
      || starts.length !== 1 || ends.length !== 1 || event?.sequence! <= starts[0]?.sequence! || event?.sequence! >= ends[0]?.sequence!
      || (leaf.expectedSkipped && leaf.status !== "skipped")) notes.push("原子结果缺少一致的身份、步骤或完成事件");
    const logs = owner && Number.isInteger(leaf.stepIndex) ? attachmentsFor(leaf.definitionId, leaf.stepIndex) : { attachments: [], notes: [], valid: false };
    const status = notes.length || !logs.valid ? "broken" : projectedStatus(leaf.status);
    notes.push(...logs.notes, ...(leaf.skipReason ? [leaf.skipReason] : []), ...(leaf.message ? [leaf.message] : []));
    const granularity = leaf.granularity === "case" ? "原子用例" : "命令步骤";
    const stableIdentity = leaf.granularity === "step"
      ? `${leaf.definitionId}:step:${leaf.stepIndex}:${leaf.attempt}`
      : leaf.caseId.slice(leaf.caseId.indexOf(":") + 1).replaceAll(`${run.material?.directory ?? directory}/`, "");
    writeResult({
      uuid: hash(`${run.runId}:${leaf.caseId}`), historyId: hash(`${leaf.framework}:${stableIdentity}`), testCaseId: hash(`${leaf.framework}:${stableIdentity}`),
      fullName: `${leaf.framework}:${leaf.caseId}`, name: `${leaf.title}${leaf.granularity === "step" ? "［命令步骤］" : ""}`,
      description: escapeMarkdown(`执行粒度：${granularity}\n关联测试组：${associated.join(", ")}\n尝试：${leaf.attempt}\n原始状态：${leaf.status}${leaf.expectedSkipped ? "（框架声明忽略，未计为通过）" : ""}\n${notes.join("\n")}`),
      status, stage: "finished", start: time(event?.time) === undefined ? undefined : time(event!.time)! - leaf.durationMs, stop: time(event?.time),
      statusDetails: { message: notes.join("\n") || undefined },
      labels: [{ name: "parentSuite", value: planLabel(run.planId) }, { name: "suite", value: layerLabel(owner?.layer ?? "unknown") }, { name: "subSuite", value: granularity }, { name: "framework", value: leaf.framework }, ...associated.map(value => ({ name: "tag", value }))],
      parameters: [{ name: "尝试", value: String(leaf.attempt) }, { name: "源文件", value: leaf.source ?? "未提供" }, { name: "材料", value: run.artifactDigest ?? "缺失", excluded: true }],
      attachments: [...logs.attachments, basisAttachment, coverageAttachment(associated.filter(id => definitions.has(id)))].filter((attachment): attachment is NonNullable<typeof attachment> => Boolean(attachment)),
    });
  }
  for (const definition of run.definitions.filter(item => !run.caseResults.some(leaf => leaf.definitionIds?.includes(item.id)))) {
    const summary = summaries.get(definition.id);
    const notes = [...issues, summary?.reason ?? "没有原子或命令执行记录；不构成通过证据"];
    writeResult({ uuid: hash(`${run.runId}:unexecuted:${definition.id}`), historyId: hash(`unexecuted:${definition.id}`), testCaseId: hash(`unexecuted:${definition.id}`),
      fullName: `sdable.unexecuted.${definition.id}`, name: `${definition.title}［未执行状态］`, status: issues.length || summary?.status === "passed" ? "broken" : projectedStatus(summary?.status), stage: "finished",
      description: escapeMarkdown(`执行粒度：测试组状态，没有创建原子用例。\n原始状态：${summary?.status ?? "缺失"}\n${notes.join("\n")}`),
      statusDetails: { message: notes.join("\n") }, labels: [{ name: "parentSuite", value: planLabel(run.planId) }, { name: "subSuite", value: "未执行状态" }], attachments: [],
    });
  }
  return { run, results, limitations };
}
