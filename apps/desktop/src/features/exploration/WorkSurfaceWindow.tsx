import { useCallback, useEffect, useState } from "react";
import { listen } from "../../lib/events";
import { invoke } from "../../lib/desktopInvoke";
import { WorkSurface } from "../../components/ui/WorkSurface";
import { ArtifactPreview, Loading, versionName } from "./ArtifactPreview";
import { isWorkingCopy, type Bundle, type PreviewContent, type Version } from "./data";
import type { SurfaceSelection } from "./workSurfaceCommands";

type Descriptor = Omit<SurfaceSelection, "items"> & {
  token: string;
  items: { title: string; id: string; version: PreviewContent | null }[];
};

type Notice = { projectId: string; space: string | null };

// No App, project activation, agent, or session store in the second webview.
// Only metadata is refreshed on a Space notice. Live documents are keyed by
// the workspace revision; extracting a snapshot does not restart the iframe.
export function WorkSurfaceWindow() {
  const [view, setView] = useState<Descriptor>();
  const [failed, setFailed] = useState(false);
  const [attempt, retry] = useState(0);
  const [focus, select] = useState<{ token: string; id: string }>();
  useEffect(() => {
    let active = true;
    let ticket = 0;
    let latest: Descriptor | undefined;
    const refresh = async () => {
      if (!active) return;
      const request = ++ticket;
      try {
        const next = await invoke<Descriptor>("read_work_surface", {}, { reportFailure: false });
        if (!active || ticket !== request) return;
        latest = next;
        setView(next);
        setFailed(false);
        document.documentElement.lang = next.zh ? "zh-CN" : "en";
      } catch {
        if (active && request === ticket) setFailed(true);
      }
    };
    const subscriptions = [
      listen("sdable-work-surface-changed", refresh),
      listen<Notice>("sdable-exploration-updated", ({ payload }) => {
        if (latest && (payload.projectId !== latest.projectId || (latest.space && payload.space && payload.space !== latest.space)))
          return;
        void refresh();
      }),
    ];
    // Install listeners first so an edit cannot fall between opening and subscribing.
    void Promise.all(subscriptions).then(refresh, () => {
      if (active) setFailed(true);
    });
    return () => {
      active = false;
      for (const subscription of subscriptions)
        void subscription.then(
          (dispose) => dispose(),
          () => {},
        );
    };
  }, [attempt]);
  const token = view?.token;
  const load = useCallback(
    (item: string, revision?: number) =>
      invoke<Bundle>("read_work_surface", { item, revision, token }, { reportFailure: false }),
    [token],
  );
  if (!view || failed)
    return (
      <Loading
        zh={view?.zh ?? navigator.language.startsWith("zh")}
        failed={failed}
        retry={() => {
          setFailed(false);
          retry((n) => n + 1);
        }}
      />
    );
  const { zh, projectId, space, items } = view;
  const selected = focus?.token === token ? focus?.id : view.selected;
  const activate = (id: string) => select({ id, token: view.token });
  const versions = items.map((item) => item.version).filter((v): v is Version => !!v && !isWorkingCopy(v));
  const unavailable = zh ? "内容已不可用" : "Content no longer available";
  return (
    <main className="exploration experiment-stage" style={{ height: "100dvh" }}>
      <WorkSurface
        key={view.token}
        zh={zh}
        selected={selected}
        activate={activate}
        items={items.map(({ title, id, version }) => ({
          id,
          label: version ? title + " · " + versionName(version, zh) : unavailable,
          body: version ? (
            <div className="experiment-preview">
              <ArtifactPreview
                key={isWorkingCopy(version) ? version.revision : id}
                project={projectId}
                {...{ version, versions, zh, space, load }}
                visit={(next) => activate(next.id)}
              />
            </div>
          ) : (
            <div className="explore-empty" role="status">
              {unavailable}
            </div>
          ),
        }))}
      />
    </main>
  );
}
