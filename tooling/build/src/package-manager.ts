import { existsSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";

export function buildCommand(command: string, args: readonly string[], env = process.env, platform = process.platform) {
  const direct = { command, args: [...args] };
  if (platform !== "win32" || (command !== "pnpm" && command !== "npm")) return direct;
  const manager = env.npm_execpath;
  if (manager && isAbsolute(manager) && existsSync(manager)) {
    if (new RegExp("[/\\\\]" + command + "(?:-cli)?\\.(?:c?js|mjs)$", "i").test(manager)) {
      return { command: process.execPath, args: [manager, ...args] };
    }
    if (new RegExp("[/\\\\]" + command + "\\.exe$", "i").test(manager)) {
      return { command: manager, args: [...args] };
    }
  }
  const path = Object.entries(env).find(([key]) => key.toLowerCase() === "path")?.[1] ?? "";
  for (const directory of [dirname(process.execPath), ...path.split(";")]) {
    if (!isAbsolute(directory)) continue;
    for (const entry of command === "npm" ? ["npm-cli.js"] : ["pnpm.mjs", "pnpm.cjs"]) {
      const script = join(directory, "node_modules", command, "bin", entry);
      if (existsSync(script)) return { command: process.execPath, args: [script, ...args] };
    }
    const program = join(directory, command + ".exe");
    if (existsSync(program)) return { command: program, args: [...args] };
  }
  throw new Error("No executable or JS entry for " + command + " in the build environment");
}
