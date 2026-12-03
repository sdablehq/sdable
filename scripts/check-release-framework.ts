import { runReleaseCommand } from "../tooling/build/src/release/cli.ts";
import { repositoryRoot } from "../tooling/build/src/release/framework.ts";
import { checkSpecVersionFree } from "../quality/check-spec-version-free.ts";

try {
  const { failures } = checkSpecVersionFree(repositoryRoot);
  if (failures.length) throw new Error(failures.map(failure => failure.message).join("\n"));
  await runReleaseCommand();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
