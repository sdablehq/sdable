import { gitMaterialChangeMessage, isGitMaterialChange, isNotAdmitted, notAdmittedMessage, type NotAdmitted } from "./lifecycleResult.ts";
export { isNotAdmitted } from "./lifecycleResult.ts";
export type ApplicationCommandError = AppResponseError | NotAdmitted;
import { ERROR_CODES, errorMessage } from "./errorCatalog.ts";
import { isAppResponse } from "./appResponse.ts";
import type { Locale } from "../i18n/locales";

import type { AppResponse } from "../types/errors.ts";
export type { AppResponse } from "../types/errors.ts";
export { isAppResponse } from "./appResponse.ts";

export type DiagnosticIncident = {
  executionOutcome?: "unconfirmed";
  id: string;
  errorId: string | null;
  code: number;
  message: string;
  data: unknown;
  causes: ErrorCauseProjection[];
  handlingErrors: ErrorCauseProjection[];
  occurredAtMs: number;
};

export type ErrorCauseProjection = {
  incidentId?: string;
  name: string;
  message: string;
  code: string | number | null;
  errorId: string | null;
  stack: string | null;
  diagnosticData?: string;
  causes: ErrorCauseProjection[];
  handlingErrors: ErrorCauseProjection[];
};

export type ErrorPresentation = {
  executionOutcome?: "unconfirmed";
  gitWriteWait?: { label: string; value: string }[];
  summary: string;
  code: number | null;
  incidentId: string | null;
  errorId: string | null;
  technicalDetail: string;
  originalMessage?: string;
  diagnosticData: string;
  module: string | null;
  scenario: string | null;
  scopes: { module: string; scenario: string }[];
  causes: ErrorCauseProjection[];
  handlingErrors: ErrorCauseProjection[];
  additionalDiagnostics: ErrorCauseProjection[];
};

const diagnosticIncidents = new Map<string, DiagnosticIncident>();
const formattedPresentations = new Set<string>();
const responseIncidentIds = new WeakMap<object, string>();
const sourceIncidentIds = new Map<string, string>();
const SOURCE_INCIDENT_LIMIT = 100;
const TREE_NODE_LIMIT = 128;
let diagnosticSequence = 0;
type ProjectionBudget = { remaining: number; omitted: boolean };

function omissionNode(budget: ProjectionBudget, message = "Further diagnostics omitted"): ErrorCauseProjection[] {
  if (budget.remaining > 0) budget.remaining -= 1;
  else if (budget.omitted) return [];
  else budget.omitted = true;
  return [{ name: "Error", message, code: null, errorId: null, stack: null, causes: [], handlingErrors: [] }];
}

