export function resolveTestSelection(args: readonly string[]) {
  const normalized = args[0] === "--" ? args.slice(1) : args;
  return normalized[0] ?? "fast";
}
