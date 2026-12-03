import { readFileSync } from "node:fs";
import { repositoryPath } from "../../config/test-paths.ts";
import { createVitest, parseCLI } from "vitest/node";
import type { Vitest } from "vitest/node";

const request = JSON.parse(readFileSync(process.argv[2]!, "utf8")) as {
  args: string[]; workers: number; repeats: number; bail: number; resultFile: string;
};
let vitest: Vitest | undefined;
const cancel = () => { void vitest?.cancelCurrentRun("keyboard-input"); };
process.on("SIGTERM", cancel);
process.on("SIGINT", cancel);
try {
  const { filter, options: { exclude, ...options } } = parseCLI(["vitest", "run", ...request.args]);
  vitest = await createVitest({
    ...options, ...(exclude ? { cliExclude: exclude } : {}),
    config: repositoryPath("quality/vitest.config.ts"), watch: false, run: true,
    maxWorkers: request.workers, retry: 0, repeats: request.repeats, bail: request.bail,
    reporters: ["default", ["json", { outputFile: request.resultFile }]],
  });
  await vitest.start(filter);
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  try { await vitest?.close(); }
  catch (error) { console.error(error); process.exitCode = 1; }
  process.off("SIGTERM", cancel);
  process.off("SIGINT", cancel);
}
