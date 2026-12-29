import type { ObservationPolicy } from "../../types/agentIntent";

type Props = {
  value: ObservationPolicy;
  onChange: (next: ObservationPolicy) => void;
  disabled: boolean;
  zh: boolean;
};

export function ObserveOptions({ value, onChange, disabled, zh }: Props) {
  return (
    <fieldset className="agent-intents__worker-continuation" disabled={disabled}>
      <legend>{zh ? "观察方式" : "Observation"}</legend>
      <label>
        <input
          type="checkbox"
          checked={value.independent}
          onChange={(event) => onChange({ ...value, independent: event.target.checked })}
        />
        {zh ? "启用独立观察" : "Enable independent observation"}
      </label>
      {value.independent && (
        <label>
          <input
            type="checkbox"
            checked={value.assist}
            onChange={(event) => onChange({ ...value, assist: event.target.checked })}
          />
          {zh ? "允许主 Agent 在下一轮补漏" : "Let the primary agent check for gaps on the next turn"}
        </label>
      )}
      <small className="agent-intents__observation-note">
        {value.independent
          ? zh
            ? "适用于所有项目的讨论与草拟。所选连接将接收可见对话、近期上下文和会话想法，可能产生额外费用。执行与审阅不参与。"
            : "For discussions and drafts in all projects, the selected connection receives visible messages, recent context and session ideas. Extra charges may apply. Execution and review are excluded."
          : zh
            ? "讨论与草拟时由当前 Agent 记录想法，不额外调用模型。"
            : "The current agent records ideas in discussions and drafts without an extra model call."}
      </small>
    </fieldset>
  );
}
