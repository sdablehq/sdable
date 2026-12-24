import { useState } from "react";
import { afterEach, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { PreviewConversation, type PreviewHost } from "../../components/preview/PreviewConversation";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { SpaceOverview } from "./SpaceOverview";
import type { Bundle, Experiment, Space, Version, WorkingCopy, Write } from "./data";
import "../../styles/app.scss";
import "./exploration.scss";

const { read } = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktopInvoke", () => ({ invoke: read }));

const save = vi.fn<Write>();
const adopt = vi.fn();
const sendEdit = vi.fn();
const chat = vi.fn();
const space: Space = {
  id: "s",
  title: "Lists",
  owner: "p",
  created: 1,
  archived: false,
  pinned: false,
  waiting: false,
  assignable: false,
  lastHuman: 1,
  lastNote: null,
  running: false,
  needsInput: false,
  sessions: 0,
  notes: 0,
};
const a: Version = {
  id: "a",
  artifact: "list",
  title: "A",
  kind: "web",
  number: 1,
  entry: "index.html",
  source: null,
  created: 1,
  retained: false,
  final: false,
  available: true,
};
const b = { ...a, id: "b", artifact: "cards", title: "B", retained: true };
const b2 = { ...b, id: "b2", number: 2, retained: false };
const report: Version = {
  ...a,
  id: "r",
  artifact: "notes",
  title: "Findings",
  kind: "document",
  entry: "docs/report.md",
};
const work: WorkingCopy = {
  id: "e",
  title: "B",
  kind: "web",
  entry: "index.html",
  created: 1,
  source: null,
  revision: 5,
  manifest: "live",
};
const experiment: Experiment = {
  workspace: work,
  id: "e",
  space: space.id,
  title: "Compare",
  source: null,
  created: 1,
  finished: null,
  revision: 5,
  versions: [a, b, b2, report],
};
const image = {
  path: "docs/example.png",
  encoding: "base64" as const,
  content: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
};
const web: Bundle = {
  files: [{ path: "index.html", content: "<input>" }, image],
  workspace: [{ path: "app.ts", content: "let count = 0" }],
};
const markdown: Bundle = {
  files: [
    {
      path: report.entry,
      content:
        "# Results\n\n![Snapshot](./example.png)\n\n[Open A](sdable-artifact:a) [Open B](sdable-artifact:b)\n\n![outside](https://example.invalid/a)",
    },
    image,
  ],
  workspace: [],
};
const button = (name: string | RegExp) => page.getByRole("button", { name, exact: typeof name === "string" });
const label = (name: string) => page.getByLabelText(name);

function Board({ zh, width, revision }: { zh: boolean; width: number; revision: number }) {
  const [refresh, setRefresh] = useState(0);
  return (
    <div style={{ width, height: 580 }}>
      <SpaceOverview
        {...{ zh, space, adopt }}
        index={{ spaces: [space], profiles: [{ id: space.owner, name: "Nova", retired: false }], links: [] }}
        project="p"
        open="s"
        show={vi.fn()}
        chat={chat}
        sendEdit={sendEdit}
        retry={() => setRefresh((v) => v + 1)}
        revision={revision + refresh}
        pending={false}
        error={false}
        save={async (action) => {
          const result = await save(action);
          setRefresh((v) => v + 1);
          return result;
        }}
      />
    </div>
  );
}

async function setup(
  initial: Experiment | null = experiment,
  zh = false,
  width = 900,
  host: PreviewHost | null = null,
  others: Experiment[] = [],
) {
  let latest = initial;
  sendEdit.mockImplementation(async (sessionId, _, route) => ({
    kind: "accepted",
    sessionId: route.kind === "fresh" ? "temp" : sessionId,
  }));
  read.mockImplementation((_command, { query }) =>
    query.kind === "workspace"
      ? Promise.resolve(latest?.workspace?.kind === "document" ? markdown : web)
      : query.kind === "artifact"
        ? Promise.resolve(query.version === "r" ? markdown : web)
        : Promise.resolve({
            sessions: [
              { id: "temp", title: "Previous edit", dispatchOrigin: "s", archived: false },
              { id: "s", title: "Space chat", archived: false },
              { id: "publisher", title: "Publisher", archived: false },
            ],
            notes: [],
            consultations: [],
            experiments: latest ? [latest, ...others] : others,
          }),
  );
  await page.viewport(1050, 700);
  const workspace = createWorkspaceStore();
  const board = (revision: number) => (
    <WorkspaceStoreContext.Provider value={workspace}>
      <PreviewConversation.Provider value={host}>
        <Board {...{ zh, width, revision }} />
      </PreviewConversation.Provider>
    </WorkspaceStoreContext.Provider>
  );
  const view = await render(board(0));
  return {
    workspace,
    set: (next: Experiment) => {
      latest = next;
    },
    refresh: () => view.rerender(board(10)),
  };
}

afterEach(async () => {
  await cleanup();
  vi.resetAllMocks();
});

export {
  setup,
  button,
  label,
  experiment,
  read,
  save,
  sendEdit,
  work,
  report,
  markdown,
  image,
  web,
  a,
  b,
  b2,
  adopt,
  chat,
  Board,
};
