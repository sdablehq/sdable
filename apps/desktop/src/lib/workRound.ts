import { invoke } from "./desktopInvoke";
import type { Locale } from "../i18n/locales";
import type { ResumeChangeExecutionResult } from "../types/runtime";

export type WorkflowControl = {
  changeId: string;
  playing: boolean;
  reason?: string;
  updatedAtMs: number;
};

export function getWorkRoundControl(projectId: string, changeId: string): Promise<WorkflowControl> {
  return invoke("get_work_round_control", { projectId, changeId });
}

export type WorkRoundProjection = {
  round: null | {
    roundId: string; ordinal: number; role: "worker" | "reviewer" | "closed";
    expectedOutcome: "readyOrBlockerCommand" | "independentReview" | "formalReview";
    workerSessionId: string; reviewSessionId: string | null; submissionId: string | null;
    submissionStatus: "working" | "completed" | "failed" | null;
    outcome: string | null; createdAtMs: number; closedAtMs: number | null;
  };
  history: {
    roundId: string; ordinal: number; workerSessionId: string; reviewSessionId: string | null;
    submissionId: string | null;
    submissionStatus: "working" | "completed" | "failed" | null;
    submissionResultReason: string | null;
    submissionRequestKey: string | null; submissionCreatedAtMs: number | null;
    outcome: string | null; stopReason: string | null;
    reviewApproved: boolean | null; reviewReason: string | null;
    handoffId: string | null; handoffReason: string | null; handoffDelivered: boolean | null;
    createdAtMs: number; closedAtMs: number | null;
  }[];
};

export async function getWorkRoundProjection(projectId: string, changeId: string, roundIds?: string[]): Promise<WorkRoundProjection> {
  return invoke<WorkRoundProjection>("get_work_round_projection", { projectId, changeId, ...(roundIds ? { roundIds } : {}) });
}

export function getWorkRoundPlayRoute(projectId: string, changeId: string): Promise<"play" | "resume" | "recoverStartup"> {
  return invoke("get_work_round_play_route", { projectId, changeId });
}

export async function setWorkRoundPlayback(projectId: string, changeId: string, playing: boolean, commandId: string): Promise<WorkflowControl> {
  return invoke("set_work_round_playback", { projectId, changeId, playing, commandId });
}


export function startWorkRoundPlayback(projectId: string, changeId: string, expectedRevision: number, outputLocale: Locale, commandId: string): Promise<ResumeChangeExecutionResult> {
  return invoke("set_work_round_playback", { projectId, changeId, playing: true, commandId, startup: { expectedRevision, outputLocale } });
}
