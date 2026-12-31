import { invoke } from "../../lib/desktopInvoke";

export type Profile = { id: string; name: string; retired: boolean };
export type Space = {
  id: string;
  title: string;
  owner: string;
  created: number;
  archived: boolean;
  pinned: boolean;
  waiting: boolean;
  assignable: boolean;
  lastHuman: number;
  lastNote: number | null;
  running: boolean;
  needsInput: boolean;
  sessions: number;
  notes: number;
};
export type DirectionIndex = {
  spaces: Space[];
  profiles: Profile[];
  links: { session: string; space: string; title: string | null; archived: boolean }[];
};
export type Category = "idea" | "finding";
export type Insight = {
  id: string;
  category: Category;
  text: string;
  recorder: string;
  proposer: string;
  cited: boolean;
  source: string | null;
  replaces: string | null;
  supersededBy: string | null;
  created: number;
};
export type Conversation = {
  dispatchOrigin?: string | null;
  attached?: number;
  id: string;
  title: string | null;
  source: string | null;
  gap: boolean;
  inherited: number;
  archived: boolean;
};
export type Consultation = { id: string; question: string; answer: string | null; from: string; to: string };
export type Material = { path: string; content: string; encoding?: "utf8" | "base64" };
export type Bundle = { files: Material[]; workspace: Material[] };
export type Version = {
  snapshot?: number | null;
  manifest?: string;
  id: string;
  artifact: string;
  title: string;
  kind: "web" | "document";
  number: number;
  entry: string;
  source: string | null;
  created: number;
  retained: boolean;
  final: boolean;
  available: boolean;
};
export type WorkingCopy = Pick<Version, "title" | "kind" | "entry" | "source" | "created" | "id" | "manifest"> & {
  revision: number;
};
export type PreviewContent = Version | WorkingCopy;
export const isWorkingCopy = (item: PreviewContent): item is WorkingCopy => "revision" in item;
export const available = (item: PreviewContent) => isWorkingCopy(item) || item.available;
export type Experiment = {
  workspace?: WorkingCopy | null;
  originSpace?: string | null;
  id: string;
  space: string;
  title: string;
  source: string | null;
  created: number;
  finished: number | null;
  revision: number;
  versions: Version[];
};
type Target = { space: string; experiment: string; revision: number };
export type WorkspaceUpdate = Target & {
  kind: "updateExperiment";
  title: string;
  format: Version["kind"];
  entry: string;
  files: Material[];
  workspace?: Material[];
};
export type RelatedChange = {
  id: string;
  title: string;
  stage: import("../../types/change").ChangeStage;
  initiative?: string | null;
  created?: number | null;
  entered?: number | null;
  times?: Partial<Record<import("../../types/change").ChangeStage, number>> | null;
};
export type Detail = {
  decisions?: { action: "retain" | "finalize"; version: string; created: number }[];
  changes?: RelatedChange[];
  experiments?: Experiment[];
  sessions: Conversation[];
  notes: Insight[];
  consultations: Consultation[];
};
export type Excerpt = { kind: string; source: string; event: string; revision: number; text: string; images: number };
export type Matches = { results: (Excerpt & { space: string; session: string })[]; next: number | null };
export type Update =
  | { kind: "startExperiment"; space?: string; title: string }
  | { kind: "setRelation"; linked: boolean; space: string; from?: string; experiment?: string; change?: string }
  | WorkspaceUpdate
  | (Target & { kind: "extractArtifact" })
  | (Target & { kind: "finishExperiment"; keep: string[] })
  | { kind: "create"; title: string; idea: string | null; profile: string | null; attach: boolean }
  | { kind: "continue"; title: string; space: string }
  | { kind: "assign"; space: string; profile: string }
  | { kind: "rename"; profile: string; name: string }
  | { kind: "retire"; profile: string }
  | { kind: "mark"; space: string; pinned?: boolean; waiting?: boolean; archived?: boolean }
  | { kind: "record"; space: string; text: string; category: Category; replaces: string | null }
  | { kind: "relocate"; note: string; from: string; space: string }
  | { kind: "ask"; recipient: string; question: string };

export type Write = (update: Update, source?: string) => Promise<string>;
export const readIndex = (projectId: string) =>
  invoke<DirectionIndex>("read_exploration", { projectId, query: { kind: "index" } });
export const readSpace = (projectId: string, space: string) =>
  invoke<Detail>("read_exploration", { projectId, query: { kind: "space", space } });
export const readVersion = (projectId: string, space: string, version: string) =>
  invoke<Version>("read_exploration", { projectId, query: { kind: "artifact", space, version, mode: "metadata" } });
export const readArtifact = (projectId: string, space: string, version: string) =>
  invoke<Bundle>("read_exploration", {
    projectId,
    query: { kind: "artifact", space, version, mode: "preview" },
  });
export const readWorkingCopy = (
  projectId: string,
  space: string,
  experiment: string,
  revision: number,
  editing: boolean,
) =>
  invoke<Bundle>("read_exploration", {
    projectId,
    query: { kind: "workspace", space, experiment, revision, mode: editing ? "editable" : "preview" },
  });
export const readSource = (projectId: string, note: string) =>
  invoke<Excerpt>("read_exploration", { projectId, query: { kind: "source", note } });
export const findText = (projectId: string, query: string, profile: string | null, before: number) =>
  invoke<Matches>("read_exploration", { projectId, query: { kind: "search", query, profile, before } });
export const write = (projectId: string, action: Update, sessionId?: string, request: string = crypto.randomUUID()) =>
  invoke<string>("update_exploration", {
    projectId,
    action,
    sessionId: sessionId ?? null,
    request,
  });
export const identity = (index: DirectionIndex, id: string, zh: boolean) =>
  id === "human" ? (zh ? "我" : "Me") : (index.profiles.find((profile) => profile.id === id)?.name ?? "Agent");
const timestampOptions = { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" } as const;
const cnTime = new Intl.DateTimeFormat("zh-CN", timestampOptions);
const enTime = new Intl.DateTimeFormat("en-US", timestampOptions);
export const time = (stamp: number, zh: boolean) => (zh ? cnTime : enTime).format(stamp);

export type Catalog = {
  experiments: Experiment[];
  changes: (RelatedChange & { pending: boolean; running: boolean })[];
  conversations: (Pick<Conversation, "id" | "title" | "dispatchOrigin"> & {
    space: string | null;
    lastTurn?: number | null;
    pending: boolean;
    running: boolean;
  })[];
  experimentSpaces: { experiment: string; space: string }[];
  changeSpaces: { change: string; space: string }[];
  priorSpaces?: { kind: "change" | "experiment"; id: string; space: string }[];
  spaceSources?: { space: string; session: string }[];
  changeSources?: { change: string; session: string }[];
  experimentChanges: { experiment: string; change: string }[];
  references: { version: string; experiment: string; change: string }[];
};
export const readCatalog = (projectId: string) =>
  invoke<Catalog>("read_exploration", { projectId, query: { kind: "catalog" } });

export function versionName(version: PreviewContent, zh: boolean) {
  if (isWorkingCopy(version)) return version.title;
  if (version.snapshot) return version.title + " · " + time(version.created, zh);
  return version.title + " · V" + version.number;
}
