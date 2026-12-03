import { statSync } from "node:fs";
import path from "node:path";
import type { TestStep } from "./types.ts";

type Input = { field: "source" | "args"; file: string };

function inputs(step: TestStep, parameters: Record<string, string>): Input[] {
  const expand = (value: string) => value.replace(/\$\{([^}]+)\}/g, (match, key: string) => parameters[key] ?? match);
  const args = step.args.map(expand);
  const result: Input[] = step.source ? [{ field: "source", file: step.source }] : [];
  if (step.command === "cargo") {
    const index = args.indexOf("--manifest-path");
    const file = index >= 0 ? args[index + 1] : args.find(arg => arg.startsWith("--manifest-path="))?.slice("--manifest-path=".length);
    result.push({ field: "args", file: file ?? "Cargo.toml" });
  }
  if (["node", "python", "python3"].includes(step.command)) {
    const [first, second] = args;
    const file = first === "--" ? second : first?.startsWith("-") ? undefined : first;
    if (file && /\.(?:[cm]?[jt]s|py)$/.test(file)) {
      result.push({ field: "args", file });
    }
  }
  return result;
}

export function stepSourceFiles(step: TestStep, parameters: Record<string, string>): string[] {
  return [...new Set(inputs(step, parameters).map(input => input.file))];
}

export function validateStepInputs(step: TestStep, parameters: Record<string, string>, root: string) {
  const diagnostics: Array<{ field: Input["field"]; message: string }> = [];
  for (const input of inputs(step, parameters)) {
    if (input.file.includes("${")) continue;
    if (path.isAbsolute(input.file) || input.file.split(/[\\/]/).includes("..")) {
      diagnostics.push({ field: input.field, message: `Source input must remain inside frozen material: ${input.file}` });
      continue;
    }
    if (!statSync(path.join(root, input.file), { throwIfNoEntry: false })?.isFile()) {
      diagnostics.push({ field: input.field, message: `Source input has no existing file: ${input.file}` });
    }
  }
  return diagnostics;
}
