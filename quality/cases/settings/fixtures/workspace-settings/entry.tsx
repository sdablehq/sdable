import type { WorkspaceFixtureInputs } from "./input";
declare const __workspaceFixtureInputs: WorkspaceFixtureInputs;
import type {
  PreviewBundleStatus,
  ProjectServiceDefinition,
  ProjectStartupTestRun,
} from "@desktop/types/runtime";
import { isRecord } from "../../../../contracts/value";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ERROR_CODES } from "@desktop/lib/errorCatalog";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { template } from "@sdable/service-runtime/configuration";
import type { configurationDescriptor } from "@sdable/service-runtime/configuration-schema";
declare const window: Window &
  typeof globalThis & {
    configs: {
      web: ReturnType<typeof template>;
      backend: ReturnType<typeof template>;
      tauri: ReturnType<typeof template>;
    };
    descriptors: {
      web: ReturnType<typeof configurationDescriptor>;
      tauri: ReturnType<typeof configurationDescriptor>;
    };
    enumDescriptor: ReturnType<typeof configurationDescriptor>;
    bundleVersion: string;
    releaseServiceRead?: () => void;
    releaseServiceSave?: () => void;
    holdServiceSave?: boolean;
    failTest: boolean;
    calls: { name: string; args: Record<string, unknown> }[];
    failSave: boolean;
    failTargets: boolean;
    failInstall: boolean;
    descriptorRecovered: boolean;
    readRetried: boolean;
    stale: boolean;
    refresh: () => void;
  };
import React from "react";
import { createRoot } from "react-dom/client";
import { PreviewBundlesPanel } from "@desktop/features/settings/PreviewBundlesPanel";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { WorkspaceSettingsPanel } from "@desktop/features/settings/WorkspaceSettingsPanel";
import { locales } from "@desktop/i18n/locales";
const { configs, descriptors, enumDescriptor } = __workspaceFixtureInputs;
let services: ProjectServiceDefinition[] = [];
let targets: string[] = [];
let installed = true;
const params = new URL(location.href).searchParams;
window.bundleVersion =
  new URL(location.href).searchParams.get("bundle") ?? "2.0.0";
window.failTest = false;
let testRun: ProjectStartupTestRun | null = null;
window.calls = [];
window.failSave = false;
window.failTargets = false;
window.failInstall = false;
window.descriptorRecovered = false;
if (params.has("dependency"))
  services = [
    {
      formatVersion: 1,
      id: "backend",
      revision: 1,
      name: "backend",
      bundle: { id: "web", version: "1.0.0", digest: "a".repeat(64) },
      configuration: { ...configs.backend! },
      dependsOnServiceIds: [],
      presentation: null,
      timeoutSeconds: 120,
    },
    {
      formatVersion: 1,
      id: "web",
      revision: 1,
      name: "web",
      bundle: { id: "web", version: "1.0.0", digest: "a".repeat(64) },
      configuration: {
        ...configs.web,
        environment:
          "URL=" + String.fromCharCode(36) + "{services.backend.url}",
      },
      dependsOnServiceIds: ["backend"],
      presentation: "embeddedWeb",
      timeoutSeconds: 120,
    },
  ];
