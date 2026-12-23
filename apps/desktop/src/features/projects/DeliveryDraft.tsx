import { useState } from "react";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import type { Change, DeliveryDefinition } from "../../types/change";
import { DeliveryFields, validScope } from "./DeliveryFields";
import { DeliveryDiscussion } from "./DeliveryDiscussion";
import { DeliveryRead } from "./DeliveryRead";
import { ActionButton } from "../../components/ui/ActionButton";

type Props = {
  change: Change;
  editable: boolean;
  zh: boolean;
  busy: boolean;
  save: (change: Change, delivery: DeliveryDefinition, done: () => void) => Promise<void>;
};
export function DeliveryDraft({ change, editable, zh, busy, save }: Props) {
  const [draft, edit] = useState<{ basis: number; value: DeliveryDefinition }>();
  useUnsavedDraft(change.projectId, "delivery-draft", Boolean(draft));
  const { projectId, delivery } = change;
  if (!draft)
    return (
      <>
        {delivery && (
          <DeliveryRead project={projectId} delivery={delivery} zh={zh} hidePlan={delivery.plan === change.description} />
        )}
        {editable && delivery && change.stage === "Draft" && <DeliveryDiscussion change={change} zh={zh} disabled={busy} />}
        {editable && change.stage === "Draft" && (
          <div className="delivery-scope">
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                edit({
                  basis: change.revision,
                  value: delivery ?? {
                    plan: change.description || change.title,
                    requirements: [],
                    materials: [],
                  },
                })
              }
            >
              {delivery ? (zh ? "编辑交付依据" : "Edit delivery scope") : zh ? "补充交付依据" : "Define delivery scope"}
            </button>
          </div>
        )}
      </>
    );
  const stale = draft.basis !== change.revision || !editable;
  return (
    <div className="delivery-scope">
      <label>
        {zh ? "交付方案" : "Delivery plan"}
        <textarea
          rows={5}
          disabled={busy || stale}
          value={draft.value.plan}
          onChange={(e) => edit({ ...draft, value: { ...draft.value, plan: e.target.value } })}
        />
      </label>
      <fieldset disabled={busy || stale}>
        <DeliveryFields
          project={projectId}
          destination={change.destinationRef}
          value={draft.value}
          zh={zh}
          update={(value) =>
            edit({ ...draft, value: value ?? { plan: draft.value.plan, requirements: [], materials: [] } })
          }
        />
      </fieldset>
      {stale && (
        <p role="alert">
          {zh ? "草稿已变化，请核对新版本再编辑。" : "The draft changed. Check the latest version before editing."}
        </p>
      )}
      <div className="delivery-row">
        <ActionButton purpose="assist" disabled={busy} onClick={() => edit(undefined)}>
          {zh ? "取消" : "Cancel"}
        </ActionButton>
        <ActionButton
          purpose="advance"
          disabled={stale || busy || !draft.value.plan.trim() || !validScope(draft.value)}
          onClick={() => void save(change, draft.value, () => edit(undefined))}
        >
          {zh ? "保存交付依据" : "Save delivery scope"}
        </ActionButton>
      </div>
    </div>
  );
}
