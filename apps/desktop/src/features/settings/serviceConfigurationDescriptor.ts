import Ajv from "ajv";
import type { JsonSchema } from "@jsonforms/core";
import type { ServiceConfigurationDescriptor } from "../../types/serviceConfiguration";

type RecordValue = Record<string, unknown>;

const DRAFT_07 = "http://json-schema.org/draft-07/schema#";
const SCHEMA_KEYS = new Set(["$schema", "type", "properties", "required", "additionalProperties", "title", "description", "enum", "const", "minimum", "maximum", "minLength", "maxLength", "pattern", "if", "then", "else", "allOf"]);
const UI_KEYS = new Set(["type", "elements", "scope", "i18n", "label", "rule", "options"]);
const TYPES = new Set(["object", "string", "integer", "number", "boolean"]);
const LAYOUTS = new Set(["Group", "VerticalLayout", "HorizontalLayout"]);
const HINTS = new Set(["command", "environment", "workspacePath"]);

function object(value: unknown, where: string): RecordValue {
  if (!value || typeof value !== "object" || Array.isArray(value) || Object.getPrototypeOf(value) !== Object.prototype) throw new Error(`Unsupported service configuration ${where}`);
  return value as RecordValue;
}

function keys(value: RecordValue, allowed: Set<string>, where: string) {
  for (const key of Object.keys(value)) if (!allowed.has(key) || ["__proto__", "prototype", "constructor"].includes(key)) throw new Error(`Unsupported service configuration ${where}: ${key}`);
}

function scalar(value: unknown): value is string | number | boolean | null {
  return value === null || typeof value === "string" || typeof value === "boolean" || typeof value === "number" && Number.isFinite(value);
}

function schemaNode(value: unknown, where: string, depth = 0): RecordValue {
  if (depth > 12) throw new Error("Service configuration schema is too deep");
  const node = object(value, where);
  keys(node, SCHEMA_KEYS, where);
  if (node.$schema !== undefined && (where !== "schema" || node.$schema !== DRAFT_07)) throw new Error(`Unsupported service configuration ${where} dialect`);
  if (node.type !== undefined && (Array.isArray(node.type) ? !(node.type.length === 2 && node.type[0] === "string" && node.type[1] === "null") : !TYPES.has(String(node.type)))) throw new Error(`Unsupported service configuration ${where} type`);
  for (const key of ["title", "description", "pattern"]) if (node[key] !== undefined && typeof node[key] !== "string") throw new Error(`Invalid service configuration ${where}.${key}`);
  for (const key of ["minimum", "maximum", "minLength", "maxLength"]) if (node[key] !== undefined && (typeof node[key] !== "number" || !Number.isFinite(node[key]) || ((key === "minLength" || key === "maxLength") && (!Number.isInteger(node[key]) || node[key] < 0)))) throw new Error(`Invalid service configuration ${where}.${key}`);
  if (node.enum !== undefined && (!Array.isArray(node.enum) || !node.enum.length || !node.enum.every(scalar))) throw new Error(`Unsupported service configuration ${where}.enum`);
  if (node.const !== undefined && !scalar(node.const)) throw new Error(`Unsupported service configuration ${where}.const`);
  if (node.additionalProperties !== undefined && typeof node.additionalProperties !== "boolean") throw new Error(`Unsupported service configuration ${where}.additionalProperties`);
  if (node.required !== undefined && (!Array.isArray(node.required) || !node.required.every(item => typeof item === "string"))) throw new Error(`Unsupported service configuration ${where}.required`);
  if (node.properties !== undefined) {
    if (node.type !== undefined && node.type !== "object") throw new Error(`Unsupported service configuration ${where}.properties`);
    const properties = object(node.properties, `${where}.properties`);
    for (const [key, child] of Object.entries(properties)) {
      if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key) || key.length > 100 || ["__proto__", "prototype", "constructor"].includes(key)) throw new Error(`Unsupported service configuration property ${key}`);
      schemaNode(child, `${where}.properties.${key}`, depth + 1);
    }
  }
  for (const key of ["if", "then", "else"]) if (node[key] !== undefined) schemaNode(node[key], `${where}.${key}`, depth + 1);
  if (node.allOf !== undefined) {
    if (!Array.isArray(node.allOf) || !node.allOf.length || node.allOf.length > 12) throw new Error(`Unsupported service configuration ${where}.allOf`);
    node.allOf.forEach((child, index) => schemaNode(child, `${where}.allOf.${index}`, depth + 1));
  }
  return node;
}

