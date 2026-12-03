import type { template } from "@sdable/service-runtime/configuration";
import type { configurationDescriptor } from "@sdable/service-runtime/configuration-schema";
export type WorkspaceFixtureInputs = {
  configs: Record<string, ReturnType<typeof template>>;
  descriptors: Record<string, ReturnType<typeof configurationDescriptor>>;
  enumDescriptor: ReturnType<typeof configurationDescriptor>;
};