function readableUnknown(value: unknown): string {
  if (typeof value === "string") return value.trim();
  if (value === null) return "null";
  if (value === undefined) return "undefined";
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

function diagnosticCode(value: unknown): string | number | null {
  return typeof value === "number" ? value : typeof value === "string" ? redactDiagnosticText(value) : null;
}

export function technicalErrorDetail(value: unknown, fallback: string): string {
  if (value instanceof Error) return value.message || fallback;
  const detail = readableUnknown(value);
  return detail && detail !== "undefined" ? detail : fallback;
}

function causeProjection(value: unknown, seen: Set<unknown>, depth: number, budget: ProjectionBudget): ErrorCauseProjection | null {
  if (budget.remaining <= 0) return omissionNode(budget)[0] ?? null;
  budget.remaining -= 1;
  if (depth >= 8) {
    return omissionNode(budget, "Further causes omitted")[0] ?? null;
  }
  if ((typeof value === "object" && value !== null) || typeof value === "function") {
    if (seen.has(value)) {
      return { name: "Error", message: "Circular cause omitted", code: null, errorId: null, stack: null, causes: [], handlingErrors: [] };
    }
    seen.add(value);
  }
  if (value instanceof AppResponseError) {
    return {
      incidentId: value.incidentId,
      name: value.name,
      message: redactDiagnosticText(value.message),
      code: value.code,
      errorId: value.diagnostic.errorId,
      stack: value.stack ? redactDiagnosticText(value.stack) : null,
      ...(value.data == null ? {} : { diagnosticData: redactDiagnosticText(readableUnknown(value.data)) }),
      causes: [...value.diagnostic.causes],
      handlingErrors: [...value.diagnostic.handlingErrors],
    };
  }
  if (isAppResponse(value)) {
    const runtime = value.data && typeof value.data === "object" ? (value.data as Record<string, unknown>).runtimeDiagnostics : null;
    const runtimeRecord = runtime && typeof runtime === "object" ? runtime as Record<string, unknown> : null;
    const runtimeNodes = runtimeCauses(runtimeRecord, budget);
    return {
      name: "AppResponse",
      message: redactDiagnosticText(value.message),
      code: value.code,
      errorId: redactDiagnosticText(sourceErrorId(value.data) ?? "") || null,
      stack: null,
      ...(value.data == null ? {} : { diagnosticData: redactDiagnosticText(readableUnknown(value.data)) }),
      causes: [...responseSources(value.data, budget), ...runtimeNodes],
      handlingErrors: [...(value.data && typeof value.data === "object" ? projectStructuredErrors((value.data as Record<string, unknown>).handlingErrors, new Set(), depth + 1, budget) : []), ...(runtimeRecord ? projectStructuredErrors(runtimeRecord.handlingErrors, new Set(), depth + 1, budget) : [])],
    };
  }
  if (value instanceof Error) {
    const record = value as Error & { code?: unknown; errors?: unknown; handlingErrors?: unknown; errorId?: unknown };
    const nested = "cause" in value && value.cause !== undefined
      ? [causeProjection(value.cause, seen, depth + 1, budget)].filter((item): item is ErrorCauseProjection => item !== null)
      : [];
    const aggregate = Array.isArray(record.errors)
      ? record.errors.slice(0, 9).map((item) => causeProjection(item, seen, depth + 1, budget)).filter((item): item is ErrorCauseProjection => item !== null)
      : [];
    if (Array.isArray(record.errors) && record.errors.length > 9) aggregate.push(...omissionNode(budget, `${record.errors.length - 9} further aggregate errors omitted`));
    const handlingErrors = Array.isArray(record.handlingErrors)
      ? record.handlingErrors.slice(0, 9).map((item) => causeProjection(item, seen, depth + 1, budget)).filter((item): item is ErrorCauseProjection => item !== null)
      : [];
    return {
      name: redactDiagnosticText(value.name || "Error"),
      message: redactDiagnosticText(value.message || value.name || "Error"),
      code: diagnosticCode(record.code),
      errorId: redactDiagnosticText(typeof record.errorId === "string" ? record.errorId : "") || null,
      stack: value.stack ? redactDiagnosticText(value.stack) : null,
      causes: [...nested, ...aggregate],
      handlingErrors,
    };
  }
  const message = redactDiagnosticText(readableUnknown(value));
  return message ? { name: "Error", message, code: null, errorId: null, stack: null, causes: [], handlingErrors: [] } : null;
}

function projectCauses(value: unknown, budget: ProjectionBudget = { remaining: TREE_NODE_LIMIT - 1, omitted: false }): ErrorCauseProjection[] {
  const projection = causeProjection(value, new Set(), 0, budget);
  return projection ? [projection] : [];
}

function responseSources(data: unknown, budget: ProjectionBudget): ErrorCauseProjection[] {
  if (!data || typeof data !== "object" || !("sources" in data) || !Array.isArray(data.sources)) return [];
  let chain: ErrorCauseProjection[] = [];
  let projected = 0;
  for (const source of data.sources.slice(0, Math.min(9, budget.remaining)).reverse()) {
    if (!source || typeof source !== "object" || typeof source.message !== "string") continue;
    budget.remaining -= 1;
    projected += 1;
    chain = [{
      name: typeof source.name === "string" && source.name ? redactDiagnosticText(source.name) : "Error",
      message: redactDiagnosticText(source.message),
      code: diagnosticCode(source.code),
      errorId: diagnosticErrorId(source as Record<string, unknown>),
      stack: typeof source.stack === "string" ? redactDiagnosticText(source.stack) : null,
      causes: chain,
      handlingErrors: projectStructuredErrors(source.handlingErrors ?? (source.data && typeof source.data === "object" ? (source.data as Record<string, unknown>).handlingErrors : undefined), new Set(), 1, budget),
    }];
  }
  const total = data.sources.length;
  if (total > projected) chain = [...chain, ...omissionNode(budget, `${total - projected} further source errors omitted`)];
  return chain;
}

function projectStructuredErrors(value: unknown, seen = new Set<unknown>(), depth = 0, budget: ProjectionBudget = { remaining: TREE_NODE_LIMIT - 1, omitted: false }): ErrorCauseProjection[] {
  if (!Array.isArray(value)) return [];
  if (depth >= 8 || budget.remaining <= 0) return omissionNode(budget, depth >= 8 ? "Further handling errors omitted" : undefined);
  const result: ErrorCauseProjection[] = [];
  for (const item of value.slice(0, 9)) {
    if (budget.remaining <= 0) { result.push(...omissionNode(budget)); break; }
    if (!item || typeof item !== "object") continue;
    if (seen.has(item)) {
      budget.remaining -= 1;
      result.push({ name: "Error", message: "Circular diagnostic omitted", code: null, errorId: null, stack: null, causes: [], handlingErrors: [] });
      continue;
    }
    budget.remaining -= 1;
    seen.add(item);
    const record = item as Record<string, unknown>;
    if (typeof record.message !== "string") continue;
    const data = record.data && typeof record.data === "object" ? record.data as Record<string, unknown> : null;
    const runtime = data?.runtimeDiagnostics && typeof data.runtimeDiagnostics === "object" ? data.runtimeDiagnostics as Record<string, unknown> : null;
    const nestedCauses = [
      ...projectStructuredErrors(record.causes, seen, depth + 1, budget),
      ...(data ? responseSources(data, budget) : []),
      ...runtimeCauses(runtime, budget),
    ];
    const nestedHandlingErrors = [
      ...projectStructuredErrors(record.handlingErrors ?? data?.handlingErrors, seen, depth + 1, budget),
      ...(runtime ? projectStructuredErrors(runtime.handlingErrors, seen, depth + 1, budget) : []),
    ];
    result.push({
      name: typeof record.name === "string" ? redactDiagnosticText(record.name) : "Error",
      message: redactDiagnosticText(record.message),
      code: diagnosticCode(record.code),
      errorId: diagnosticErrorId(record),
      stack: typeof record.stack === "string" ? redactDiagnosticText(record.stack) : null,
      ...(record.data == null ? {} : { diagnosticData: redactDiagnosticText(readableUnknown(record.data)) }),
      causes: nestedCauses,
      handlingErrors: nestedHandlingErrors,
    });
  }
  if (value.length > 9) result.push(...omissionNode(budget, `${value.length - 9} further diagnostics omitted`));
  return result;
}

export function sourceErrorId(data: unknown): string | null {
  if (!data || typeof data !== "object") return null;
  const record = data as Record<string, unknown>;
  if (typeof record.errorId === "string" && record.errorId.trim()) return record.errorId;
  return null;
}

function diagnosticErrorId(record: Record<string, unknown>): string | null {
  if (typeof record.errorId === "string" && record.errorId.trim()) return redactDiagnosticText(record.errorId) || null;
  const data = record.data;
  const dataId = data && typeof data === "object" ? (data as Record<string, unknown>).errorId : null;
  return typeof dataId === "string" && dataId.trim() ? redactDiagnosticText(dataId) || null : null;
}

function runtimeCauses(runtime: Record<string, unknown> | null, budget: ProjectionBudget): ErrorCauseProjection[] {
  if (!runtime) return [];
  const causes = projectStructuredErrors(runtime.causes, new Set(), 1, budget);
  if (typeof runtime.message !== "string") return causes;
  if (budget.remaining <= 0) return omissionNode(budget);
  budget.remaining -= 1;
  return [{
    name: typeof runtime.name === "string" ? redactDiagnosticText(runtime.name) : "Runtime error",
    message: redactDiagnosticText(runtime.message),
    code: diagnosticCode(runtime.code),
    errorId: diagnosticErrorId(runtime),
    stack: typeof runtime.stack === "string" ? redactDiagnosticText(runtime.stack) : null,
    causes,
    handlingErrors: [],
    ...(runtime.data == null ? {} : { diagnosticData: redactDiagnosticText(readableUnknown(runtime.data)) }),
  }];
}

function recordDiagnostic(response: AppResponse, cause?: unknown, localIncidentId?: string): DiagnosticIncident {
  const errorId = sourceErrorId(response.data);
  let id = responseIncidentIds.get(response as object) ?? (errorId ? sourceIncidentIds.get(errorId) : undefined) ?? localIncidentId;
  if (!id) {
    diagnosticSequence += 1;
    id = `D-${Date.now().toString(36).slice(-5).toUpperCase()}-${diagnosticSequence.toString(36).toUpperCase()}`;
  }
  responseIncidentIds.set(response as object, id);
  if (errorId) {
    sourceIncidentIds.delete(errorId);
    sourceIncidentIds.set(errorId, id);
    if (sourceIncidentIds.size > SOURCE_INCIDENT_LIMIT) sourceIncidentIds.delete(sourceIncidentIds.keys().next().value as string);
  }
  const runtime = response.data && typeof response.data === "object" ? (response.data as Record<string, unknown>).runtimeDiagnostics : null;
  const runtimeRecord = runtime && typeof runtime === "object" ? runtime as Record<string, unknown> : null;
  const budget = { remaining: TREE_NODE_LIMIT - 1, omitted: false };
  const incident: DiagnosticIncident = {
    id,
    errorId: redactDiagnosticText(errorId ?? "") || null,
    code: response.code,
    message: response.message,
    data: response.data,
    causes: [...responseSources(response.data, budget), ...runtimeCauses(runtimeRecord, budget), ...(cause === undefined ? [] : projectCauses(cause, budget))],
    handlingErrors: [...(response.data && typeof response.data === "object" ? projectStructuredErrors((response.data as Record<string, unknown>).handlingErrors, new Set(), 0, budget) : []), ...(runtimeRecord ? projectStructuredErrors(runtimeRecord.handlingErrors, new Set(), 0, budget) : [])],
    occurredAtMs: Date.now(),
  };
  diagnosticIncidents.set(id, incident);
  if (diagnosticIncidents.size > 100) {
    diagnosticIncidents.delete(diagnosticIncidents.keys().next().value as string);
  }
  return incident;
}

export function diagnosticIncident(id: string | null | undefined): DiagnosticIncident | null {
  return id ? diagnosticIncidents.get(id) ?? null : null;
}

export function diagnosticIncidentIdFromMessage(message: string | null): string | null {
  return message?.match(/^\[\d+ · (D-[A-Z0-9-]+)]/)?.[1] ?? null;
}

const SECRET_ASSIGNMENT = /(api[_-]?key|authorization|bearer|token|password)(\s*[:=]\s*|\s+)([^\s,;]+)/gi;

export function redactDiagnosticText(value: string): string {
  return value
    .replace(/("(?:api[_-]?key|authorization|bearer|token|password)"\s*:\s*")[^"]*"/gi, '$1[redacted]"')
    .replace(/authorization\s*[:=]?\s*bearer\s+[^\s,;]+/gi, "authorization=[redacted]")
    .replace(SECRET_ASSIGNMENT, (match, name: string, _separator: string, candidate: string) => {
      if (candidate.startsWith("(") || candidate.startsWith("[")) return match;
      if (candidate.length < 6 || !/[\d._-]/.test(candidate)) return match;
      return `${name}=[redacted]`;
    })
    .replace(/\/(Users|home)\/[^/\s]+/g, "/$1/[user]")
    .replace(/[A-Za-z]:\\Users\\[^\\\s]+/g, "C:\\Users\\[user]")
    .trim();
}

const unconfirmedCommandResults = new WeakSet<object>();
function hasUnconfirmedOutcome(data: unknown): boolean {
  if (!data || typeof data !== "object") return false;
  const context = (data as Record<string, unknown>).context;
  return Boolean(context && typeof context === "object"
    && (context as Record<string, unknown>).executionOutcome === "unconfirmed");
}
export function commandOutcomeIsUnknown(reason: unknown): boolean {
  if (isNotAdmitted(reason) || isGitMaterialChange(reason)) return false;
  return reason instanceof AppResponseError ? unconfirmedCommandResults.has(reason)
    : isAppResponse(reason) ? hasUnconfirmedOutcome(reason.data) : true;
}

export class AppResponseError<T = unknown> extends Error {
  readonly code: number;
  readonly data: T | null;
  readonly incidentId: string;
  readonly diagnostic: DiagnosticIncident;

  constructor(response: AppResponse<T>, options?: ErrorOptions & { localIncidentId?: string }) {
    super(response.message, options);
    this.name = "AppResponseError";
    this.code = response.code;
    this.data = response.data;
    this.diagnostic = recordDiagnostic(response, options?.cause, options?.localIncidentId);
    this.incidentId = this.diagnostic.id;
    if (hasUnconfirmedOutcome(response.data)) {
      unconfirmedCommandResults.add(this);
      this.diagnostic.executionOutcome = "unconfirmed";
    }
  }
}

export function retainHandlingError(primary: AppResponseError, secondary: AppResponseError): AppResponseError {
  const secondaryId = secondary.diagnostic.errorId;
  if (primary === secondary || primary.incidentId === secondary.incidentId
    || (secondaryId !== null && primary.diagnostic.errorId === secondaryId)) return primary;
  const incidents = new Set([primary.diagnostic, diagnosticIncidents.get(primary.incidentId)]);
  let projection: ErrorCauseProjection[] | undefined;
  for (const incident of incidents) {
    if (!incident || incident.handlingErrors.some(error =>
      error.incidentId === secondary.incidentId || (secondaryId !== null && error.errorId === secondaryId))) continue;
    projection ??= projectCauses(secondary);
    incident.handlingErrors.push(...projection);
  }
  return primary;
}

export function blockedAction(code: number, message: string, data: unknown = null): AppResponseError {
  return new AppResponseError({ code, data, message });
}

export function errorLocale(locale?: Locale): Locale {
  if (locale) return locale;
  try { return typeof window !== "undefined" && window.localStorage.getItem("sdable.locale") === "en-US" ? "en-US" : "zh-CN"; }
  catch { return "zh-CN"; }
}

export function toAppResponseError(reason: unknown, fallback: string, context?: Record<string, unknown>): ApplicationCommandError {
  if (isNotAdmitted(reason)) return reason;
  if (reason instanceof AppResponseError) return reason;
  let current = reason;
  const seen = new Set<unknown>();
  while (current && typeof current === "object" && !seen.has(current)) {
    seen.add(current);
    if (isAppResponse(current)) {
      const error = new AppResponseError(current, reason instanceof Error
        ? { cause: reason, ...(current instanceof AppResponseError ? { localIncidentId: current.incidentId } : {}) }
        : undefined);
      if (unconfirmedCommandResults.has(current)) unconfirmedCommandResults.add(error);
      return error;
    }
    const record = current as Record<string, unknown>;
    if (typeof record.code === "number" && Number.isInteger(record.code) && record.code >= 10001 && record.code <= 99999) {
      return new AppResponseError({ code: record.code, data: "data" in record ? record.data : { context: record },
        message: typeof record.message === "string" ? record.message : fallback }, { cause: reason });
    }
    current = record.cause;
  }
  const error = new AppResponseError({ code: ERROR_CODES.internalCommandFailed,
    data: { technicalDetail: technicalErrorDetail(reason, fallback), ...(context ? { context } : {}) }, message: fallback }, { cause: reason });
  unconfirmedCommandResults.add(error);
  error.diagnostic.executionOutcome = "unconfirmed";
  return error;
}

function visibleCommandFailure(code: number, fallback: string, locale: Locale): string {
  const generic = errorMessage(ERROR_CODES.internalCommandFailed, locale, fallback);
  return code === ERROR_CODES.internalCommandFailed ? fallback || generic : errorMessage(code, locale, fallback || generic);
}

export function formatActionError(reason: unknown, fallback: string, locale?: Locale): string {
  if (isNotAdmitted(reason)) return notAdmittedMessage(errorLocale(locale));
  if (reason instanceof AppResponseError) {
    const message = visibleCommandFailure(reason.code, fallback, errorLocale(locale));
    const formatted = `[${reason.code} · ${reason.incidentId}] ${message}`;
    formattedPresentations.add(formatted);
    if (formattedPresentations.size > 200) formattedPresentations.delete(formattedPresentations.values().next().value as string);
    return formatted;
  }
  if (typeof reason === "string" && formattedPresentations.has(reason)) return reason;
  return formatActionError(toAppResponseError(reason, fallback), fallback, locale);
}

function stripErrorPrefix(message: string): string {
  return message.replace(/^\[\d+(?: · D-[A-Z0-9-]+)?]\s*/, "").trim();
}

function gitWriteWaitFields(data: unknown, locale: Locale): { label: string; value: string }[] | undefined {
  const seen = new Set<unknown>();
  const find = (value: unknown, depth = 0): Record<string, unknown> | undefined => {
    if (!value || typeof value !== "object" || depth > 8 || seen.has(value)) return;
    seen.add(value);
    const record = value as Record<string, unknown>;
    const context = record.context as Record<string, unknown> | undefined;
    if (context?.gitWriteWait && typeof context.gitWriteWait === "object") return context.gitWriteWait as Record<string, unknown>;
    for (const child of [record.data, ...(Array.isArray(record.causes) ? record.causes : [])]) {
      const found = find(child, depth + 1);
      if (found) return found;
    }
    return undefined;
  };
  const wait = find(data);
  if (!wait) return;
  const zh = locale === "zh-CN";
  const unknown = zh ? "未知" : "Unknown";
  const text = (value: unknown) => typeof value === "string" && value.trim() ? redactDiagnosticText(value) : unknown;
  const duration = (value: unknown) => typeof value === "number" && Number.isFinite(value) && value >= 0 ? `${value} ms` : unknown;
  const deadline = typeof wait.deadlineAtUnixMs === "number" ? new Date(wait.deadlineAtUnixMs) : null;
  const heldSince = typeof wait.heldSinceUnixMs === "number" ? new Date(wait.heldSinceUnixMs) : null;
  const owner = wait.owner && typeof wait.owner === "object" ? wait.owner as Record<string, unknown> : {};
  const recovery = wait.recovery && typeof wait.recovery === "object" ? wait.recovery as Record<string, unknown> : {};
  const reasons: Record<string, string> = zh
    ? { queued: "正在排队", cancelled: "等待已取消", deadline: "等待期限已到", receiptRecoveryRequired: "需恢复或放弃原回执" }
    : { queued: "Queued", cancelled: "Wait cancelled", deadline: "Wait deadline reached", receiptRecoveryRequired: "Original receipt requires recovery or abandonment" };
  return [
    [zh ? "占用类型" : "Occupancy", wait.kind === "receipt" ? (zh ? "持久回执" : "Persistent receipt") : wait.kind === "lease" ? (zh ? "短暂占用" : "Transient lease") : text(wait.kind)],
    [zh ? "原占用者" : "Original owner", `${text(owner.projectId)} / ${text(owner.commandId)}`],
    [zh ? "项目" : "Project", text(wait.projectId)],
    ["Change", text(wait.changeId)],
    [zh ? "操作" : "Operation", text(wait.operation)],
    [zh ? "步骤" : "Step", text(wait.step)],
    [zh ? "范围" : "Scope", text(wait.scope)],
    [zh ? "已持有时间" : "Held for", duration(wait.heldForMs)],
    [zh ? "占用开始时间（本地）" : "Held since (local)", heldSince && Number.isFinite(heldSince.getTime()) ? heldSince.toLocaleString(locale) : unknown],
    [zh ? "报告时队列位置" : "Reported queue position", typeof wait.queuePosition === "number" && Number.isInteger(wait.queuePosition) && wait.queuePosition > 0 ? String(wait.queuePosition) : unknown],
    [zh ? "报告时剩余期限" : "Reported remaining deadline", duration(wait.deadlineMs)],
    [zh ? "截止时间（本地）" : "Deadline (local)", deadline && Number.isFinite(deadline.getTime()) ? deadline.toLocaleString(locale) : unknown],
    [zh ? "原因" : "Reason", typeof wait.reason === "string" ? reasons[wait.reason] ?? text(wait.reason) : unknown],
    [zh ? "恢复入口" : "Recovery", recovery.action === "resumeOrAbandonOriginalReceipt" ? (zh ? "由原占用者恢复或放弃原回执" : "Original owner must resume or abandon the original receipt") : wait.kind === "lease" ? (zh ? "不适用" : "Not applicable") : text(recovery.action)],
    ...(wait.kind === "receipt" ? [
      [zh ? "查询恢复状态" : "Inspect recovery", text(recovery.inspectCommand)],
      [zh ? "执行恢复" : "Recover", text(recovery.recoverCommand)],
    ] : []),
  ].map(([label, value]) => ({ label: label!, value: value! }));
}

export function errorPresentation(error: unknown, fallback: string, locale?: Locale): ErrorPresentation {
  if (isNotAdmitted(error) || isGitMaterialChange(error)) return {
    summary: (isGitMaterialChange(error) ? gitMaterialChangeMessage : notAdmittedMessage)(errorLocale(locale)), code: null, incidentId: null, errorId: null,
    technicalDetail: "", diagnosticData: "", module: null, scenario: null, scopes: [],
    causes: [], handlingErrors: [], additionalDiagnostics: [],
  };
  const normalized = typeof error === "string" || error instanceof AppResponseError
    ? error : toAppResponseError(error, fallback);
  const formatted = typeof normalized === "string" ? normalized : formatActionError(normalized, fallback, locale);
  const registeredPresentation = typeof normalized === "string" && formattedPresentations.has(normalized);
  const knownPresentation = normalized instanceof AppResponseError || registeredPresentation;
  const incidentId = normalized instanceof AppResponseError ? normalized.incidentId
    : registeredPresentation ? diagnosticIncidentIdFromMessage(formatted) : null;
  const incident = normalized instanceof AppResponseError ? normalized.diagnostic : registeredPresentation ? diagnosticIncident(incidentId) : null;
  const data = incident?.data && typeof incident.data === "object" ? incident.data as Record<string, unknown> : null;
  const codeMatch = knownPresentation ? formatted.match(/^\[(\d+)/) : null;
  const code = incident?.code ?? (codeMatch ? Number(codeMatch[1]) : null);
  const incidentDetail = data && typeof data.technicalDetail === "string"
    ? data.technicalDetail.trim()
    : "";
  const visible = redactDiagnosticText((knownPresentation ? stripErrorPrefix(formatted) : formatted) || fallback);
  const summary = code === null ? visible : redactDiagnosticText(visibleCommandFailure(code, fallback, errorLocale(locale)));
  const gitWriteWait = gitWriteWaitFields(data, errorLocale(locale));
  return {
    summary,
    ...(incident?.executionOutcome === "unconfirmed" || hasUnconfirmedOutcome(data)
      ? { executionOutcome: "unconfirmed" as const } : {}),
    ...(gitWriteWait ? { gitWriteWait } : {}),
    code,
    incidentId,
    errorId: incident?.errorId ?? null,
    technicalDetail: redactDiagnosticText(incidentDetail || incident?.message || formatted),
    ...(incident?.message && incidentDetail && incident.message !== incidentDetail
      ? { originalMessage: redactDiagnosticText(incident.message) } : {}),
    diagnosticData: incident?.data == null
      ? ""
      : redactDiagnosticText((typeof incident.data === "string" ? JSON.stringify(incident.data) : readableUnknown(incident.data))),
    module: typeof data?.module === "string" ? redactDiagnosticText(data.module) : null,
    scenario: typeof data?.scenario === "string" ? redactDiagnosticText(data.scenario) : null,
    scopes: Array.isArray(data?.scopes) ? data.scopes.flatMap(scope =>
      scope && typeof scope.module === "string" && typeof scope.scenario === "string"
        ? [{ module: redactDiagnosticText(scope.module), scenario: redactDiagnosticText(scope.scenario) }] : []) : [],
    causes: incident?.causes ?? (normalized instanceof Error ? projectCauses(normalized) : []),
    handlingErrors: incident?.handlingErrors ?? [],
    additionalDiagnostics: [],
  };
}

export function collectErrorOccurrences<T>(values: readonly T[], getErrorId: (value: T) => string | null = (value) => {
  if (!value || typeof value !== "object") return null;
  const data = (value as { data?: unknown }).data;
  return sourceErrorId(data);
}): { key: string; error: T; observations: T[] }[] {
  const entries: { key: string; error: T; observations: T[] }[] = [];
  const byErrorId = new Map<string, { key: string; error: T; observations: T[] }>();
  for (const value of values) {
    const errorId = getErrorId(value);
    const existing = errorId ? byErrorId.get(errorId) : undefined;
    if (existing) existing.observations.push(value);
    else {
      const entry = { key: errorId ?? `occurrence-${entries.length}`, error: value, observations: [] as T[] };
      entries.push(entry);
      if (errorId) byErrorId.set(errorId, entry);
    }
  }
  return entries;
}

export function errorOccurrenceObservation(value: unknown, locale?: Locale): ErrorCauseProjection {
  const projection = errorPresentation(value, "Unknown error", locale);
  return {
    name: "Repeated observation",
    message: projection.summary,
    code: projection.code,
    errorId: projection.errorId,
    stack: projection.technicalDetail || null,
    ...(projection.diagnosticData ? { diagnosticData: projection.diagnosticData } : {}),
    causes: projection.causes,
    handlingErrors: projection.handlingErrors,
  };
}
