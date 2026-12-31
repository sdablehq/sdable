import { Concept } from "../../components/ui/Concept";
import { WorkProperties } from "./WorkObject";
import { useWork } from "./work";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { identity } from "./data";
import { WorkLinks } from "./WorkLinks";
import { useEffect, useState } from "react";
import { PreviewTools } from "../../components/preview/PreviewTools";
import { openWorkSurface } from "./workSurfaceCommands";
import { FloatingGrip } from "../../components/ui/FloatingGrip";
import { useFloatingPosition } from "../../components/ui/useFloatingPosition";
import { WorkSurface } from "../../components/ui/WorkSurface";
import { contents, useExperimentSurface } from "./useExperimentSurface";
import { WorkPair } from "../../components/ui/WorkPair";
import { usePreviewConversation } from "../../components/preview/PreviewConversation";
import { annotationBlock, editRecipient } from "./experimentEdit";
import { useWorkViewport, WorkZoom } from "../../components/ui/WorkViewport";
import { AreaNote } from "../../components/ui/AreaNote";
import {
  AddIcon,
  ArrowLeftIcon,
  ConversationIcon,
  EditIcon,
  OpenWindowIcon,
  DocumentAddIcon,
  CheckIcon,
} from "../../components/ui/icons";
import { WorkspaceEditor } from "./WorkspaceEditor";
import { ArtifactPreview, versionName } from "./ArtifactPreview";
import { useExperimentNotes } from "./ExperimentNotes";
import { useExperimentEdit, type useEditRequests } from "./useExperimentEdit";
import {
  time,
  available,
  isWorkingCopy,
  type WorkingCopy,
  type PreviewContent,
  type Conversation,
  type Experiment,
  type Space,
  type Update,
  type Version,
} from "./data";
import type { ExplorationProps } from "./ExplorationPage";
import "./experiments.scss";

type Props = Pick<ExplorationProps, "adopt" | "zh" | "save" | "retry" | "project" | "chat"> & {
  experiments: Experiment[];
  space: Pick<Space, "id" | "title" | "archived">;
  open: (target: { id: string; version?: string } | null) => void;
};

type Mode = { kind: "preview" } | { kind: "edit"; snapshot: Experiment; version?: WorkingCopy };

type ViewProps = Props &
  Pick<ExplorationProps, "sendEdit"> & {
    edits: ReturnType<typeof useEditRequests>;
    conversations: Conversation[];
    reading: boolean;
    ownerName: string;
    experiment: Experiment;
    initial: string | undefined;
    failed: boolean;
  };

