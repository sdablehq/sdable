import { exportAtomicResults } from "./allure-atomic.ts";
import { publishBytes } from "@sdable/node-operations/publication";
import { createHash } from "node:crypto";
import { mkdirSync } from "node:fs";
import path from "node:path";
import { attachmentBudget, createReportAttachmentPublisher, escapeMarkdown, readRunFile, redactText, safeMetadata } from "./report-files.ts";

import { planLabel, layerLabel, policyLabel, capabilityLabel } from "./report-labels.ts";

import type { BinaryLike } from "node:crypto";
import type { AllureResult, AllureStep, AllureStatus, AtomicReportRun, ReportEvent, ReportRun } from "./types.ts";

const hash = (value: BinaryLike) => createHash("sha256").update(value).digest("hex");
const time = (value: string | null | undefined) => Number.isFinite(Date.parse(value ?? '')) ? Date.parse(value ?? '') : undefined;
const statusOf = (value: unknown): AllureStatus => value === "passed" ? "passed" : value === "failed" ? "failed" : "broken";

export function isFormalV1Run(run: Partial<ReportRun> | null | undefined): run is ReportRun {
  return Boolean(run && run.schemaVersion === 1 && typeof run.runId === "string"
    && Array.isArray(run.definitions) && run.definitions.length > 0
    && run.verificationBasis !== null && typeof run.verificationBasis === "object");
}

export function readReportRun(directory: string): ReportRun {
  const source = readRunFile(directory, "summary.json", 32 * 1024 * 1024);
  if (source.truncated) throw new Error("运行摘要超出可读取的大小上限");
  const run = JSON.parse(source.text) as Partial<ReportRun>;
  if (!isFormalV1Run(run)) {
    throw new Error("此运行不是正式 v1 测试记录；开发期记录已过期，原件保留。");
  }
  if (!/^[a-zA-Z0-9_-]+$/.test(run.runId)) throw new Error("运行编号无效");
  const ids = run.definitions.map(({ id }) => id);
  if (ids.some((id) => !/^[a-z][a-z0-9-]*$/.test(id)) || new Set(ids).size !== ids.length) throw new Error("测试定义编号无效");
  return run;
}

export function readReportEvents(directory: string, runId: string, limitations: string[], version: number): ReportEvent[] {
  const events: ReportEvent[] = [];
  if (version !== 1) {
    limitations.push("开发期运行事件已过期；不读取为正式 v1 证据");
    return events;
  }
  try {
    const source = readRunFile(directory, "events.jsonl", 32 * 1024 * 1024);
    if (source.truncated) limitations.push("事件流超出 32 MiB 报告读取上限");
    for (const line of source.text.trimEnd().split("\n")) {
      const event = JSON.parse(line) as ReportEvent;
      if (event.schemaVersion !== version || event.sequence !== events.length + 1 || event.runId !== runId || time(event.time) === undefined) throw new Error("事件版本、顺序、运行编号或时间戳无效");
      events.push(event);
    }
  } catch {
    limitations.push("事件流缺失、截断或无效；不完整结果不能作为通过证据");
  }
  return events;
}

