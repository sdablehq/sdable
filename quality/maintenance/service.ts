import { randomUUID } from 'node:crypto';
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import * as defaultRepository from '../catalog/repository.ts';
import { inspectCurrentScenarios, scenarioSetDigest } from '../spec-scenarios.ts';
import { buildMaintenancePrompt, invokeCodexMaintenance } from './agent.ts';
import { applyMaintenanceCandidate, inspectMaintenancePlan, prepareMaintenanceCandidate, selectMaintenance } from './application.ts';
import { processIdentity, stopMaintenanceGroup } from './process.ts';

import type { MaintenanceOutput, MaintenanceDiagnostic, MaintenanceHandle, MaintenanceResult, MaintenanceServiceOptions, MaintenanceState } from "./types.ts";
import { failureMessage, failureProperty, isRecord } from "../contracts/value.ts";

const idPattern = /^[a-f0-9-]{36}$/;
const terminal = new Set(['completed', 'failed', 'cancelled', 'timed-out', 'interrupted']);
const problem = (message: string, statusCode = 400) => Object.assign(new Error(message), { statusCode });
const visible = (state: MaintenanceState) => {
  const { coordinatorPid, coordinatorStartedAt, agentProcess, ...projection } = state;
  return projection;
};

export async function createMaintenanceService({ root = process.cwd(), repository = defaultRepository, invokeAgent = invokeCodexMaintenance, taskRoot = path.join(root, '.test-results/maintenance'), helperPath, beforeStatusPublish }: MaintenanceServiceOptions = {}) {
  root = path.resolve(root);
  mkdirSync(taskRoot, { recursive: true });
  const active = new Map<string, Pick<MaintenanceHandle, 'completion' | 'cancel'>>();
  const self = processIdentity(process.pid);
  const directoryFor = (id: string) => {
    if (!idPattern.test(id)) throw problem('维护任务 ID 无效');
    const directory = path.join(taskRoot, id);
    if (!existsSync(directory) || !lstatSync(directory).isDirectory()) throw problem('维护任务不存在', 404);
    return directory;
  };
  const readState = (id: string): MaintenanceState => JSON.parse(readFileSync(path.join(directoryFor(id), 'status.json'), 'utf8')) as MaintenanceState;
  const save = (state: MaintenanceState) => {
    const file = path.join(directoryFor(state.id), 'status.json');
    beforeStatusPublish?.(state);
    publishBytes(file, `${JSON.stringify(state, null, 2)}\n`, { mode: existsSync(file) ? 'replace' : 'createNew' });
    return state;
  };
  const allIds = () => readdirSync(taskRoot).filter(id => idPattern.test(id) && existsSync(path.join(taskRoot, id, 'status.json')));

  for (const id of allIds()) {
    let state;
    try { state = readState(id); } catch { continue; }
    if (state.status !== 'running') continue;
    const owner = processIdentity(state.coordinatorPid);
    if (owner && owner.started === state.coordinatorStartedAt) continue;
    const diagnostics = [...(state.diagnostics ?? [])];
    if (state.agentProcess) {
      try { await stopMaintenanceGroup(state.agentProcess); }
      catch (error) { diagnostics.push({ message: `中断 Agent 清理未确认：${failureMessage(error)}` }); }
    }
    diagnostics.push({ message: '应用结果未确认；请检查当前 Catalog 与 Scenario 状态后重试' });
    save({ ...state, status: 'interrupted', phase: 'finished', summary: '维护协调进程中断，应用结果未确认', diagnostics, finishedAt: new Date().toISOString() });
  }

  const read = (id: string) => visible(readState(id));
  const list = () => allIds().flatMap(id => { try { return [visible(readState(id))]; } catch { return []; } })
    .sort((left, right) => right.createdAt.localeCompare(left.createdAt));
  const preview = () => {
    const { specDigest, batches, ...publicPlan } = inspectMaintenancePlan({ root, repository });
    return publicPlan;
  };

  async function start(request: unknown = {}): Promise<MaintenanceHandle> {
    if (!isRecord(request) ||
        Object.keys(request).some(key => !['expectedRevision', 'timeoutMs', 'model'].includes(key))) throw problem('维护请求只能指定版本、超时和模型');
    const { expectedRevision, timeoutMs = 300000, model = 'gpt-6-sol' } = request;
    if (typeof timeoutMs !== 'number' || !Number.isInteger(timeoutMs) || timeoutMs < 1000 || timeoutMs > 900000) throw problem('维护总时限须为 1–900 秒');
    if (typeof model !== 'string' || !/^[A-Za-z0-9._-]{1,80}$/.test(model)) throw problem('Agent model 无效');
    const plan = inspectMaintenancePlan({ root, repository });
    if (expectedRevision !== plan.revision) throw problem('Catalog 已变化，请刷新后重试', 409);
    if (!plan.maintainableScenarioIds.length) throw Object.assign(problem('当前没有可自动维护的 Scenario', 422), { diagnostics: plan.blocked });
    const id = randomUUID();
    const directory = path.join(taskRoot, id);
    mkdirSync(directory, { mode: 0o700 });
    let state = save({
      id, status: 'running', phase: 'preparing', summary: '正在准备完整差集维护', diagnostics: [...plan.blocked],
      updatedScenarioIds: [], result: null, scenarioIds: [...plan.pendingScenarioIds], model,
      createdAt: new Date().toISOString(), finishedAt: null,
      coordinatorPid: process.pid, coordinatorStartedAt: self?.started ?? null, agentProcess: null,
    });
    const update = (fields: Partial<MaintenanceState>) => { state = save({ ...state, ...fields }); return state; };
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort('timeout'), timeoutMs);
    timer.unref();
    const completion = (async () => {
      let revision = plan.revision;
      const updatedScenarioIds: string[] = [];
      let accumulated: MaintenanceResult | null = null;
      let receiptPending = false;
      try {
        for (const [index, scenarioIds] of plan.batches.entries()) {
          if (controller.signal.aborted) throw Object.assign(new Error('维护已取消'), { code: controller.signal.reason === 'timeout' ? 'timed-out' : 'cancelled' });
          if (scenarioSetDigest(inspectCurrentScenarios(root)) !== plan.specDigest) throw problem('OpenSpec 在维护期间变化，请重新预览', 409);
          const selection = selectMaintenance({ root, repository, scenarioIds, expectedRevision: revision });
          selection.expectedSpecDigest = plan.specDigest;
          const batchDirectory = path.join(directory, `batch-${index + 1}`);
          mkdirSync(batchDirectory, { mode: 0o700 });
          update({ phase: 'agent', summary: `Agent 正在生成第 ${index + 1}/${plan.batches.length} 批维护候选` });
          const prompt = buildMaintenancePrompt({ scenarios: selection.selected, definitions: selection.context });
          const output = await invokeAgent({ root, directory: batchDirectory, prompt, model, signal: controller.signal,
            onProcess: agentProcess => update({ agentProcess }),
            onProgress: event => { if (event === 'turn.started') update({ summary: `Agent 正在分析第 ${index + 1}/${plan.batches.length} 批` }); },
          });
          if (controller.signal.aborted) throw Object.assign(new Error('维护已取消'), { code: controller.signal.reason === 'timeout' ? 'timed-out' : 'cancelled' });
          const preview = output as Partial<MaintenanceOutput> | null | undefined;
          const candidatePreview = preview?.updates?.map(item => `${item.disposition.toUpperCase()} ${item.scenarioId}: ${item.summary || item.reason}`).join('\n') ?? '';
          update({ phase: 'validating', summary: `正在校验第 ${index + 1}/${plan.batches.length} 批`, result: { ...accumulated, diff: [accumulated?.diff, candidatePreview].filter(Boolean).join('\n\n') } });
          const candidate = prepareMaintenanceCandidate(selection, output, batchDirectory, root);
          if (controller.signal.aborted) throw Object.assign(new Error('维护已取消'), { code: controller.signal.reason === 'timeout' ? 'timed-out' : 'cancelled' });
          update({ phase: 'applying', summary: `正在应用第 ${index + 1}/${plan.batches.length} 批`, result: { ...accumulated, diff: [accumulated?.diff, candidate.diff].filter(Boolean).join('\n\n') } });
          const applied = await applyMaintenanceCandidate({ root, repository, selection, candidate, taskRoot, helperPath, signal: controller.signal });
          receiptPending = true;
          revision = applied.revision;
          updatedScenarioIds.push(...scenarioIds);
          accumulated = { revision, diff: [(accumulated as MaintenanceResult | null)?.diff, applied.diff].filter(Boolean).join('\n\n'), definitions: [...((accumulated as MaintenanceResult | null)?.definitions ?? []), ...applied.definitions] };
          update({ updatedScenarioIds: [...updatedScenarioIds], result: accumulated, summary: `已更新 ${updatedScenarioIds.length} 个，待验证` });
          receiptPending = false;
        }
        const blocked = plan.blocked.length ? `；${plan.blocked.length} 个无法自动维护，原因已保留` : '';
        receiptPending = updatedScenarioIds.length > 0;
        update({ status: 'completed', phase: 'finished', summary: `已更新 ${updatedScenarioIds.length} 个，待验证${blocked}`, updatedScenarioIds: [...updatedScenarioIds], result: accumulated, finishedAt: new Date().toISOString(), agentProcess: null });
        receiptPending = false;
      } catch (error) {
        const status = receiptPending || failureProperty(error, 'commitUncertain') ? 'interrupted' : failureProperty(error, 'code') === 'timed-out' || controller.signal.reason === 'timeout' ? 'timed-out' :
          failureProperty(error, 'code') === 'cancelled' || controller.signal.reason === 'cancel' ? 'cancelled' : 'failed';
        const remaining = plan.pendingScenarioIds.length - updatedScenarioIds.length;
        const message = status === 'interrupted' ? `应用结果未确认，请检查当前 Catalog；${remaining} 个未确认维护` : updatedScenarioIds.length ? `已更新 ${updatedScenarioIds.length} 个；后续维护${status === 'cancelled' ? '取消' : status === 'timed-out' ? '超时' : '失败'}，剩余 ${remaining} 个待维护` : status === 'timed-out' ? `维护超时，原定义保持不变；${remaining} 个待维护` : status === 'cancelled' ? `维护已取消，原定义保持不变；${remaining} 个待维护` : `维护未应用，原定义保持不变；${remaining} 个待维护`;
        update({ status, phase: 'finished', summary: message,
          diagnostics: [...plan.blocked, ...((failureProperty(error, 'diagnostics') as (string | MaintenanceDiagnostic)[] | undefined)?.map(item => typeof item === 'string' ? { message: item } : item) ?? [{ message: failureMessage(error) }])],
          updatedScenarioIds: [...updatedScenarioIds], result: accumulated,
          finishedAt: new Date().toISOString(), agentProcess: null });
      } finally {
        clearTimeout(timer);
        active.delete(id);
      }
      return visible(state);
    })();
    const cancel = () => { if (!terminal.has(state.status)) { controller.abort('cancel'); update({ phase: 'cancelling', summary: '正在取消 Agent 维护任务' }); } return visible(state); };
    active.set(id, { completion, cancel });
    return { id, completion, cancel };
  }

  const cancel = (id: string) => {
    const handle = active.get(id);
    if (!handle) throw problem('此服务没有可取消的活动维护任务', 409);
    return handle.cancel();
  };
  const shutdown = async () => {
    for (const handle of active.values()) handle.cancel();
    await Promise.allSettled([...active.values()].map(handle => handle.completion));
  };
  return { preview, start, list, read, cancel, shutdown };
}
