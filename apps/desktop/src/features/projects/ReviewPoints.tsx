import { useContext, useState } from "react";
import { PreviewAnnotation } from "./previewAnnotation";
import type { Change, ChangeSummary, Requirement } from "../../types/change";
import type { ReviewObservation } from "../../lib/desktop";
import type { ReworkReviewBasis } from "../../lib/changeOperationReads";
import "./definitionReferences.scss";

export function completePoints(points: ReviewObservation[] = []) {
  return points.every((point) => point.requirement && point.scene.trim() && point.comment.trim());
}

type Props = {
  change: ChangeSummary & Pick<Change, "definitionDocuments">;
  basis: ReworkReviewBasis | undefined;
  requirements: Requirement[];
  busy: boolean;
  zh: boolean;
  value: ReviewObservation[];
  update: (items: ReviewObservation[]) => void;
};

export function ReviewPoints({ value, update, busy, zh, change, basis, requirements }: Props) {
  const annotation = useContext(PreviewAnnotation);
  const point = annotation?.draft;
  const [target, setTarget] = useState<{ note: string; id: string }>();
  const ordered = change.requirementKeys.map((id) => requirements.find((r) => r.id === id));
  const scope =
    basis?.scope ??
    ordered.map((r, index) => ({
      id: change.requirementKeys[index]!,
      content: r?.content ?? (zh ? "验收项 " : "Requirement ") + (index + 1),
      versions: r?.kind === "outcome" ? [] : (change.definitionDocuments?.references ?? []).filter((ref) => r && ref.requirements.includes(r.content)).map((ref) => ref.original.version),
    }));
  const selected = scope.length === 1 ? scope[0] : scope.find((r) => target?.note === point?.id && r.id === target?.id);
  const edit = (item: ReviewObservation, patch: Partial<ReviewObservation>) =>
    update(value.map((row) => (row === item ? { ...row, ...patch } : row)));
  if (!scope.length && !value.length && !point) return null;
  return (
    <div className="definition-reference-scope">
      {point && annotation && (
        <fieldset disabled={busy}>
          <legend>{zh ? "画面标记" : "Preview annotation"}</legend>
          <small>{point.scene}</small>
          <p>{point.comment}</p>
          {scope.length > 1 && (
            <select
              aria-label={zh ? "标记对应的验收项" : "Requirement for this annotation"}
              value={selected?.id ?? ""}
              onChange={(event) => setTarget({ note: point.id, id: event.target.value })}
            >
              <option value="">{zh ? "选择关联验收项" : "Choose a requirement"}</option>
              {scope.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.content}
                </option>
              ))}
            </select>
          )}
          <button
            type="button"
            disabled={!selected || value.length >= 256}
            onClick={() => {
              if (!selected) return;
              update([
                ...value,
                {
                  id: point.id,
                  scene: point.scene,
                  comment: point.comment,
                  requirement: selected.id,
                  original: selected.versions.length === 1 ? selected.versions[0] : undefined,
                },
              ]);
              annotation.clear();
            }}
          >
            {zh ? "加入修改点" : "Add to feedback"}
          </button>
          {annotation.discuss && (
            <button type="button" onClick={() => annotation.discuss?.(point.scene + "\n" + point.comment)}>
              {zh ? "引用到对话" : "Quote in chat"}
            </button>
          )}
          <button type="button" onClick={annotation.clear}>
            {zh ? "放弃标记" : "Discard annotation"}
          </button>
        </fieldset>
      )}
      {basis?.previous && (
        <details>
          <summary>{zh ? "上一版的复看线索" : "Points to revisit from the previous candidate"}</summary>
          {basis.previous.observations.map((p) => (
            <div key={p.id}>
              <b>{p.scene}</b>
              <p>{p.comment}</p>
            </div>
          ))}
        </details>
      )}
      {value.map((point, i) => {
        const originals = scope.find((r) => r.id === point.requirement)?.versions ?? [];
        return (
          <fieldset key={point.id} disabled={busy}>
            <legend>
              {zh ? "修改点 " : "Point "}
              {i + 1}
            </legend>
            <select
              value={point.requirement}
              aria-label={zh ? "关联验收项" : "Requirement"}
              onChange={(e) => {
                const r = scope.find((item) => item.id === e.target.value);
                if (r) edit(point, { requirement: r.id, original: r.versions[0] });
              }}
            >
              {scope.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.content}
                </option>
              ))}
            </select>
            {originals.length > 0 && (
              <select
                aria-label={zh ? "对照原稿" : "Reference original"}
                value={point.original ?? ""}
                onChange={(e) => edit(point, { original: e.target.value || undefined })}
              >
                <option value="">{zh ? "仅关联验收项" : "Requirement only"}</option>
                {originals.map((v) => (
                  <option key={v} value={v}>
                    {zh ? "原稿" : "Original"} · {v}
                  </option>
                ))}
              </select>
            )}
            <input
              required
              maxLength={2048}
              aria-label={zh ? "场景" : "Scene"}
              placeholder={zh ? "在哪里，做了什么？" : "Where and after which action?"}
              value={point.scene}
              onChange={(e) => edit(point, { scene: e.target.value })}
            />
            <textarea
              required
              rows={2}
              maxLength={16384}
              aria-label={zh ? "修改意见" : "Feedback"}
              placeholder={zh ? "实际表现与预期的差异" : "Observed and expected behaviour"}
              value={point.comment}
              onChange={(e) => edit(point, { comment: e.target.value })}
            />
            <button type="button" onClick={() => update(value.filter((row) => row !== point))}>
              {zh ? "移除修改点" : "Remove point"}
            </button>
          </fieldset>
        );
      })}
      <button
        type="button"
        disabled={busy || !scope.length || value.length >= 256}
        onClick={() =>
          update([
            ...value,
            {
              id: crypto.randomUUID(),
              requirement: scope[0]!.id,
              original: scope[0]!.versions[0],
              scene: "",
              comment: "",
            },
          ])
        }
      >
        {zh ? "添加修改点" : "Add feedback point"}
      </button>
    </div>
  );
}
