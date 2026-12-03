import { setProjectionUpdatePhase } from "../actions/readAdmission.ts";
import type { ActionExecution } from "../types/action";
import type { AppExitRequest, AppExitResult } from "../types/appExit";
import type { AcceptProgress } from "../types/change";
import type { LogBatch, ProjectStartupTestRun, StartupTestView, StopProjectExecutionResult } from "../types/runtime";
import type { AgentEventPage, AgentTurnResult } from "../types/session";
import type { StartupDiagnostic } from "../types/startup";
import type { PreparationSnapshot } from "../features/projects/useStoragePreparation";
import { ExecutionErrorObserver, executionErrorObserver } from "../actions/executionErrorObserver.ts";
import { reportError, type ErrorReportOptions } from "./errorReporting.ts";
import type { AppResponse } from "./errors";
import { startupFailureSeverity } from "./failureSeverity.ts";

type Report = (error: unknown, options?: ErrorReportOptions) => unknown;
type UpdateResult = { phase: string; error: AppResponse | null; check?: { phase: string; error: AppResponse | null } };
type PendingPreparation = Pick<PreparationSnapshot, "requestId" | "projectId">;

export class ApplicationErrorResults {
  private readonly report: Report;
  readonly executions: ExecutionErrorObserver;
  private readonly startupRuns = new Set<string>();
  private readonly preparations = new Map<string, PendingPreparation>();
  private readonly preparationCursors = new Map<string, { requestId: string; revision: number }>();
  private exitGeneration = 0;
  private exitPhase: AppExitRequest["phase"] | null = null;
  private updateLiveObservation = 0;
  private latestUpdateCommand = 0;
  private updateGeneration = 0;
  private updatePhase = "";
  private updateCheckGeneration = 0;
  private updateCheckPhase = "";

  constructor(report: Report = reportError, executions = executionErrorObserver) {
    this.report = report;
    this.executions = executions;
  }

  observePreparation(snapshot: PreparationSnapshot | null) {
    if (!snapshot) return;
    const scope = snapshot.projectId ?? "application";
    const previous = this.preparationCursors.get(scope);
    if (previous && (previous.revision > snapshot.revision
      || previous.revision === snapshot.revision && previous.requestId !== snapshot.requestId)) return;
    this.preparationCursors.set(scope, { requestId: snapshot.requestId, revision: snapshot.revision });
    if (snapshot.status === "preparing") this.preparations.set(scope, snapshot);
    else this.preparations.delete(scope);
    if (snapshot.status === "blocked" && snapshot.error) {
      this.report(snapshot.error, { observationKey: `preparation:${snapshot.requestId}` });
    }
  }

  observeExit(result: AppExitRequest | AppExitResult | null) {
    if (!result) return;
    if ("phase" in result) {
      if (["awaitingConfirmation", "waitingForPreparation", "stoppingWork"].includes(result.phase)
        && (this.exitPhase === null || this.exitPhase === "failed")) this.exitGeneration++;
      this.exitPhase = result.phase;
    }
    const failures = result.diagnostics?.length ? result.diagnostics : result.failures;
    failures.forEach((failure, index) => this.report(failure, { observationKey: `exit:${this.exitGeneration}:${index}` }));
  }

  updateSnapshotBasis(): number { return this.updateLiveObservation; }

  observeUpdate(result: UpdateResult | null, snapshot?: { basis: number; commandSequence: number }) {
    if (!result) return;
    const current = snapshot === undefined || (snapshot.basis === this.updateLiveObservation
      && snapshot.commandSequence >= this.latestUpdateCommand);
    if (snapshot === undefined) this.updateLiveObservation++;
    else if (current) this.latestUpdateCommand = snapshot.commandSequence;
    if (current) {
      setProjectionUpdatePhase(result.phase);
      if (["downloading", "stopping"].includes(result.phase) && result.phase !== this.updatePhase) this.updateGeneration++;
      this.updatePhase = result.phase;
    }
    if (result.error) this.report(result.error, { observationKey: `update:${this.updateGeneration}` });
    if (result.check) {
      if (current) {
        if (result.check.phase === "checking" && this.updateCheckPhase !== "checking") this.updateCheckGeneration++;
        this.updateCheckPhase = result.check.phase;
      }
      if (result.check.error) this.report(result.check.error, { observationKey: `update-check:${this.updateCheckGeneration}`, severity: "warning" });
    }
  }

  private observeStartupRun(run: ProjectStartupTestRun | null, current: boolean) {
    if (!run) return;
    if (run.status === "running" || current) this.startupRuns.add(run.id);
    if (run.status !== "failed" || !this.startupRuns.has(run.id)) return;
    if (run.diagnostic || run.error) this.report(run.diagnostic ?? run.error, { observationKey: `startup-test:${run.id}` });
    for (const node of run.nodes) {
      if (node.status === "failed" && (node.diagnostic || node.error)) {
        this.report(node.diagnostic ?? node.error, { observationKey: `startup-test:${run.id}:${node.service.id}` });
      }
    }
  }

