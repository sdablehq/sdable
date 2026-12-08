import { spawnSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { ReleaseCandidateError } from "./candidate.ts";

export interface NotarizationCredentials {
  readonly appleId: string;
  readonly password: string;
  readonly teamId: string;
}

export interface CommandOutput {
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
}

export type CommandRunner = (command: string, args: readonly string[]) => CommandOutput;

export interface NotarizedImage {
  readonly path: string;
  readonly submissionId: string;
}

function runProcess(command: string, args: readonly string[]): CommandOutput {
  const result = spawnSync(command, [...args], { encoding: "utf8" });
  if (result.error) return { status: 1, stdout: "", stderr: result.error.message };
  return { status: result.status ?? 1, stdout: result.stdout ?? "", stderr: result.stderr ?? "" };
}

export function installerImages(directory: string): string[] {
  if (!existsSync(directory)) return [];
  return readdirSync(directory)
    .filter(name => name.endsWith(".dmg"))
    .sort()
    .map(name => join(directory, name));
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function submission(stdout: string): { readonly status: string; readonly id?: string } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(stdout);
  } catch (error) {
    throw new ReleaseCandidateError("invalid_notarization_response", "公证结果不是 JSON", { stdout }, { cause: error });
  }
  if (!isRecord(parsed) || typeof parsed.status !== "string") {
    throw new ReleaseCandidateError("invalid_notarization_response", "公证结果缺少状态", { stdout });
  }
  return typeof parsed.id === "string"
    ? { status: parsed.status, id: parsed.id }
    : { status: parsed.status };
}

function notarizeImage(image: string, credentials: NotarizationCredentials, run: CommandRunner): NotarizedImage {
  const result = run("xcrun", [
    "notarytool", "submit", image,
    "--apple-id", credentials.appleId,
    "--password", credentials.password,
    "--team-id", credentials.teamId,
    "--wait",
    "--output-format", "json",
  ]);
  if (result.status !== 0) {
    throw new ReleaseCandidateError("notarization_failed", `公证提交失败：${image}`, {
      image,
      stderr: result.stderr,
    });
  }
  const notarization = submission(result.stdout);
  if (notarization.status !== "Accepted") {
    const log = notarization.id
      ? run("xcrun", [
        "notarytool", "log", notarization.id,
        "--apple-id", credentials.appleId,
        "--password", credentials.password,
        "--team-id", credentials.teamId,
      ])
      : undefined;
    const details = [log?.stdout, log?.stderr].filter(value => value?.trim()).join("\n");
    throw new ReleaseCandidateError("notarization_rejected", `公证未通过（${notarization.status}）：${image}`, {
      image,
      status: notarization.status,
      ...(notarization.id ? { submission: notarization.id } : {}),
      ...(details ? { log: details } : {}),
    });
  }
  for (const step of [
    { label: "staple", command: "xcrun", args: ["stapler", "staple", image] },
    { label: "staple_validate", command: "xcrun", args: ["stapler", "validate", image] },
    { label: "gatekeeper", command: "spctl", args: ["--assess", "--type", "open", "--context", "context:primary-signature", "--verbose=4", image] },
  ]) {
    const checked = run(step.command, step.args);
    if (checked.status !== 0) {
      throw new ReleaseCandidateError(`${step.label}_failed`, `DMG 验证失败（${step.label}）：${image}`, {
        image,
        step: step.label,
        stderr: checked.stderr,
      });
    }
  }
  return { path: image, submissionId: notarization.id ?? "" };
}

export function notarizeInstallerImages(input: {
  readonly directory: string;
  readonly credentials: NotarizationCredentials;
  readonly run?: CommandRunner;
}): NotarizedImage[] {
  const run = input.run ?? runProcess;
  const images = installerImages(input.directory);
  if (!images.length) {
    throw new ReleaseCandidateError("missing_dmg", `未找到可公证的 DMG：${input.directory}`, { directory: input.directory });
  }
  return images.map(image => notarizeImage(image, input.credentials, run));
}

function requiredCredential(environment: NodeJS.ProcessEnv, name: string): string {
  const value = environment[name]?.trim();
  if (!value) {
    throw new ReleaseCandidateError("missing_credentials", `缺少公证凭据：${name}`, { missing: [name] });
  }
  return value;
}

export function notarizationCredentials(environment: NodeJS.ProcessEnv = process.env): NotarizationCredentials {
  return {
    appleId: requiredCredential(environment, "APPLE_ID"),
    password: requiredCredential(environment, "APPLE_PASSWORD"),
    teamId: requiredCredential(environment, "APPLE_TEAM_ID"),
  };
}