mockIPC(
  async (name, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ name, args });
    if (name === "get_projection_invalidation_revision") return 0;
    if (name === "list_project_services") {
      if (params.has("holdRead"))
        await new Promise<void>((resolve) => {
          window.releaseServiceRead = resolve;
        });
      if (params.has("readFailure") && !window.readRetried) {
        window.readRetried = true;
        throw Error("service read failed");
      }
      return structuredClone(services);
    }
    if (name === "get_project_runtime_targets") return targets;
    if (name === "get_workspace_preparation") return { command: "", runs: [] };
    if (name === "get_project_startup_test")
      return {
        run: testRun,
        running: false,
        configurationCurrent: !window.stale,
        blockedReason: null,
        warnings:
          testRun &&
          window.bundleVersion !== testRun.nodes[0]?.service.bundle.version
            ? testRun.nodes.map((n) => ({
                serviceId: n.service.id,
                testedVersion: n.service.bundle.version,
                currentVersion: window.bundleVersion,
              }))
            : [],
      };
    if (name === "test_project_startup") {
      testRun = {
        workspacePath: null,
        finishedAtMs: Date.now(),
        revision: 1,
        id: "test-" + Date.now(),
        startedAtMs: Date.now(),
        projectId: stringArgument(args, "projectId"),
        selectedServiceIds: targets,
        targetRef: stringArgument(args, "targetRef"),
        status: window.failTest ? "failed" : "passed",
        phase: window.failTest ? "start" : "cleanup",
        setupStdout: "setup output",
        setupStderr: "",
        error: window.failTest ? "start refused" : null,
        cleanupComplete: true,
        nodes: services
          .filter((s) => targets.includes(s.id))
          .map((s) => ({
            service: {
              ...structuredClone(s),
              bundle: { ...s.bundle, version: window.bundleVersion },
            },
            status: window.failTest ? "failed" : "passed",
            phase: window.failTest ? "start" : "readiness",
            endpoint: null,
            logs: window.failTest ? "start refused" : "ready",
            error: window.failTest ? "start refused" : null,
          })),
      };
      window.stale = false;
      return testRun;
    }
    if (name === "inspect_tauri_preview_integration")
      return { status: "ready", revision: "r1", changes: [] };
    if (name === "list_tilt")
      return {
        id: "tilt",
        name: "Tilt",
        group: "base",
        sourceKind: "test",
        installed: true,
        ready: true,
        updateAvailable: false,
        version: "0.37.0",
        installedVersion: "0.37.0",
        installedPath: "/fixture/tilt",
        inUse: false,
        cleanupPending: false,
        checked: true,
        checks: [],
      } satisfies import("@desktop/types/runtime").TiltStatus;
    if (name === "list_preview_bundles")
      return (["web", "tauri"] as const).map((id): PreviewBundleStatus => ({
        id,
        name: id,
        group: "preview",
        sourceKind: "test",
        checked: true,
        checks: [],
        installed: installed && (!params.has("webOnly") || id === "web"),
        version: "2.0.0",
        installedVersion:
          installed && window.bundleVersion === "2.0.0"
            ? window.bundleVersion
            : null,
        inUse: false,
        cleanupPending: false,
        updateAvailable: window.bundleVersion === "1.1.12",
        requirements: [],
        ready: installed && window.bundleVersion === "2.0.0",
      }));
    if (name === "upgrade_preview_bundle") {
      window.bundleVersion = "2.0.0";
      return {};
    }
    if (name === "install_preview_bundle") {
      if (window.failInstall) throw Error("download failed");
      installed = true;
      return {};
    }
    if (name === "service_bundle_configuration" && params.has("brokenBundle"))
      throw Error("Bundle schema unavailable");
    if (name === "service_bundle_configuration")
      return {
        bundle: {
          id: stringArgument(args, "bundleId"),
          version: "2.0.0",
          digest: "a".repeat(64),
        },
        result:
          args.action === "schema"
            ? params.has("oldEditor") && !window.descriptorRecovered
              ? {
                  editorProtocolVersion: 2,
                  html: "<script>throw Error('unsafe')</script>",
                }
              : params.has("enum") && stringArgument(args, "bundleId") === "web"
                ? enumDescriptor
                : descriptors[stringArgument(args, "bundleId")]
            : (stringArgument(args, "bundleId") === "tauri"
                ? ["tauri"]
                : ["backend", "web"]
              ).map((id) => ({ id, name: id, configuration: configs[id]! })),
      };
    if (name === "save_project_service") {
      const service = args.service;
      if (!isRecord(service) || !isRecord(service.configuration))
        throw Error("Invalid fixture service input");
      if (service.configuration.environment === "INVALID")
        throw Error("Environment line 1 must use KEY=VALUE");
      if (window.failSave)
        throw {
          code: ERROR_CODES.save_project_service,
          message: "Save project service failed.",
          data: { technicalDetail: "revision conflict" },
        };
      const existing = services.find((s) => s.id === args.serviceId);
      if (existing && args.expectedRevision !== existing.revision)
        throw Error("revision conflict");
      const value: ProjectServiceDefinition = {
        formatVersion: 1,
        name: stringArgument(service, "name"),
        bundle: {
          id: stringArgument(service, "bundleId"),
          version: window.bundleVersion,
          digest: "a".repeat(64),
        },
        configuration: service.configuration,
        dependsOnServiceIds: existing?.dependsOnServiceIds ?? [],
        presentation: null,
        timeoutSeconds: 120,
        id:
          typeof args.serviceId === "string"
            ? args.serviceId
            : "s" + (services.length + 1),
        revision: (existing?.revision ?? 0) + 1,
      };
      services = existing
        ? services.map((s) => (s.id === value.id ? value : s))
        : [...services, value];
      window.refresh?.();
      if (window.holdServiceSave) {
        window.holdServiceSave = false;
        await new Promise<void>((resolve) => { window.releaseServiceSave = resolve; });
      }
      return structuredClone(value);
    }
    if (name === "disconnect_project_service_dependency") {
      const existing = services.find((s) => s.id === args.serviceId);
      if (!existing || args.expectedRevision !== existing.revision)
        throw Error("revision conflict");
      const value = {
        ...existing,
        revision: existing.revision + 1,
        dependsOnServiceIds: existing.dependsOnServiceIds.filter(
          (id) => id !== args.dependencyServiceId,
        ),
      };
      services = services.map((s) => (s.id === value.id ? value : s));
      window.refresh?.();
      return structuredClone(value);
    }
    if (name === "delete_project_service") {
      services = services.filter((s) => s.id !== args.serviceId);
      return services;
    }
    if (name === "set_project_runtime_targets") {
      if (window.failTargets) throw Error("targets rejected");
      const ids = args.serviceIds;
      if (
        !Array.isArray(ids) ||
        !ids.every((id): id is string => typeof id === "string")
      )
        throw Error("Invalid fixture service IDs");
      targets = ids;
      return targets;
    }
    throw Error(name);
  },
  { shouldMockEvents: true },
);
function App() {
  const [revision, setRevision] = React.useState(0);
  window.refresh = () => setRevision((value) => value + 1);
  const t = locales[params.has("en") ? "en-US" : "zh-CN"];
  return (
    <>
      <WorkspaceSettingsPanel previewEnabled
        projectId="p"
        targetRefs={["main"]}
        serviceRevision={revision}
        bundleRevision={revision}
        t={t}
        onServiceChange={async () => {}}
      />
      <PreviewBundlesPanel
        t={t}
        onBundlesChange={() => setRevision((value) => value + 1)}
      />
    </>
  );
}
createRoot(document.getElementById("root")!).render(
  <ErrorNotifications>
    <App />
  </ErrorNotifications>,
);
