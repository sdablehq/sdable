import { inspectCurrentScenarios } from "../spec-scenarios.ts";
import { projectScenarios } from "../scenarios/catalog.ts";
import { inspectRunSelection, runPreview } from "../runner/selection.ts";
import { executionOptionDefaults, executionCapabilities, optionLimits } from "../runner/options.ts";
import { readScenarioEvidence } from "./scenario-evidence.ts";

import type { CatalogRepository } from "../catalog/types.ts";
import type { RunSelectionInput } from "../runner/selection.ts";
import type { RunRead, RunListEntry, WorkbenchOptions } from "./types.ts";
import { isRecord } from "../contracts/value.ts";

const error = (message: string, statusCode = 400) => Object.assign(new Error(message), { statusCode });
const exactObject = (value: unknown, keys: string[]): value is Record<string, unknown> => isRecord(value) && Object.keys(value).every(key => keys.includes(key));
export function validateRunRequest(value: unknown): RunSelectionInput & { selection: string } {
  if (!exactObject(value, ["selection", "scope", "definitionIds", "options"]) || typeof value.selection !== "string") throw error("运行选择无效");
  return { ...value, selection: value.selection } as RunSelectionInput & { selection: string };
}
export async function createDomainApi({ root, repository, listRuns, readRun, maintenanceService }: { root: string; repository: CatalogRepository; listRuns(root: string): RunListEntry[]; readRun(root: string, runId: string): RunRead; maintenanceService?: WorkbenchOptions['maintenanceService'] }) {
  const maintenance = maintenanceService ?? (await import("../maintenance/service.ts")).createMaintenanceService({ root, repository });
  const service = await maintenance;
  const respond = (value: unknown, status = 200) => ({ status, value });
  return {
    maintenance: service,
    async route(method: string | undefined, pathname: string, getBody: () => Promise<unknown>) {
      if ((pathname === "/api/catalog" && method === "PUT") || pathname === "/api/validate") throw error("旧 JSON 编辑入口已移除，请使用测试集表单或场景维护", 410);
      if (pathname === "/api/scenarios" && method === "GET") {
        const { catalog, revision } = repository.loadCatalog(root);
        const projection = projectScenarios(catalog, inspectCurrentScenarios(root));
        const runs = listRuns(root).filter(run => !run.readError).map(run => run.runId);
        const evidence = readScenarioEvidence(root, projection, catalog, runs, readRun);
        return respond({ ...evidence, catalogRevision: revision });
      }
      if (pathname === "/api/testsets" && method === "GET") {
        const { catalog, revision } = repository.loadCatalog(root);
        return respond({ testSets: catalog.testSets, revision });
      }
      if (pathname === "/api/testsets" && method === "PUT") {
        const input = await getBody();
        if (!exactObject(input, ["testSets", "revision"]) || !Array.isArray(input.testSets) || typeof input.revision !== "string") throw error("测试集和版本无效");
        const { catalog } = repository.loadCatalog(root);
        const saved = await repository.saveCatalog(root, { ...catalog, testSets: input.testSets }, input.revision);
        return respond(saved);
      }
      if (pathname === "/api/run-options" && method === "GET") return respond({ defaults: executionOptionDefaults(), capabilities: executionCapabilities, limits: optionLimits });
      if (pathname === "/api/runs/preview" && method === "POST") {
        const input = validateRunRequest(await getBody());
        return respond(runPreview(inspectRunSelection({ ...input, root, repository })));
      }
      if (pathname === "/api/maintenance/preview" && method === "GET") return respond(await service.preview());
      if (pathname === "/api/maintenance" && method === "GET") return respond({ tasks: await service.list() });
      if (pathname === "/api/maintenance" && method === "POST") {
        const input = await getBody();
        if (!exactObject(input, ["expectedRevision", "timeoutMs", "model"])) throw error("维护请求无效：不能指定 Scenario 子集");
        const handle = await service.start(input);
        return respond({ id: handle.id }, 202);
      }
      const match = /^\/api\/maintenance\/([a-zA-Z0-9_-]{1,100})(?:\/(cancel))?$/.exec(pathname);
      if (match && method === "GET" && !match[2]) return respond(await service.read(match[1]!));
      if (match && method === "POST" && match[2] === "cancel") { await service.cancel(match[1]!); return respond({ id: match[1], requested: true }, 202); }
      return null;
    },
  };
}
