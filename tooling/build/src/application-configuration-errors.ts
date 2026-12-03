import { randomUUID } from "node:crypto";
import type { ApplicationEnvironment } from "./application-configuration-types.ts";

export type ConfigurationErrorReason =
  | "environment_argument"
  | "input_missing"
  | "input_unreadable"
  | "input_invalid_json"
  | "structure_invalid"
  | "local_override_forbidden"
  | "source_invalid"
  | "timeout_invalid"
  | "public_key_invalid";

export class ApplicationConfigurationError extends Error {
  readonly code = "application_configuration_invalid";
  readonly errorId = randomUUID();
  readonly data: {
    readonly environment: ApplicationEnvironment | "unselected";
    readonly field: string;
    readonly source: string;
    readonly reason: ConfigurationErrorReason;
  };

  constructor(data: ApplicationConfigurationError["data"]) {
    super(`Application configuration ${data.reason}: ${data.environment}, ${data.field}, ${data.source}`);
    this.name = "ApplicationConfigurationError";
    this.data = Object.freeze(data);
  }
}