function fieldAt(schema: RecordValue, pointer: unknown): RecordValue {
  if (typeof pointer !== "string" || !pointer.startsWith("#/properties/")) throw new Error("Unsupported service configuration control scope");
  const parts = pointer.slice(2).split("/").map(part => part.replace(/~1/g, "/").replace(/~0/g, "~"));
  let node = schema;
  if (parts.length % 2 !== 0) throw new Error(`Unsupported service configuration scope ${pointer}`);
  for (let index = 0; index < parts.length; index += 2) {
    if (parts[index] !== "properties" || !parts[index + 1]) throw new Error(`Unsupported service configuration scope ${pointer}`);
    const properties = object(node.properties, "scope properties");
    const property = parts[index + 1];
    node = object(property === undefined ? undefined : properties[property], `scope ${pointer}`);
  }
  return node;
}

function uiNode(value: unknown, schema: RecordValue, depth = 0): RecordValue {
  if (depth > 12) throw new Error("Service configuration layout is too deep");
  const node = object(value, "uiSchema");
  keys(node, UI_KEYS, "uiSchema");
  if (node.i18n !== undefined && (typeof node.i18n !== "string" || !node.i18n)) throw new Error("Unsupported service configuration i18n key");
  if (node.label !== undefined && typeof node.label !== "string" && node.label !== false) throw new Error("Unsupported service configuration label");
  if (node.rule !== undefined) {
    const rule = object(node.rule, "rule"); keys(rule, new Set(["effect", "condition"]), "rule");
    if (rule.effect !== "SHOW") throw new Error("Unsupported service configuration rule");
    const condition = object(rule.condition, "condition"); keys(condition, new Set(["scope", "schema", "failWhenUndefined"]), "condition");
    fieldAt(schema, condition.scope);
    if (condition.failWhenUndefined !== true) throw new Error("Unsupported service configuration condition");
    const match = object(condition.schema, "condition schema"); keys(match, new Set(["const", "enum"]), "condition schema");
    if (!("const" in match) && !("enum" in match) || "const" in match && !scalar(match.const) || "enum" in match && (!Array.isArray(match.enum) || !match.enum.length || !match.enum.every(scalar))) throw new Error("Unsupported service configuration condition schema");
  }
  if (node.type === "Control") {
    const field = fieldAt(schema, node.scope);
    if (!field.type || field.type === "object" || (Array.isArray(field.type) ? !(field.type.length === 2 && field.type[0] === "string" && field.type[1] === "null") : !TYPES.has(String(field.type)))) throw new Error(`Unsupported service configuration control ${node.scope}`);
    if (node.elements !== undefined) throw new Error("Unsupported service configuration control children");
    if (node.options !== undefined) {
      const options = object(node.options, "control options"); keys(options, new Set(["controlHint"]), "control options");
      if (!HINTS.has(String(options.controlHint)) || field.type !== "string" && !(Array.isArray(field.type) && field.type[0] === "string" && field.type[1] === "null")) throw new Error("Unsupported service configuration control hint");
    }
  } else if (LAYOUTS.has(String(node.type))) {
    if (node.scope !== undefined || node.options !== undefined || !Array.isArray(node.elements) || !node.elements.length) throw new Error("Unsupported service configuration layout");
    node.elements.forEach(child => uiNode(child, schema, depth + 1));
  } else throw new Error(`Unsupported service configuration UI type ${String(node.type)}`);
  return node;
}

export function admitServiceConfigurationDescriptor(value: unknown): ServiceConfigurationDescriptor {
  const descriptor = object(value, "descriptor");
  keys(descriptor, new Set(["schemaVersion", "schema", "uiSchema", "translations"]), "descriptor");
  if (descriptor.schemaVersion !== 1) throw new Error("Unsupported service configuration schema version");
  const serialized = JSON.stringify(descriptor);
  if (!serialized || serialized.length > 65536) throw new Error("Service configuration description is too large");
  const schema = schemaNode(descriptor.schema, "schema");
  if (schema.$schema !== DRAFT_07 || schema.type !== "object") throw new Error("Unsupported service configuration schema root");
  uiNode(descriptor.uiSchema, schema);
  const translations = object(descriptor.translations, "translations");
  keys(translations, new Set(["zh-CN", "en-US"]), "translations");
  for (const locale of ["zh-CN", "en-US"]) {
    const entries = object(translations[locale], `${locale} translations`);
    for (const [key, text] of Object.entries(entries)) if (!key || key.length > 160 || typeof text !== "string" || text.length > 1000) throw new Error(`Unsupported service configuration translation ${key}`);
  }
  const ajv = new Ajv({ allErrors: true, strict: false });
  ajv.compile(schema as JsonSchema);
  return descriptor as unknown as ServiceConfigurationDescriptor;
}
