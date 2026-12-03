import { fileURLToPath } from "node:url";
import { ACTION_MODULES, type ActionModuleDomain } from "../src/actions/moduleRegistry.ts";

export const FRONTEND_CHUNK_LIMIT = 500_000;
export const MERMAID_PARSER_CHUNK_LIMIT = 700_000;
export const isMermaidParserChunk = (file: string) => /^mermaid-parser-[A-Za-z0-9_-]+\.js$/.test(file);

const normalize = (id: string) => id.replaceAll("\\", "/");
const repositoryRoot = normalize(fileURLToPath(new URL("../../../", import.meta.url)));
const includesAny = (id: string, fragments: readonly string[]) => {
  const normalized = normalize(id);
  return fragments.some((fragment) => normalized.includes(fragment));
};

const moduleSources: Record<ActionModuleDomain, readonly string[]> = {
  session: [
    "/src/features/chat/",
    "/src/components/agent/",
    "/src/features/projects/SubagentDetail.tsx",
    "/src/features/projects/SubagentDelegationConversation.tsx",
    "/src/features/projects/subagentDelegationPresentation.ts",
    "/src/features/projects/useAgentTurns.ts",
    "/src/features/projects/useProjectEntryAgentActions.tsx",
    "/src/features/projects/useProjectEntrySessionActions.tsx",
    "/src/features/projects/ProjectSessionRail.tsx",
    "/src/types/session.ts",
    "/src/types/sessionContext.ts",
  ],
  change: [
    "/src/features/projects/ChangeBoard.tsx",
    "/src/features/projects/ChangeDetailWorkspace.tsx",
    "/src/features/projects/changeDetailPresentation.ts",
    "/src/features/projects/changeLifecycle.ts",
    "/src/features/projects/useProjectEntryLifecycleActions.tsx",
    "/src/types/change.ts",
    "/src/types/candidate.ts",
    "/src/types/evidence.ts",
  ],
  preview: [
    "/src/features/projects/UiScenarioPreview.tsx",
    "/src/features/settings/PreviewRuntimePanel.tsx",
    "/src/lib/scenarioPreview.ts",
    "/src/types/previewScenario.ts",
    "/src/types/runtime.ts",
  ],
  behavior: [
    "/src/features/behavior/",
    "/src/types/semantics.ts",
  ],
};

const registrySources = [
  "/src/App.tsx",
  "/src/actions/",
  "/src/features/projects/ProjectEntry.tsx",
  "/src/features/projects/ProjectBoard.tsx",
  "/src/features/projects/ProjectLibrary.tsx",
  "/src/features/projects/useProjectEntryModel.tsx",
  "/src/features/projects/useProjectEntryProjectActions.tsx",
  "/src/features/settings/",
  "/src/lib/desktop.ts",
] as const;

export const FRONTEND_MODULE_CHUNKS = ACTION_MODULES.map((domain) => ({
  name: domain,
  test: (id: string) => includesAny(id, moduleSources[domain]),
  priority: 40,
  includeDependenciesRecursively: false,
  maxSize: 400_000,
}));

export const FRONTEND_REGISTRY_CHUNK = {
  name: "project-registry",
  test: (id: string) => includesAny(id, registrySources),
  priority: 30,
  includeDependenciesRecursively: false,
  maxSize: 400_000,
};

export const FRONTEND_APP_CHUNK = {
  name: "app",
  test: (id: string) => {
    const normalized = normalize(id);
    return normalized.startsWith(repositoryRoot) && !normalized.includes("/node_modules/");
  },
  priority: 0,
  includeDependenciesRecursively: false,
  maxSize: 400_000,
};

export const FRONTEND_VENDOR_CHUNKS = [
  {
    name: "mermaid-parser",
    test: (id: string) => includesAny(id, ["/node_modules/@mermaid-js/parser/dist/chunks/mermaid-parser.core/chunk-FOHPRMQF.mjs"]),
    priority: 20,
    includeDependenciesRecursively: false,
  },
  {
    name: "vendor",
    test: /node_modules[\\/]/,
    priority: 10,
    entriesAware: true,
    maxSize: 400_000,
  },
] as const;