  private observeAgentTurn({ turn, session }: AgentTurnResult) {
    if (turn.actionExecutionId) this.executions.track({ projectId: session.projectId, executionId: turn.actionExecutionId });
    else if (turn.status === "failed" && turn.error) this.report(turn.error, { observationKey: `turn:${turn.sessionId}:${turn.id}` });
  }

  observeStartupDiagnostic(diagnostic: StartupDiagnostic) {
    this.report({ code: diagnostic.code, message: diagnostic.summary, data: diagnostic.data ?? { technicalDetail: diagnostic.technicalDetail } }, {
      observationKey: `startup:${diagnostic.id}`, severity: startupFailureSeverity(diagnostic),
    });
  }

  observeCommand(command: string, args: unknown, result: unknown, requestKey: string, updateSnapshot?: { basis: number; commandSequence: number }) {
    const input = (args ?? {}) as Record<string, unknown>;
    switch (command) {
      case "preview_runtime_action": {
        const receipt = result as { executionId: string };
        this.executions.track({ projectId: input.projectId as string, executionId: receipt.executionId });
        break;
      }
      case "get_preview_runtime_status": {
        const execution = (result as { execution?: ActionExecution | null }).execution;
        if (input.executionId && execution?.id !== input.executionId) break;
        this.executions.observe(execution, input.executionId ? "current" : "history");
        break;
      }
      case "list_action_executions":
        for (const execution of result as ActionExecution[]) this.executions.observe(execution);
        break;
      case "verify_candidate":
        this.executions.observe(result as ActionExecution, "current");
        break;
      case "test_project_startup":
        this.observeStartupRun(result as ProjectStartupTestRun, true);
        break;
      case "get_project_startup_test":
        this.observeStartupRun((result as StartupTestView).run, false);
        break;
      case "get_startup_preparation":
      case "get_project_preparation":
      case "prepare_project":
      case "retry_startup_preparation":
      case "retry_project_preparation":
        this.observePreparation(result as PreparationSnapshot | null);
        break;
      case "get_app_exit_request":
      case "resolve_app_exit":
        this.observeExit(result as AppExitRequest | AppExitResult | null);
        break;
      case "get_app_update":
      case "check_app_update":
      case "install_app_update":
        this.observeUpdate(result as UpdateResult, updateSnapshot);
        break;
      case "stop_project_execution":
        for (const failure of (result as StopProjectExecutionResult).failures) {
          this.report(failure.diagnostic ?? failure.error, {
            observationKey: `${requestKey}:${failure.target}:${failure.resourceId}:${failure.serviceId ?? ""}`,
          });
        }
        break;
      case "accept_change":
      case "recover_accept": {
        const progress = result as AcceptProgress;
        if (progress.failed && progress.failure) this.report(progress.failure, {
          observationKey: `accept:${progress.projectId}:${progress.changeId}:${progress.commandId}`,
        });
        break;
      }
      case "read_attempt_service_logs":
        for (const batch of (result as LogBatch[] | null) ?? []) {
          if (batch.error) this.report(batch.error, { observationKey: `${requestKey}:log:${batch.source}`, severity: "warning" });
        }
        break;
      case "get_startup_diagnostics":
        for (const diagnostic of result as StartupDiagnostic[]) this.observeStartupDiagnostic(diagnostic);
        break;
      case "start_and_send_agent_message": {
        const receipt = result as Pick<AgentTurnResult, "session" | "eventCount"> | AgentTurnResult;
        if ("turn" in receipt) this.observeAgentTurn(receipt);
        break;
      }
      case "send_agent_message":
      case "edit_interrupted_agent_message":
        this.observeAgentTurn(result as AgentTurnResult);
        break;
      case "list_agent_events": {
        const page = result as AgentEventPage;
        if (page.historyError) this.report(page.historyError, {
          observationKey: `history-read:${input.sessionId}:${page.historySnapshotGeneration}`, severity: "warning",
        });
        break;
      }
    }
  }

  pendingPreparations(): PendingPreparation[] { return [...this.preparations.values()]; }
  exitPending(): boolean { return this.exitPhase !== null && !["failed", "finishing", "awaitingConfirmation"].includes(this.exitPhase); }
  updatePending(): boolean { return this.updateCheckPhase === "checking" || ["downloading", "stopping", "installing"].includes(this.updatePhase); }
}

export const applicationErrorResults = new ApplicationErrorResults();
