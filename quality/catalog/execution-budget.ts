import type { TestStep } from "./types.ts";

const expandedArgs = (step: Pick<TestStep, "args">, parameters: Record<string, string>) => step.args.map(value => value.replace(/\$\{([^}]+)\}/g, (_: string, key: string) => parameters[key] ?? ""));

export function cargoJobsOverride(step: Pick<TestStep, "command" | "args" | "env">, parameters: Record<string, string> = {}) {
  if (Object.keys(step.env ?? {}).some(key => key.toUpperCase() === "CARGO_BUILD_JOBS")) return "CARGO_BUILD_JOBS";
  if (!/(?:^|[/\\])cargo(?:\.exe)?$/i.test(step.command)) return null;
  const args = expandedArgs(step, parameters);
  const separator = args.indexOf("--");
  return args.slice(0, separator < 0 ? args.length : separator).find(arg => /^--jobs(?:=|$)|^-j|^--config(?:=|$)/.test(arg)) ?? null;
}

export function vitestControlOverride(step: Pick<TestStep, "adapter" | "args">, parameters: Record<string, string> = {}) {
  if (step.adapter !== "vitest") return null;
  const selection = /^(?:-t|--(?:project|testNamePattern|test-name-pattern|exclude))(?:=|$)/;
  return expandedArgs(step, parameters).find(arg => arg.startsWith("-") && !selection.test(arg)) ?? null;
}
