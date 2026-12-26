export interface SdableTestCatalog {
  schemaVersion: 1;
  scenarioBasis: {
    [k: string]: {
      [k: string]: {
        text: string;
        scenarios: {
          [k: string]: string;
        };
      };
    };
  };
  testSets: {
    id: string;
    title: string;
    description: string;
    scope: {
      specs?: string[];
      requirements?: {
        capability: string;
        requirement: string;
      }[];
      scenarioIds?: string[];
      definitionIds?: string[];
      engineeringDefinitionIds?: string[];
      capabilities?: ("mechanical" | "native" | "agent" | "upgrade")[];
      tags?: string[];
      query?: string;
    };
  }[];
  definitions: {
    materialInputs: (
      | "browser-chromium"
      | "tilt"
      | "desktop-build"
      | "resource-host"
      | "openspec-runtime"
      | "preview-tauri"
      | "preview-web"
      | "desktop-app"
      | "legacy-preview-archives"
      | "cargo-nextest"
      | "codex-tools"
      | "claude-tools"
      | "cursor-tools"
      | "opencode-tools"
      | "native-node"
      | "cua-driver"
    )[];
    id: string;
    title: string;
    description: string;
    collection: string;
    layer: string;
    live?: boolean;
    coverage: (
      | {
          type: "openspec-scenario";
          capability: string;
          requirement: string;
          scenario: string;
        }
      | {
          type: "engineering-policy";
          policy: string;
        }
    )[];
    steps: {
      command: string;
      args: string[];
      adapter: "vitest" | "cargo-test" | "process";
      expected: {
        exitCode: number;
        stdoutIncludes?: string;
      };
      env?: {
        [k: string]: string;
      };
      source?: string;
      repeat?: number;
    }[];
    capabilities: ("mechanical" | "native" | "agent" | "upgrade")[];
    zones: string[];
    implementation: "implemented" | "unimplemented";
    conditions: {
      platforms: ("darwin" | "linux" | "win32")[];
      env: string[];
      files: string[];
    };
    parameters: {
      [k: string]: string;
    };
    resources: {
      cpu: number;
      memoryMb: number;
      locks: string[];
      providerSlots: number;
      providerCalls: number;
    };
    timeoutMs: number;
  }[];
}
