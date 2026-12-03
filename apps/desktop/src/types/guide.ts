export type GuideStatus = "draft" | "accepted";
export type GuideSource = "humanGuided" | "agentDiscovered";

export interface GuideRecord {
  id: string;
  projectId: string;
  revision: number;
  status: GuideStatus;
  title: string;
  body: string;
  source: GuideSource;
  createdChangeId?: string | null;
  acceptedAtMs?: number | null;
}

export interface GuideDraftInput {
  title: string;
  body: string;
}