export function ExperimentView({
  conversations: scopedConversations,
  edits,
  sendEdit,
  reading,
  ownerName: scopedOwner,
  adopt,
  experiment: home,
  experiments,
  zh,
  project,
  space,
  save,
  retry,
  open,
  initial,
  failed,
  chat,
}: ViewProps) {
  const surface = useExperimentSurface(home, experiments, initial, reading, zh);
  const { experiment, current, all, visit } = surface;
  const multiple = surface.visible.length > 1;
  const { id, revision, finished } = experiment;
  const rows = contents(experiment, reading);
  const working = current && isWorkingCopy(current) ? current : undefined;
  const material = current && !isWorkingCopy(current) ? current : undefined;
  const [extracted, setExtracted] = useState<WorkingCopy>();
  const [mode, setMode] = useState<Mode>({ kind: "preview" });
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState(false);
  const editable = !reading && finished === null && !space.archived;
  const stale = mode.kind !== "preview" && (mode.snapshot.revision !== revision || !editable);
  const cancel = () => {
    setMode({ kind: "preview" });
    setProblem(false);
  };
  const update = async (action: Update) => {
    if (busy || stale || failed) return;
    setBusy(true);
    setProblem(false);
    try {
      const target = await save(action);
      if (action.kind === "updateExperiment") surface.replace(target);
      if (action.kind === "extractArtifact") setExtracted(working);
      cancel();
    } catch {
      setProblem(true);
      retry();
    } finally {
      setBusy(false);
    }
  };
  const target = { space: space.id, experiment: id, revision };
  const source = current?.source ?? experiment.source;
  const preview = mode.kind === "preview";
  const [markRevision, setMarkRevision] = useState<number>();
  const staleMark = !!working && markRevision !== undefined && markRevision !== working.revision;
  useEffect(() => {
    if (!extracted) return;
    const timer = setTimeout(() => setExtracted(undefined), 3200);
    return () => clearTimeout(timer);
  }, [extracted]);
  const [marking, setMarking] = useState<"edit" | "record" | null>(null);
  // A source suggests where to start. Browsing another version must not
  // replace an established conversation or redirect an in-flight opening.
  const [talkingTo, keepConversation] = useState<string>();
  const work = useWork();
  const origin = work?.index.spaces.find((s) => s.id === experiment.originSpace);
  const projectSessions = work?.catalog.conversations ?? [];
  const unassigned = !experiment.originSpace && !experiment.source && !space.id;
  const choices = unassigned ? projectSessions.filter((s) => !s.dispatchOrigin && !s.space) : [];
  const workspace = useWorkspaceOwner();
  const draft = useWorkspaceValue(project, (state) => state.preview.drafts[id]);
  const rememberDraft = (text: string) => workspace.updatePreview(project, (p) => {
    if ((p.drafts[id] ?? "") === text) return p;
    const drafts = { ...p.drafts };
    if (text) drafts[id] = text;
    else delete drafts[id];
    return { ...p, drafts };
  });
  const cancelMark = () => {
    if (marking === "edit") rememberDraft("");
    setMarking(null);
  };
  const selection = useWorkspaceValue(project, (state) => state.preview.recipients[id]);
  const author = unassigned
    ? projectSessions.find((s) => s.id === experiment.workspace?.source && !s.space)
    : undefined;
  const selectedSession = selection ?? author?.dispatchOrigin ?? author?.id;
  const conversations: Conversation[] =
    work && !space.id
      ? (unassigned
          ? choices.filter((s) => s.id === selectedSession)
          : projectSessions.filter(
              (s) =>
                s.id === experiment.source ||
                s.dispatchOrigin === experiment.source ||
                (s.space && s.space === origin?.id),
            )
        ).map((s) => ({ ...s, archived: false, source: null, gap: false, inherited: 0 }))
      : scopedConversations;
  const recipient =
    conversations.find((item) => !item.archived && item.id === talkingTo) ??
    editRecipient(conversations, experiment, current);
  const recipientSpace = projectSessions.find((c) => c.id === recipient?.id)?.space;
  const actor = work?.index.spaces.find((s) => s.id === recipientSpace) ?? origin;
  const ownerName = work && actor ? identity(work.index, actor.owner, zh) : scopedOwner;
  const recordTarget = space.id || work?.current.space;
  const edit = useExperimentEdit({
    edits,
    current,
    experiment,
    recipient,
    zh,
    sendEdit,
    canEdit: !!working && editable && !busy && !failed,
  });
  const canRequest = !!working && editable;
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    const resume = preview && canRequest && !!workspace.read(project).preview.drafts[id];
    setMarking(resume ? "edit" : null);
    setMarkRevision(resume ? working?.revision : undefined);
    setSaved(false);
  }, [current?.id, preview, id, project, workspace, canRequest]);
  useEffect(() => {
    if (!saved) return;
    const timeout = setTimeout(() => setSaved(false), 2400);
    return () => clearTimeout(timeout);
  }, [saved]);
  const [normalSize, setNormalSize] = useState("paired");
  const [immersiveSize, setImmersiveSize] = useState<string>();
  const view = useWorkViewport(!!current && preview);
  const { expanded } = view;
  const sizeMode = expanded ? (immersiveSize ?? normalSize) : normalSize;
  const setSizeMode = expanded ? setImmersiveSize : setNormalSize;
  useEffect(() => {
    if (!expanded) setImmersiveSize(undefined);
  }, [expanded]);
  const [pairedSize, setPairedSize] = useState<{ width: number; height: number }>();
  const rememberViewport = () => {
    if (multiple) return;
    const node = edit.surface.current;
    if (node?.clientWidth && node.clientHeight) setPairedSize({ width: node.clientWidth, height: node.clientHeight });
  };
  const [docked, setDocked] = useState(false);
  const conversation = usePreviewConversation(
    recipient ? { session: recipient.id } : null,
    zh,
    ownerName,
    preview && !!current && !space.archived,
    () => {
      notes.close();
      if (!docked) rememberViewport();
    },
    true,
  );
  useEffect(() => {
    if ((conversation.connected || edit.origin === recipient?.id) && recipient) keepConversation(recipient.id);
    else if (talkingTo && recipient?.id !== talkingTo) keepConversation(undefined);
  }, [conversation.connected, edit.origin, recipient?.id, talkingTo]);
  const sharing = docked || multiple;
  const viewport =
    sizeMode === "mobile"
      ? { width: 390, height: 844 }
      : sizeMode === "fixed"
        ? { width: 1440, height: 960 }
        : sharing && sizeMode !== "auto"
          ? pairedSize
          : undefined;
  const reference = (item: (typeof surface.items)[number]) =>
    item.label +
    " · " +
    JSON.stringify(
      isWorkingCopy(item.version)
        ? {
            kind: "workspace",
            ...(space.id ? { space: space.id } : {}),
            experiment: item.experiment.id,
            revision: item.version.revision,
          }
        : { kind: "artifact", ...(space.id ? { space: space.id } : {}), version: item.id },
    );
  const cite = (version: PreviewContent, text = false) => {
    const item = surface.items.find((entry) => entry.id === version.id);
    if (!item || !conversation.available) return null;
    const label = (zh ? "引用到对话" : "Quote in chat") + " · " + item.label;
    return (
      <button type="button" title={label} aria-label={label} onClick={() => void conversation.open(reference(item))}>
        <ConversationIcon aria-hidden="true" />
        {text && (zh ? "引用到对话" : "Quote in chat")}
      </button>
    );
  };
  const notes = useExperimentNotes({
    project,
    space: space.id,
    experiment: id,
    version: working,
    zh,
    owner: ownerName,
    recipient: recipient?.id,
    surface: edit.surface,
    canEdit: canRequest,
    busy: busy || failed || edit.busy,
    submit: edit.send,
    onShow: () => {
      if (conversation.showing) conversation.close();
      if (!docked) rememberViewport();
    },
    quote:
      conversation.available && working
        ? (rows) => void conversation.open(annotationBlock(experiment, working, rows, "quote"))
        : undefined,
  });
  const status = useFloatingPosition<HTMLDivElement>({ enabled: preview && !!current });
  const justExtracted = extracted?.id === id && extracted.revision === working?.revision;
  const extractedHere =
    working &&
    experiment.versions.some((item) => item.snapshot === working.revision + 1 && item.manifest === working.manifest);
  const labelFor = (item: PreviewContent) =>
    isWorkingCopy(item) ? (zh ? "工作区" : "Workspace") + " · " + item.title : versionName(item, zh);
  const newChange = material?.available && material.final && material.manifest && adopt && (
    <button type="button" disabled={busy} onClick={() => adopt({ version: material.id, manifest: material.manifest! })}>
      {zh ? "基于定稿新建变更" : "New change from original"}
    </button>
  );
  const [toolsLeft, setToolsLeft] = useState(false);
  const switcher =
    current && rows.length > 1 ? (
      <select
        aria-label={zh ? "切换内容" : "Switch content"}
        value={current.id}
        onChange={(e) => {
          const next = rows.find((v) => v.id === e.target.value);
          if (next && available(next)) visit(next);
        }}
      >
        {rows.map((v) => (
          <option value={v.id} key={v.id} disabled={!available(v)}>
            {labelFor(v)}
          </option>
        ))}
      </select>
    ) : (
      <strong title={current ? labelFor(current) : experiment.title}>
        {current ? labelFor(current) : experiment.title}
      </strong>
    );
  const snapshotLabel =
    justExtracted || extractedHere
      ? zh
        ? "已提取到材料"
        : "Saved to materials"
      : zh
        ? "提取成果"
        : "Extract artifact";
  const windowLabel = zh ? "在新窗口查看" : "Open in new window";
  const windowButton = current && preview && (
    <button
      type="button"
      className="experiment-window"
      aria-label={windowLabel}
      title={windowLabel}
      onClick={() => {
        const items = surface.visible.map((id) => {
          const item = surface.items.find((entry) => entry.id === id)!;
          return { id, kind: isWorkingCopy(item.version) ? "workspace" : "artifact" } as const;
        });
        void openWorkSurface({ projectId: project, space: space.id, items, selected: current.id, zh }).catch(() =>
          setProblem(true),
        );
      }}
    >
      <OpenWindowIcon />
      <span>{windowLabel}</span>
    </button>
  );
  const tools = current && (
    <PreviewTools
      {...{ zh, left: toolsLeft, setLeft: setToolsLeft, multiple }}
      zoom={<WorkZoom zh={zh} {...view} />}
      more={
        <>
          {expanded && switcher}
          {working && editable && (
            <button
              type="button"
              disabled={busy || failed || edit.busy || !!marking}
              onClick={() => setMode({ kind: "edit", snapshot: experiment, version: working })}
            >
              <EditIcon />
              {zh ? "编辑" : "Edit"}
            </button>
          )}
          {current.kind === "web" && (
            <select
              aria-label={zh ? "预览尺寸" : "Viewport size"}
              className="work-size"
              value={viewport ? sizeMode : "auto"}
              onChange={(e) => setSizeMode(e.target.value)}
            >
              <option value="auto">{zh ? "跟随窗口" : "Fit window"}</option>
              {pairedSize && sharing && (
                <option value="paired">
                  {pairedSize.width} × {pairedSize.height}
                </option>
              )}
              <option value="fixed">1440 × 960</option>
              <option value="mobile">390 × 844</option>
            </select>
          )}

          {!multiple && cite(current, true)}
          {multiple && conversation.available && (
            <button
              type="button"
              onClick={() => {
                const references = surface.visible.map((version, index) => {
                  const item = surface.items.find((row) => row.id === version)!;
                  return index + 1 + ". " + reference(item);
                });
                void conversation.open([zh ? "当前工作面" : "Current work surface", ...references].join("\n"));
              }}
            >
              <ConversationIcon />
              {zh ? "引用工作面" : "Quote contents"}
            </button>
          )}

          {expanded && windowButton}
        </>
      }
    >
      <div className="preview-tools__group">
        {conversation.toggle}
        {((expanded && recordTarget) || canRequest) && !space.archived && current?.kind === "web" && (
          <button
            type="button"
            aria-pressed={!!marking}
            disabled={!marking && (busy || failed || edit.busy)}
            title={canRequest ? (zh ? "圈选修改" : "Mark for editing") : zh ? "记到公共记录" : "Save note"}
            aria-label={zh ? "标记画面" : "Mark an area"}
            onClick={() => {
              if (marking) return cancelMark();
              notes.close();
              setMarkRevision(working?.revision);
              setMarking(canRequest ? "edit" : "record");
            }}
          >
            <EditIcon />
          </button>
        )}
        {!marking && notes.toggle}
      </div>
      {all.some((v) => available(v) && !surface.visible.includes(v.id)) && (
        <label className="experiment-insert" title={zh ? "添加到工作面" : "Add to work surface"}>
          <AddIcon aria-hidden="true" />

          <select
            aria-label={zh ? "添加到工作面" : "Add to work surface"}
            value=""
            disabled={busy || !!marking}
            onChange={(event) => {
              if (!sharing) rememberViewport();
              surface.add(event.target.value);
            }}
          >
            <option value="" disabled hidden>
              {zh ? "添加到工作面" : "Add to work surface"}
            </option>
            {experiments.map((item) => {
              const options = contents(item, reading).filter((v) => available(v) && !surface.visible.includes(v.id));
              return options.length ? (
                <optgroup label={item.title} key={item.id}>
                  {options.map((v) => (
                    <option key={v.id} value={v.id}>
                      {labelFor(v)}
                    </option>
                  ))}
                </optgroup>
              ) : null;
            })}
          </select>
        </label>
      )}

      {working && editable && (
        <button
          type="button"
          disabled={busy || failed || edit.busy || !!marking || extractedHere || justExtracted}
          aria-label={snapshotLabel}
          title={snapshotLabel}
          onClick={() => void update({ kind: "extractArtifact", ...target })}
        >
          {justExtracted || extractedHere ? <CheckIcon /> : <DocumentAddIcon />}
        </button>
      )}
    </PreviewTools>
  );
  return (
    <section className="exploration experiment" aria-busy={busy}>
      <header className="explore-header" data-tauri-drag-region>
        <button
          type="button"
          disabled={busy}
          onClick={() => (preview ? open(null) : cancel())}
          aria-label={
            !preview ? (zh ? "返回实验" : "Back to experiment") : reading ? (zh ? "材料" : "Materials") : space.title
          }
          title={
            !preview ? (zh ? "返回实验" : "Back to experiment") : reading ? (zh ? "材料" : "Materials") : space.title
          }
        >
          <ArrowLeftIcon />
        </button>
        <h1 title={experiment.title}><Concept display="icon" kind="experiment" /> {experiment.title}</h1>
        <WorkLinks kind="experiment" id={experiment.id} version={material?.id} />
        {editable && unassigned && choices.length > 0 && (
          <select
            aria-label={zh ? "选择会话" : "Choose conversation"}
            value={recipient?.id ?? ""}
            onChange={(event) => {
              keepConversation(undefined);
              const session = event.target.value;
              workspace.updatePreview(project, (p) => ({ ...p, recipients: { ...p.recipients, [id]: session } }));
            }}
          >
            <option value="">{zh ? "选择会话" : "Choose conversation"}</option>
            {choices.map((s) => (
              <option value={s.id} key={s.id}>
                {s.title || (zh ? "未命名会话" : "Untitled conversation")}
              </option>
            ))}
          </select>
        )}
        {preview && current && !expanded && (rows.length > 1 || current.title !== experiment.title) && switcher}
        {finished !== null && (
          <time>
            {zh ? "已结束" : "Finished"} · {time(finished, zh)}
          </time>
        )}
        {!work && preview && source && !conversation.available && (
          <button type="button" disabled={busy} onClick={() => void chat(source).catch(() => setProblem(true))}>
            {zh ? "来源会话" : "Source"}
          </button>
        )}
        {preview && newChange}
        {editable && preview && !experiment.workspace && (
          <button
            className="explore-main"
            type="button"
            disabled={busy || failed}
            onClick={() => setMode({ kind: "edit", snapshot: experiment })}
          >
            {zh ? "创建工作区内容" : "Create workspace content"}
          </button>
        )}
        {!expanded && windowButton}
      </header>
      {preview && !expanded && <WorkProperties kind="experiment" id={experiment.id} version={material?.id} />}
      {(failed || problem || stale) && (
        <div className="experiment-alert" role="alert">
          {stale
            ? zh
              ? "实验已有变动。请返回实验，核对工作区后再操作。"
              : "This experiment changed. Go back and check the workspace."
            : zh
              ? "操作未完成，请刷新后重试。"
              : "Could not complete this action. Reload and try again."}
          {!stale && (
            <button
              type="button"
              onClick={() => {
                setProblem(false);
                retry();
              }}
            >
              {zh ? "刷新" : "Reload"}
            </button>
          )}
        </div>
      )}
      {mode.kind === "edit" && (
        <WorkspaceEditor
          {...(mode.version ? { version: mode.version } : {})}
          experiment={mode.snapshot}
          versions={all.filter((item): item is Version => !isWorkingCopy(item))}
          {...{ zh, project, busy, cancel }}
          stale={stale || failed}
          save={(action) => void update(action)}
        />
      )}
      <div className="experiment-work" hidden={!preview}>
        <dialog
          {...view.dialog}
          className="experiment-stage work-viewport"
          aria-label={current ? labelFor(current) : experiment.title}
        >
          {!current && (
            <div className="explore-empty">
              {!reading && rows.some(available)
                ? zh
                  ? "选择内容"
                  : "Choose content"
                : editable && !reading
                  ? zh
                    ? "工作区还没有内容"
                    : "This workspace is empty"
                  : zh
                    ? "没有可回看的成果"
                    : "No artifacts to view"}
            </div>
          )}
          {current && (
            <WorkPair
              {...conversation.pair}
              tools={tools}
              toolsLeft={toolsLeft}
              onBeforeDock={rememberViewport}
              onDockedChange={setDocked}
              {...(notes.open && !marking
                ? { annotation: { content: notes.list, title: notes.title, close: notes.close, left: notes.left } }
                : {})}
            >
              <WorkSurface
                zh={zh}
                selected={current?.id}
                activate={surface.activate}
                remove={surface.remove}
                items={surface.items.map(({ version, ...item }) => ({
                  ...item,
                  tools: multiple ? cite(version) : undefined,
                  body: (
                    <div
                      ref={current === version ? edit.surface : undefined}
                      className="experiment-preview"
                      aria-hidden={item.parked}
                      inert={item.parked}
                    >
                      {current === version && !marking && notes.markers}
                      {!space.archived && marking && current === version && version.kind === "web" && (
                        <AreaNote
                          zh={zh}
                          viewport={viewport}
                          shrinkOnly
                          draft={marking === "edit" ? draft : undefined}
                          onSelect={marking === "edit" ? notes.capture : undefined}
                          onDraft={marking === "edit" ? rememberDraft : undefined}
                          cancel={cancelMark}
                          submitLabel={
                            marking === "edit"
                              ? zh
                                ? "保存批注"
                                : "Save annotation"
                              : zh
                                ? "记到公共记录"
                                : "Save note"
                          }
                          submit={
                            marking === "edit"
                              ? staleMark
                                ? async () =>
                                    zh ? "工作区已更新，请重新圈选。" : "The workspace changed. Mark the area again."
                                : notes.save
                              : async (scene, note) => {
                                  await save({
                                    kind: "record",
                                    space: recordTarget!,
                                    category: "idea",
                                    text: versionName(version, zh) + " · " + scene + "\n" + note,
                                    replaces: null,
                                  });
                                  setSaved(true);
                                }
                          }
                        />
                      )}
                      <ArtifactPreview
                        key={isWorkingCopy(version) ? version.revision : version.id}
                        viewport={viewport}
                        project={project}
                        space={space.id}
                        {...{ zh, version }}
                        visit={(next) => visit(next, version.id)}
                        versions={all.filter((v): v is Version => !isWorkingCopy(v))}
                      />
                    </div>
                  ),
                }))}
              />
              <div className="experiment-status" ref={status.ref} style={status.style}>
                {(justExtracted || saved || edit.label) && <FloatingGrip zh={zh} floating={status} />}
                {justExtracted && <small role="status">{zh ? "已提取到材料" : "Saved to materials"}</small>}
                {saved && <small role="status">{zh ? "已记入公共记录" : "Saved to activity"}</small>}
                {edit.label && (
                  <button
                    type="button"
                    className="experiment-progress"
                    aria-label={edit.label}
                    disabled={!edit.session}
                    onClick={() => {
                      if (conversation.available && edit.session === recipient?.id) void conversation.open();
                      else void chat(edit.session!).catch(() => setProblem(true));
                    }}
                  >
                    <span role="status">{edit.label}</span>
                  </button>
                )}
              </div>
            </WorkPair>
          )}
        </dialog>
      </div>
    </section>
  );
}
