import { existsSync } from "node:fs";
import path from "node:path";
import { resourceBudget } from "./material.ts";

import type { ExecutionCapability, TestDefinition } from "../catalog/types.ts";
import type { ExecutionOptions } from "./types.ts";
import { isRecord } from "../contracts/value.ts";

export const executionCapabilities: readonly ExecutionCapability[] = Object.freeze(["mechanical", "native", "agent", "upgrade"]);
export const optionLimits = Object.freeze({
  workers: { min: 1, max: 64 }, cpu: { min: 1, max: 64 }, memoryMb: { min: 1, max: 131072 },
  providerSlots: { min: 0, max: 8 }, providerCalls: { min: 0, max: 1000 },
  timeoutMs: { min: 1000, max: 86400000 }, repeat: { min: 1, max: 10 },
});
const invalid = (message: string) => Object.assign(new Error(message), { statusCode: 400 });

function keys(value: unknown, allowed: readonly string[], field: string): asserts value is Record<string, unknown> {
  if (!isRecord(value) || Object.keys(value).some(key => !allowed.includes(key))) throw invalid(`${field} 包含无效选项`);
}
function integer(value: unknown, name: keyof typeof optionLimits): number {
  const { min, max } = optionLimits[name];
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > max) throw invalid(`${name} 必须为 ${min} 到 ${max} 的整数`);
  return value;
}
export function executionOptionDefaults(workers = 2): ExecutionOptions {
  integer(workers, "workers");
  const budget = resourceBudget(workers);
  return { capabilities: [...executionCapabilities], repeat: 1, failurePolicy: "continue", budget: { ...budget, timeoutMs: 30 * 60 * 1000 } };
}
export function normalizeExecutionOptions(input: unknown = {}, workers = 2): ExecutionOptions {
  keys(input, ["capabilities", "repeat", "failurePolicy", "budget"], "执行配置");
  const inputBudget = input.budget ?? {};
  keys(inputBudget, ["workers", "cpu", "memoryMb", "providerSlots", "providerCalls", "timeoutMs"], "预算");
  const defaults = executionOptionDefaults(integer(inputBudget.workers ?? workers, "workers"));
  const capabilities = Object.hasOwn(input, "capabilities") ? input.capabilities : defaults.capabilities;
  if (!Array.isArray(capabilities) || new Set(capabilities).size !== capabilities.length ||
      !capabilities.every((item: unknown): item is ExecutionCapability => typeof item === "string" && executionCapabilities.some(value => value === item))) throw invalid("允许能力无效");
  const repeat = integer(Object.hasOwn(input, "repeat") ? input.repeat : defaults.repeat, "repeat");
  const failurePolicy = Object.hasOwn(input, "failurePolicy") ? input.failurePolicy : defaults.failurePolicy;
  if (failurePolicy !== "continue" && failurePolicy !== "stop") throw invalid("失败策略无效");
  const budget = { ...defaults.budget };
  for (const key of ["workers", "cpu", "memoryMb", "providerSlots", "providerCalls", "timeoutMs"] as const) {
    budget[key] = integer(Object.hasOwn(inputBudget, key) ? inputBudget[key] : defaults.budget[key], key);
  }
  return { capabilities, repeat, failurePolicy, budget };
}

export function definitionAvailability(definition: TestDefinition, options: ExecutionOptions, root: string): { available: true; reason: null } | { available: false; reason: string } {
  if (definition.implementation !== "implemented") return { available: false, reason: "测试尚未实现" };
  const excluded = definition.capabilities.filter(value => !options.capabilities.includes(value));
  if (excluded.length) return { available: false, reason: `本次未启用能力：${excluded.join("、")}` };
  const conditions = definition.conditions;
  if (conditions.platforms.length && !conditions.platforms.some(value => value === process.platform || value === `${process.platform}-${process.arch}`)) return { available: false, reason: `当前平台 ${process.platform} 不满足条件` };
  const env = conditions.env.filter(name => !process.env[name]);
  if (env.length) return { available: false, reason: `缺少环境变量：${env.join("、")}` };
  const files = conditions.files.filter(name => !existsSync(path.join(root, name)));
  if (files.length) return { available: false, reason: `缺少运行材料：${files.join("、")}` };
  const resource = definition.resources;
  if (resource.memoryMb > options.budget.memoryMb || resource.providerSlots > options.budget.providerSlots || resource.providerCalls * options.repeat > options.budget.providerCalls) return { available: false, reason: "资源需求超过本次预算" };
  return { available: true, reason: null };
}
export function applyExecutionIntensity(definition: TestDefinition, options: ExecutionOptions) {
  const result = structuredClone(definition);
  result.resources.providerCalls *= options.repeat;
  result.steps = result.steps.map(step => {
    const repeat = (step.repeat ?? 1) * options.repeat;
    if (repeat > 100) throw invalid(`用例 ${definition.id} 的总重复次数超过 100`);
    return { ...step, repeat };
  });
  return result;
}
