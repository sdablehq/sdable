import type { AgentRuntimeFingerprint } from "../../types/session";
import type { AgentIntent, IntentProjection, ObservationPolicy, IntentSelectionInput, SubagentModelPreference } from "../../types/agentIntent";

export const intents: AgentIntent[] = ["discuss", "draft", "execute", "review", "observe"];
export type Row = IntentSelectionInput & { key: string; saved: boolean; runtimeFingerprint?: AgentRuntimeFingerprint | undefined };
export type IntentDraft = {
  rows: Row[];
  observation: ObservationPolicy;
  nodes: Record<AgentIntent, { selection: Row | null; prompt: string; preferSubagents: boolean; reuseWorker: boolean }>;
  subagentModelPreference: SubagentModelPreference;
};
export const allowsSubagents = (intent: AgentIntent) => intent === "discuss" || intent === "draft" || intent === "execute";
export const executableIntent = (intent: AgentIntent) => intent === "execute";
export const blank = (): Row => ({ key: crypto.randomUUID(), agent: "", model: "", reasoningEffort: null, serviceTier: "", managedExecutionPermission: null, saved: false });
export const input = ({ agent, model, reasoningEffort, serviceTier, managedExecutionPermission }: IntentSelectionInput): IntentSelectionInput => ({ agent, model, reasoningEffort, serviceTier, managedExecutionPermission });
export const saveInput = (row: Row): IntentSelectionInput => ({ ...input(row), revalidate: !row.saved });
export function editSelection(row: Row, value: Partial<IntentSelectionInput>, runtimeFingerprint: AgentRuntimeFingerprint | undefined): Row {
  return { ...row, ...value, runtimeFingerprint, saved: false };
}
const businessSelection = (row: Row) => ({ ...input(row), runtimeFingerprint: row.runtimeFingerprint ? { agent: row.runtimeFingerprint.agent, runtime: row.runtimeFingerprint.runtime } : null });
export function fromProjection(projection: IntentProjection): IntentDraft {
  return {
    observation: projection.configuration.intents.observe?.observation ?? { independent: false, assist: true },
    rows: projection.configuration.defaultSelections.map(value => ({ ...input(value), runtimeFingerprint: value.runtimeFingerprint, key: crypto.randomUUID(), saved: true })),
    nodes: Object.fromEntries(intents.map(intent => {
      const settings = projection.configuration.intents[intent];
      return [intent, {
        selection: settings?.selection ? { ...input(settings.selection), runtimeFingerprint: settings.selection.runtimeFingerprint, key: intent, saved: true } : null,
        prompt: settings?.prompt ?? "",
        preferSubagents: allowsSubagents(intent) && (settings?.preferSubagents ?? false),
        reuseWorker: intent === "execute" && settings?.reuseWorker !== false,
      }];
    })) as IntentDraft["nodes"],
    subagentModelPreference: projection.configuration.subagentModelPreference,
  };
}
export function configurationSignature(draft: IntentDraft): string {
  return JSON.stringify({
    observation: draft.observation,
    defaultSelections: draft.rows.map(businessSelection),
    intents: intents.map(intent => ({
      selection: draft.nodes[intent].selection ? businessSelection(draft.nodes[intent].selection!) : null,
      prompt: draft.nodes[intent].prompt,
      preferSubagents: allowsSubagents(intent) && draft.nodes[intent].preferSubagents,
      reuseWorker: intent === "execute" && draft.nodes[intent].reuseWorker,
    })),
    subagentModelPreference: draft.subagentModelPreference,
  });
}
