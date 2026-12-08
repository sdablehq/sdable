import { resolveApplicationBuildContext } from "../application-build-context.ts";
import { ReleaseCandidateError } from "./candidate.ts";

export interface ProductionInputInspection {
  readonly missing: readonly string[];
}

export async function inspectProductionInputs(input: {
  readonly repositoryRoot: string;
  readonly environment?: NodeJS.ProcessEnv | undefined;
}): Promise<ProductionInputInspection> {
  const environment = input.environment ?? process.env;
  const { resolved } = await resolveApplicationBuildContext({
    repositoryRoot: input.repositoryRoot,
    args: ["--env", "production"],
    parentEnvironment: environment,
  });
  if (resolved.context.configuration.delivery.preview || resolved.context.configuration.publishing.preview) {
    throw new ReleaseCandidateError("preview_enabled", "首版 App 交付必须关闭 Preview delivery 与 publishing");
  }
  const required: readonly (readonly [string, string | undefined])[] = [
    ["APPLE_CERTIFICATE", environment.APPLE_CERTIFICATE],
    ["APPLE_CERTIFICATE_PASSWORD", environment.APPLE_CERTIFICATE_PASSWORD],
    ["APPLE_ID", environment.APPLE_ID],
    ["APPLE_PASSWORD", environment.APPLE_PASSWORD],
    ["APPLE_TEAM_ID", environment.APPLE_TEAM_ID],
  ];
  const missing = required.filter(([, value]) => !value).map(([name]) => name);
  if (resolved.context.configuration.updater.enabled && !environment.TAURI_SIGNING_PRIVATE_KEY) {
    missing.push("TAURI_SIGNING_PRIVATE_KEY");
  }
  return { missing };
}
