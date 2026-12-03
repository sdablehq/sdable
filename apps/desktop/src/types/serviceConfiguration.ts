import type { JsonSchema, UISchemaElement } from "@jsonforms/core";

export interface ServiceConfigurationDescriptor {
  schemaVersion: 1;
  schema: JsonSchema;
  uiSchema: UISchemaElement;
  translations: Record<"zh-CN" | "en-US", Record<string, string>>;
}