export function exportAllureResults(directory: string, output: string) {
  const run = readReportRun(directory);
  mkdirSync(output, { recursive: true });
  const limitations: string[] = [];
  const events = readReportEvents(directory, run.runId, limitations, run.schemaVersion);
  const atomic = Array.isArray(run.caseResults);
  const terminal = events.findLast((event) => event.type === "run.finished");
  const countsMatch = run.total === run.definitions.length && run.completed === run.results.length
    && terminal?.total === run.total && terminal?.completed === run.completed;
  const scopeGaps = (run.scope?.missingScenarioIds?.length ?? 0) > 0 || (run.scope?.staleScenarioIds?.length ?? 0) > 0;
  const outcomeMatches = run.outcome === "passed"
    ? run.completed === run.total && run.results.every((result) => result.status === "passed") && !scopeGaps
    : run.outcome === "failed" && (run.results.some((result) => result.status === "failed") || scopeGaps);
  const complete = limitations.length === 0 && time(run.endedAt) !== undefined
    && terminal?.outcome === run.outcome && countsMatch && outcomeMatches;
  if (!atomic && !complete) limitations.push("运行缺少一致的终态记录");
  const basis = safeMetadata({ runId: run.runId, planId: run.planId, revision: run.revision, workingTreeDirty: run.workingTreeDirty, artifactDigest: run.artifactDigest ?? "不适用", verificationBasis: run.verificationBasis, scope: run.scope, executionOptions: run.executionOptions, platform: run.platform, outcome: run.outcome, limitations: run.limitations });
  const results: AllureResult[] = [];
  const attach = createReportAttachmentPublisher(output, limitations);

  if (atomic) return exportAtomicResults({ run: run as AtomicReportRun, events, limitations, directory, output, attach, basis });

  for (const definition of run.definitions) {
    const selected = events.filter((event) => event.definitionId === definition.id);
    const starts = selected.filter((event) => event.type === "definition.started");
    const ends = selected.filter((event) => event.type === "definition.finished");
    const summary = run.results.filter((result) => result.definitionId === definition.id);
    const issues = [];
    const steps: AllureStep[] = [];
    for (const event of selected.filter((item) => item.type === "step.started")) {
      const expected = definition.steps[event.stepIndex!];
      const ends = selected.filter((item) => item.type === "step.finished" && item.stepIndex === event.stepIndex);
      const end = ends[0];
      const valid = expected && event.stepIndex === steps.length && ends.length === 1 && end && end.sequence > event.sequence && time(end.time)! >= time(event.time)!;
      let status = valid ? statusOf(end.status) : "broken";
      if (!valid) issues.push(`步骤 ${event.stepIndex! + 1} 缺少一致的终态记录`);
      if (status === "passed" && end!.exitCode !== 0) { status = "broken"; issues.push("标记通过的步骤缺少退出码 0"); }
      const attachments = [];
      for (const stream of ["stdout", "stderr"]) {
        const relative = `${stream}/${definition.id}-${String(event.stepIndex! + 1).padStart(2, "0")}.log`;
        try {
          const file = readRunFile(directory, relative, attachmentBudget.perFile);
          const redacted = redactText(file.text);
          const notes = [];
          if (redacted !== file.text) notes.push("已脱敏识别到的敏感内容");
          if (file.truncated) notes.push("附件已按报告大小上限截断");
          if (notes.length) issues.push(`${relative}: ${notes.join("; ")}`);
          const attachment = attach(stream === "stdout" ? "标准输出（stdout）" : "标准错误（stderr）", `${redacted}${notes.length ? `\n[${notes.join("; ")}]\n` : ""}`, "text/plain", relative);
          if (attachment) attachments.push(attachment);
        } catch {
          status = "broken";
          issues.push(`${relative}：文件缺失、不可读或超出本次运行的允许边界`);
        }
      }
      steps.push({ name: `步骤 ${event.stepIndex! + 1}：${redactText(event.command)}`, status, stage: "finished", start: time(event.time), stop: time(end?.time), attachments,
        statusDetails: { message: status === "failed" ? `命令退出码：${end!.exitCode}` : status === "broken" ? "步骤不完整或输出缺失，请查看限制说明" : undefined },
      });
    }
    let status = statusOf(ends[0]?.status);
    if (!starts.length && !ends.length && !summary.length && complete && run.outcome !== "passed") {
      status = "skipped";
      issues.push("未执行：运行在到达此测试组前已停止");
    } else if (!complete || starts.length !== 1 || ends.length !== 1 || ends[0]!.sequence <= starts[0]!.sequence || summary.length !== 1 || summary[0]!.status !== ends[0]!.status || !steps.length || steps.some((step) => step.status === "broken") || (status === "passed" && (steps.length !== definition.steps.length || steps.some((step) => step.status !== "passed")))) {
      status = "broken";
      issues.push("测试组结果不完整或不一致，不能作为通过证据");
    }
    const coverage = definition.coverage ?? [];
    const coverageText = coverage.map((item) => item.type === "openspec-scenario"
      ? `${capabilityLabel(item.capability)} → ${item.requirement} → ${item.scenario}`
      : `工程策略：${policyLabel(item.policy)}`).join("\n");
    const notes = [...(run.limitations ?? []), ...limitations, ...issues];
    const result: AllureResult = {
      uuid: hash(`${run.runId}:${definition.id}`),
      historyId: hash(`sdable-definition:${definition.id}`),
      testCaseId: hash(`sdable-definition:${definition.id}`),
      fullName: `sdable.definition.${definition.id}`,
      name: `${definition.title}［测试组］`,
      description: escapeMarkdown(`执行粒度：测试组（Definition）及其命令步骤，不是原子用例。覆盖关联不代表每个场景已被独立验证。\n\n运行编号：${run.runId}\n测试计划：${planLabel(run.planId)}\nGit 版本：${run.revision}\n工作区包含未提交改动：${run.workingTreeDirty ? "是" : "否"}\n\n${coverageText}\n\n${notes.join("\n")}`),
      status, stage: "finished", start: time(starts[0]?.time), stop: time(ends[0]?.time),
      statusDetails: { message: redactText([...(status === "failed" ? ["命令执行失败，请展开步骤和输出查看详情"] : []), ...notes].join("\n")) || undefined },
      labels: [{ name: "parentSuite", value: planLabel(run.planId) }, { name: "suite", value: layerLabel(definition.layer) }, { name: "subSuite", value: "测试组" }, { name: "framework", value: "Sdable 测试执行器" }, ...[...new Set(coverage.filter((item) => item.type === "openspec-scenario").map((item) => item.capability))].map((value) => ({ name: "feature", value: capabilityLabel(value) }))],
      parameters: [{ name: "运行编号", value: run.runId, excluded: true }, { name: "Git 版本", value: run.revision, excluded: true }],
      steps,
      attachments: [attach("运行基础", JSON.stringify(basis, null, 2), "application/json"), attach("覆盖关联", coverageText), ...(notes.length ? [attach("限制说明", notes.join("\n"))] : [])].filter((attachment): attachment is NonNullable<typeof attachment> => Boolean(attachment)),
    };
    publishBytes(path.join(output, `${result.uuid}-result.json`), JSON.stringify(safeMetadata(result), null, 2), { mode: "createNew" });
    results.push(result);
  }
  return { run, results, limitations };
}
