import { AddIcon, AttachIcon, ChevronRightIcon, DeleteIcon, TextIcon } from "../../components/ui/icons";
import { versionName } from "../exploration/ArtifactPreview";
import type { Version } from "../exploration/data";
import { useEffect, useRef, useState } from "react";
import { readDeliveryMarkdown } from "../../lib/projectCatalog";
import type { Commitment, DeliveryDefinition } from "../../types/change";
import { OriginalView } from "./DeliveryRead";

export function validScope(value?: DeliveryDefinition) {
  return (
    !value ||
    ((!value.revision || Boolean(value.revision.text.trim())) &&
      value.requirements.every((r) => r.content.trim() && r.scenarios.every((s) => s.trim())) &&
      value.materials.every((m) => value.requirements.some((r) => r.versions.includes(m.version))))
  );
}

type Props = {
  project: string;
  versions?: Version[];
  destination: string | null;
  zh: boolean;
  value: DeliveryDefinition | undefined;
  update: (value: DeliveryDefinition | undefined) => void;
};

export function DeliveryFields({ project, versions, destination, zh, value, update }: Props) {
  const [path, setPath] = useState("");
  const [state, setState] = useState<"idle" | "reading" | "error">("idle");
  const request = useRef(0);
  useEffect(() => {
    setState("idle");
    return () => {
      request.current++;
    };
  }, [project, destination, path, value]);
  async function read(documentPath = path.trim()) {
    const epoch = ++request.current;
    setState("reading");
    try {
      const original = await readDeliveryMarkdown(project, destination, documentPath);
      if (epoch === request.current) {
        save({ revision: { kind: "markdown", path: documentPath, original, text: revision?.text || original } });
        setState("idle");
      }
    } catch {
      if (epoch === request.current) setState("error");
    }
  }
  const base = value ?? { plan: "", materials: [], requirements: [] };
  const { materials, requirements, revision } = base;
  function save(patch: Partial<DeliveryDefinition>) {
    const next = { ...base, ...patch };
    update(next.plan || next.revision || next.requirements.length || next.materials.length ? next : undefined);
  }
  function edit(key: string, patch: Partial<Commitment>) {
    save({ requirements: requirements.map((r) => (r.key === key ? { ...r, ...patch } : r)) });
  }
  const labels = materials.map((item, i) => {
    const version = versions?.find((v) => v.id === item.version);
    if (!version) return (zh ? "依据原稿 " : "Based on original ") + (i + 1);
    const duplicate = materials.some(
      (m) => m.version !== item.version && versions?.some((v) => v.id === m.version && v.title === version.title),
    );
    return duplicate ? versionName(version, zh) + " · " + (i + 1) : version.title;
  });
  const add = (
    <button
      type="button"
      onClick={() =>
        save({
          requirements: [
            ...requirements,
            {
              key: crypto.randomUUID(),
              content: "",
              scenarios: [],
              versions: versions ? [] : materials.map((m) => m.version),
            },
          ],
        })
      }
    >
      <AddIcon />
      {zh ? "添加验收项" : "Add requirement"}
    </button>
  );
  return (
    <section className="delivery-scope">
      {versions && (
        <div className="creation-heading">
          <h3>
            {zh ? "验收项" : "Requirements"} <small>{requirements.length}</small>
          </h3>
          {add}
        </div>
      )}
      {!versions &&
        materials.map((m, idx) => (
          <div key={m.version}>
            <OriginalView project={project} item={m} zh={zh} index={idx} />
            <button
              type="button"
              onClick={() =>
                save({
                  materials: materials.filter((item) => item !== m),
                  requirements: requirements.map((r) => ({
                    ...r,
                    versions: r.versions.filter((v) => v !== m.version),
                  })),
                })
              }
            >
              {zh ? "移除此引用" : "Remove reference"}
            </button>
          </div>
        ))}
      {requirements.map((r, i) => (
        <fieldset key={r.key}>
          <legend>
            {versions && <TextIcon />}
            {zh ? "验收项 " : "Requirement "}
            {i + 1}
          </legend>
          <textarea
            required
            id={"outcome-" + r.key}
            rows={2}
            aria-label={zh ? "交付结果" : "Outcome"}
            value={r.content}
            placeholder={zh ? "本次要交付什么，怎样观察到结果？" : "What changes and how can someone observe it?"}
            onChange={(e) => edit(r.key, { content: e.target.value })}
          />
          <div className="delivery-refs">
            {materials.map((m, idx) => (
              <label key={m.version} title={labels[idx]}>
                <input
                  type="checkbox"
                  aria-label={
                    (zh ? "依据原稿 " : "Based on original ") + (idx + 1) + (versions ? " · " + labels[idx] : "")
                  }
                  checked={r.versions.includes(m.version)}
                  onChange={(e) =>
                    edit(r.key, {
                      versions: e.target.checked
                        ? [...r.versions, m.version]
                        : r.versions.filter((v) => v !== m.version),
                    })
                  }
                />
                {versions && <AttachIcon />}
                <span>{labels[idx]}</span>
              </label>
            ))}
            <button type="button" onClick={() => edit(r.key, { scenarios: [...r.scenarios, ""] })}>
              <AddIcon />
              {zh ? "添加验收场景" : "Add scenario"}
            </button>
            <button
              type="button"
              className="delivery-remove"
              aria-label={zh ? "删除验收项" : "Remove requirement"}
              title={zh ? "删除验收项" : "Remove requirement"}
              onClick={() => save({ requirements: requirements.filter((item) => item !== r) })}
            >
              <DeleteIcon />
            </button>
          </div>
          {r.scenarios.map((s, j) => (
            <div className="delivery-row" key={j}>
              <input
                required
                value={s}
                aria-label={zh ? "验收场景" : "Scenario"}
                placeholder={zh ? "场景、操作和可核对的结果" : "Scenario, action and observable result"}
                onChange={(e) =>
                  edit(r.key, { scenarios: r.scenarios.map((old, k) => (k === j ? e.target.value : old)) })
                }
              />
              <button type="button" onClick={() => edit(r.key, { scenarios: r.scenarios.filter((_, k) => k !== j) })}>
                {zh ? "移除" : "Remove"}
              </button>
            </div>
          ))}
        </fieldset>
      ))}
      {materials.some((m) => !requirements.some((r) => r.versions.includes(m.version))) && (
        <span role="status">
          {zh
            ? "每份定稿需关联至少一个验收项。请勾选对应的材料，或移除未使用的定稿。"
            : "Describe what this change should reproduce from each original."}
        </span>
      )}
      {!versions && add}
      {versions && !revision && (
        <button
          type="button"
          className="creation-revision"
          onClick={() => save({ revision: { kind: "proposed", text: "" } })}
        >
          <ChevronRightIcon />
          <TextIcon />
          {zh ? "规范修订" : "Specification revision"}
          <small>{zh ? "可选" : "Optional"}</small>
        </button>
      )}
      {revision?.kind === "markdown" && (
        <details>
          <summary>
            {zh ? "对照已提交的原文" : "Compare with committed source"} · {revision.path}
          </summary>
          <pre>{revision.original}</pre>
          <button type="button" disabled={state === "reading"} onClick={() => void read(revision.path)}>
            {zh ? "重新读取原文，保留建议" : "Refresh the source and keep my proposal"}
          </button>
          {state === "error" && (
            <p role="alert">
              {zh ? "读取失败，仍保留上次原文。" : "Could not refresh. The previous source is preserved."}
            </p>
          )}
        </details>
      )}
      {revision?.kind === "proposed" && (
        <>
          <div className="delivery-row">
            <input
              aria-label={zh ? "项目文档路径" : "Project document path"}
              placeholder={zh ? "可选 · 例如 docs/board.md" : "Optional · e.g. docs/board.md"}
              value={path}
              onChange={(e) => setPath(e.target.value)}
            />
            <button type="button" disabled={!path.trim() || state === "reading"} onClick={() => void read()}>
              {zh ? "读取原文" : "Read source"}
            </button>
          </div>
          {state === "error" && (
            <p role="alert">
              {zh
                ? "无法读取。请核对目标分支上的 Markdown 路径和文件大小。"
                : "Check the Markdown path and file size on the target branch."}
            </p>
          )}
        </>
      )}
      {revision && (
        <label>
          {zh ? "项目规范修订建议" : "Proposed project specification"}
          <textarea
            required
            rows={5}
            value={revision.text}
            onChange={(e) => save({ revision: { ...revision, text: e.target.value } })}
          />
        </label>
      )}
      {(!versions || revision) && (
        <button type="button" onClick={() => save({ revision: revision ? undefined : { kind: "proposed", text: "" } })}>
          {revision ? (zh ? "移除修订建议" : "Remove revision") : zh ? "提出规范修订" : "Propose spec revision"}
        </button>
      )}
    </section>
  );
}
