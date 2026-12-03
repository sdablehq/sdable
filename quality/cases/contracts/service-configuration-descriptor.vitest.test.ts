import assert from "node:assert/strict";
import { test } from "vitest";
import { configurationDescriptor } from "@sdable/service-runtime/configuration-schema";
import { admitServiceConfigurationDescriptor } from "../../../apps/desktop/src/features/settings/serviceConfigurationDescriptor.ts";

const web = () => structuredClone(configurationDescriptor("web"));

test("shipped web and tauri descriptions are admitted", () => {
  for (const bundle of ["web", "tauri"]) {
    const descriptor = configurationDescriptor(bundle);
    assert.equal(admitServiceConfigurationDescriptor(descriptor).schemaVersion, 1);
  }
});

test("unknown protocol, executable fields, refs and formats fail before rendering", () => {
  for (const mutate of [
    (value: any) => { value.schemaVersion = 2; },
    (value: any) => { value.html = "<script>run()</script>"; },
    (value: any) => { value.schema.$ref = "https://example.invalid/schema"; },
    (value: any) => { value.schema.properties.start.format = "uri"; },
    (value: any) => { value.schema.properties["start.command"] = { type: "string" }; },
    (value: any) => { value.uiSchema.elements[0].elements[0].options = { javascript: "run()" }; },
  ]) {
    const descriptor = web(); mutate(descriptor);
    assert.throws(() => admitServiceConfigurationDescriptor(descriptor), /Unsupported service configuration/);
  }
});

test("unknown controls, missing scope and malformed SHOW rules fail closed", () => {
  for (const mutate of [
    (value: any) => { value.uiSchema.elements[0].elements[0].type = "CustomControl"; },
    (value: any) => { value.uiSchema.elements[0].elements[0].scope = "#/properties/missing"; },
    (value: any) => { value.uiSchema.elements[2].elements[0].rule.effect = "ENABLE"; },
    (value: any) => { value.uiSchema.elements[2].elements[0].rule.condition.failWhenUndefined = false; },
    (value: any) => { value.uiSchema.elements[2].elements[0].rule.condition.schema = { format: "javascript" }; },
  ]) {
    const descriptor = web(); mutate(descriptor);
    assert.throws(() => admitServiceConfigurationDescriptor(descriptor), /Unsupported service configuration/);
  }
});
