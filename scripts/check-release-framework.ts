import { runReleaseCommand } from "../tooling/build/src/release/cli.ts";
import { repositoryRoot } from "../tooling/build/src/release/framework.ts";
import { checkSpecVersionFree } from "../tooling/build/src/release/spec-versions.ts";

try {
  const { failures } = checkSpecVersionFree(repositoryRoot);
  if (failures.length) throw new Error(failures.map(failure => failure.message).join("\n"));
  await runReleaseCommand();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
