import { Concept } from "../../components/ui/Concept";
import { useState } from "react";
import { Dialog } from "../../components/ui/Dialog";
import { AddIcon, CloseIcon } from "../../components/ui/icons";
import type { AgentSession } from "../../types/session";
import { identity, type DirectionIndex, type Write } from "./data";

type Props = {
  zh: boolean;
  session: AgentSession;
  index: DirectionIndex;
  linked: string | undefined;
  show: (id: string) => void;
  save: Write;
};
export function FromConversation({ zh, session, index, linked, show, save }: Props) {
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<"create" | "record" | "continue">("create");
  const [attach, setAttach] = useState(!linked);
  const [target, setTarget] = useState("");
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [person, setPerson] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const current = index.spaces.find((v) => v.id === linked);
  const active = index.spaces.filter((v) => !v.archived);
  const updated = index.spaces.find((v) => v.id === saved);
  const label = zh ? "保存到空间" : "Save to space";
  const submitLabel = mode === "create" ? (zh ? "创建空间" : "Create space")
    : mode === "record" ? (zh ? "保存想法" : "Save idea") : (zh ? "创建分支会话" : "Branch conversation");
  const start = () => {
    setAttach(!linked);
    setTarget(current && !current.archived ? current.id : "");
    setFailed(false);
    setOpen(true);
    setSaved(null);
    setMode("create");
  };
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    setFailed(false);
    try {
      const id = await save(
        mode === "record"
          ? { kind: "record", space: target, category: "idea", text: body, replaces: null }
          : mode === "continue"
            ? { kind: "continue", space: target, title }
            : { kind: "create", title, profile: person || null, attach: !linked && attach, idea: body.trim() || null },
        session.id,
      );
      setOpen(false);
      setSaved(mode === "create" ? id : target);
      setTitle("");
      setBody("");
      setPerson("");
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      {updated && updated.id !== linked && (
        <button type="button" onClick={() => show(updated.id)}>
          <Concept kind="space" display="icon" />
          {zh ? "已保存到空间" : "Saved to space"} · {updated.title} / {identity(index, updated.owner, zh)}
        </button>
      )}
      {current && (
        <button type="button" title={zh ? `打开空间「${current.title}」` : `Open space “${current.title}”`} onClick={() => show(current.id)}>
          <Concept kind="space" display="icon" />
          {zh ? "所属空间" : "Space"} · {current.title} / {identity(index, current.owner, zh)}
        </button>
      )}
      <button type="button" onClick={start} aria-label={label} title={label}>
        {current ? <AddIcon /> : <Concept kind="space" display="icon" />}
        {!current && label}
      </button>
      {open && (
        <Dialog
          className="explore-modal"
          busy={busy}
          onClose={() => {
            if (!busy) setOpen(false);
          }}
          labelledBy="explore-title"
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void submit();
            }}
          >
            <header>
              <h2 id="explore-title">{label}</h2>
              <button disabled={busy} type="button" aria-label={zh ? "关闭" : "Close"} onClick={() => setOpen(false)}>
                <CloseIcon />
              </button>
            </header>
            {active.length > 0 && (
              <div className="explore-options">
                <button type="button" aria-pressed={mode === "create"} onClick={() => setMode("create")}>
                  {zh ? "新建空间" : "New space"}
                </button>
                <button type="button" aria-pressed={mode === "record"} onClick={() => setMode("record")}>
                  {zh ? "保存想法到已有空间" : "Save idea to space"}
                </button>
                <button type="button" aria-pressed={mode === "continue"} onClick={() => setMode("continue")}>
                  {zh ? "分支会话到已有空间" : "Branch into a space"}
                </button>
              </div>
            )}
            {mode !== "create" && (
              <label>
                {zh ? "目标空间" : "Space"}
                <select value={target} required onChange={(e) => setTarget(e.target.value)}>
                  <option value="">{zh ? "选择空间" : "Choose a space"}</option>
                  {active.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.title} · {identity(index, s.owner, zh)}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {mode !== "record" && (
              <label>
                {mode === "create" ? (zh ? "空间名称" : "Space name") : zh ? "会话名称" : "Conversation"}
                <input required maxLength={120} value={title} onChange={(e) => setTitle(e.target.value)} />
              </label>
            )}
            {mode !== "continue" && (
              <label>
                {mode === "record" ? (zh ? "想法" : "Idea") : (zh ? "想法（可选）" : "Idea (optional)")}
                <textarea
                  rows={3}
                  maxLength={4000}
                  required={mode === "record"}
                  value={body}
                  onChange={(e) => setBody(e.target.value)}
                />
              </label>
            )}
            {mode === "create" && (
              <label>
                {zh ? "负责人" : "Owner"}
                <select value={person} onChange={(e) => setPerson(e.target.value)}>
                  <option value="">{zh ? "自动分配新合作者" : "Assign a new collaborator"}</option>
                  {index.profiles
                    .filter((p) => !p.retired)
                    .map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                </select>
              </label>
            )}
            {!linked && mode === "create" && (
              <label className="explore-choice">
                <input type="checkbox" checked={attach} onChange={(e) => setAttach(e.target.checked)} />
                {zh ? "将当前会话加入新空间" : "Add this conversation to the new space"}
              </label>
            )}
            {mode === "record" && <small>{zh ? "只保存填写的想法，当前会话留在原处。" : "Only the idea is saved. This conversation stays where it is."}</small>}
            {mode !== "record" && (mode === "continue" || linked || !attach) && (
              <small>
                {zh ? "保留截至此刻的对话，后续独立续聊。" : "Keep the conversation up to now and continue separately."}
              </small>
            )}
            {failed && (
              <p role="alert">
                {zh ? "未保存，请检查目标空间后重试。" : "Could not save. Check the selected space and try again."}
              </p>
            )}
            <footer>
              <button
                className="explore-main"
                disabled={busy || (mode === "record" ? !body.trim() : !title.trim())}
                type="submit"
              >
                {submitLabel}
              </button>
            </footer>
          </form>
        </Dialog>
      )}
    </>
  );
}
