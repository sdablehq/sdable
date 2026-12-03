import { render } from "vitest-browser-react/pure";
import { isRecord } from "../../../../contracts/value";
import { changeFixture } from "../../../../fixtures/data/domain-data";
import { mockIPC } from "@tauri-apps/api/mocks";
import {
  ipcArguments,
  stringArgument,
  numberArgument,
} from "../../../../fixtures/tauri/browser-ipc";
import type { Locale } from "@desktop/i18n/locales";
import { useState } from "react";
import { ChangeDefinitionSection } from "@desktop/features/projects/ChangeDefinitionSection";
import { ChangeContextChoices } from "@desktop/features/projects/ChangeContextChoices";
import { ChangeContextNames } from "@desktop/features/projects/ChangeContextNames";
import { CreateChangeDrawer } from "@desktop/features/projects/CreateChangeDrawer";
import { locales } from "@desktop/i18n/locales";
declare const window: Window &
  typeof globalThis & {
    relatedConfiguration: {
      locale: Locale;
      surface: string;
      count?: number;
      creation?: boolean;
    };
    relatedQueries: Record<string, unknown>[];
    relatedFailNext: boolean;
    relatedSelection: string[];
  };
export function mountFixture(container: HTMLElement) {

const config = window.relatedConfiguration;
const t = locales[config.locale];
const changes = [
  { id: "owner", title: "Current Change", stage: "Draft" },
  ...Array.from({ length: 70 }, (_, i) => ({
    id: "cancelled-" + i,
    title: "Cancelled " + i,
    stage: "Cancelled",
  })),
  ...Array.from({ length: config.count ?? 65 }, (_, i) => ({
    id: "related-" + (i + 1),
    title: "Related " + (i + 1),
    stage: ["Draft", "Running", "Ready", "Done"][i % 4]!,
  })),
];
window.relatedQueries = [];
window.relatedFailNext = false;
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    if (command === "query_changes") {
      const q = args.query;
      if (!isRecord(q)) throw Error("Fixture query missing");
      const limit = numberArgument(q, "limit");
      window.relatedQueries.push(q);
      if (window.relatedFailNext) {
        window.relatedFailNext = false;
        throw new Error("Candidate read failed");
      }
      const candidates = changes.filter(
        (c) =>
          (!q.excludeStage || c.stage !== q.excludeStage) &&
          (!q.activeOnly || !["Done", "Cancelled"].includes(c.stage)),
      );
      const start = Number(q.cursor ?? 0);
      return {
        items: candidates
          .slice(start, start + limit)
          .map((change) => ({ change })),
        nextCursor:
          start + limit < candidates.length ? String(start + limit) : null,
        matchedCount: candidates.length,
        totalCount: candidates.length,
        version: "1",
      };
    }
    if (command === "get_change_projection")
      return {
        change: {
          ...changes.find((c) => c.id === stringArgument(args, "changeId")),
          description: "",
        },
      };
    if (
      command === "list_project_services" ||
      command === "get_project_service_readiness"
    )
      return [];
    if (command === "get_change_runtime_selection")
      return { selectedServiceIds: [], revision: 1 };
    if (command === "get_change_git_graph") return null;
    throw new Error("Unexpected fixture command: " + command);
  },
  { shouldMockEvents: true },
);
function App() {
  const [editing, setEditing] = useState(false);
  const [saved, setSaved] = useState<string[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  window.relatedSelection = selected;
  const choices = (
    <ChangeContextChoices
      projectId="project:test"
      t={t}
      ownerId="owner"
      selectedIds={selected}
      emptyLabel={t.contextChangesEmpty}
      onChange={setSelected}
    />
  );
  if (config.creation) {
    const no = () => {};
    return (
      <CreateChangeDrawer
        projectId="project:test"
        t={t}
        saving={false}
        targetRefs={["main"]}
        defaultTargetRef="main"
        principles={[]}
        draft={{
          specKeys: [],
          title: "",
          description: "",
          destinationRef: "main",
          principleKeys: [],
          selectedServiceIds: [],
          contextChangeIds: selected,
        }}
        actions={{
          setTitle: no,
          setDescription: no,
          setDestinationRef: no,
          setPrincipleKeys: no,
          setSelectedServiceIds: no,
          setContextChangeIds: setSelected,
        }}
        onCancel={no}
        onCreate={no}
      />
    );
  }
  const field = { editing: false, value: "", onChange() {}, actions: null };
  const actions = editing ? (
    <>
      <button
        onClick={() => {
          setSaved(selected);
          setEditing(false);
        }}
      >
        {t.save}
      </button>
      <button onClick={() => setEditing(false)}>{t.cancel}</button>
    </>
  ) : (
    <button
      onClick={() => {
        setSelected(saved);
        setEditing(true);
      }}
    >
      {t.edit}
    </button>
  );
  return (
    <main style={{ maxWidth: 700, margin: "0 auto" }}>
      <ChangeDefinitionSection
        change={changeFixture({
          id: "owner",
          projectId: "project:test",
          stage: "Draft",
          description: "",
          destinationRef: "main",
          principleKeys: [],
          contextChangeIds: saved,
          requirements: [],
          specImpacts: [],
        })}
        locale={config.locale}
        t={t}
        editable={true}
        runtimeSelectionEditable={false}
        description={field}
        target={{ ...field, defaultRef: "main", options: ["main"] }}
        principles={{ items: [], saving: false, onChange() {} }}
        context={{
          actions,
          content: editing ? (
            choices
          ) : (
            <ChangeContextNames projectId="project:test" ids={saved} t={t} />
          ),
        }}
        refine={{ disabled: true, onRequest() {} }}
        servicesRevision={0}
        onServicesChanged={() => {}}
      />
    </main>
  );
}
return render(<App />, { container });
}
