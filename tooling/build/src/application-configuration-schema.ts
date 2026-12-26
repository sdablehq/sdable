import { Ajv, type ErrorObject } from "ajv";
import { ApplicationConfigurationError } from "./application-configuration-errors.ts";
import type { ApplicationConfigurationInput, ApplicationEnvironment } from "./application-configuration-types.ts";

type ObjectSchema = { type: string; properties: Record<string, unknown>; required?: string[]; additionalProperties: false };
const string = { type: "string", minLength: 1 };
const seconds = { type: "integer", minimum: 1, maximum: 2_147_483_647 };
const object = (properties: Record<string, unknown>, required = Object.keys(properties)): ObjectSchema => ({
  type: "object", properties, required, additionalProperties: false,
});

const delivery = object({
  tilt: object({ catalogUrl: string }),
  cua: object({ catalogUrl: string }),
  speech: object({ catalogUrl: string }),
  kata: object({ catalogUrl: string }),
  preview: object({ catalogUrl: string }),
  publicKeyFile: string,
  connectTimeoutSeconds: seconds,
  requestTimeoutSeconds: seconds,
}, ["tilt", "cua", "speech", "kata", "publicKeyFile", "connectTimeoutSeconds", "requestTimeoutSeconds"]);
const updater = object({
  enabled: { type: "boolean" }, endpoint: string, publicKeyFile: string, requestTimeoutSeconds: seconds,
}, ["enabled", "requestTimeoutSeconds"]);
const connectors = object({
  catalogPackage: { const: "@sdable/connector-catalog" }, catalogTag: { enum: ["test", "stable"] },
  checkIntervalSeconds: { type: "integer", minimum: 1, maximum: 4_294_967_295 }, npmRegistry: string,
});
const publishing = object({
  tilt: object({ artifactBaseUrl: string }),
  cua: object({ artifactBaseUrl: string }),
  preview: object({ artifactBaseUrl: string }),
  updater: object({ artifactBaseUrl: string }),
}, ["tilt", "cua", "updater"]);

const schema = {
  ...object({ delivery, updater, connectors, publishing }),
  allOf: [{
    if: { properties: { updater: { properties: { enabled: { const: true } }, required: ["enabled"] } } },
    then: { properties: { updater: { required: ["endpoint", "publicKeyFile"] } } },
  }],
};

function partial(input: unknown): unknown {
  if (Array.isArray(input)) return input.map(partial);
  if (input === null || typeof input !== "object") return input;
  return Object.fromEntries(Object.entries(input).filter(([key]) => key !== "required").map(([key, value]) => [key, partial(value)]));
}

const ajv = new Ajv({
  allErrors: true, strict: false, verbose: false,
  useDefaults: false, coerceTypes: false, removeAdditional: false,
});
const complete = ajv.compile<ApplicationConfigurationInput>(schema);
const layer = ajv.compile(partial(object({ delivery, updater, connectors, publishing })) as object);
const defaults = ajv.compile(object({
  delivery: object({ connectTimeoutSeconds: seconds, requestTimeoutSeconds: seconds }),
  updater: object({ requestTimeoutSeconds: seconds }),
  connectors: object({ catalogPackage: { const: "@sdable/connector-catalog" },
    checkIntervalSeconds: { type: "integer", minimum: 1, maximum: 4_294_967_295 } }),
}));

function field(error: ErrorObject): string {
  const member = error.keyword === "required" ? error.params.missingProperty :
    error.keyword === "additionalProperties" ? error.params.additionalProperty : undefined;
  return [error.instancePath.split("/").filter(Boolean).join("."), typeof member === "string" ? member : ""]
    .filter(Boolean).join(".") || "configuration";
}

export function validateConfigurationStructure(
  input: unknown,
  context: { environment: ApplicationEnvironment; source: string; sources?: Readonly<Record<string, string>> },
  kind: "complete" | "layer" | "defaults",
): asserts input is ApplicationConfigurationInput {
  const validator = kind === "complete" ? complete : kind === "defaults" ? defaults : layer;
  if (validator(input)) return;
  const error = (validator.errors ?? []).find(item => item.keyword !== "if");
  const location = error ? field(error) : "configuration";
  const source = configurationFieldSource(location, context.sources ?? {}, context.source);
  throw new ApplicationConfigurationError({
    environment: context.environment, field: publicField(location), source, reason: "structure_invalid",
  });
}

export function configurationFieldSource(field: string, sources: Readonly<Record<string, string>>, fallback: string): string {
  for (let current = field; current; current = current.slice(0, current.lastIndexOf("."))) {
    const source = sources[current];
    if (source !== undefined) return source;
    if (!current.includes(".")) break;
  }
  return fallback;
}

function publicField(location: string): string {
  let current: unknown = schema;
  const known: string[] = [];
  for (const member of location.split(".")) {
    const properties = current !== null && typeof current === "object" && "properties" in current
      ? current.properties as Record<string, unknown> : undefined;
    if (!properties || !Object.hasOwn(properties, member)) break;
    known.push(member);
    current = properties[member];
  }
  return known.join(".") || "configuration";
}
