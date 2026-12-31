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
        {zh ? "启用独立观察（共享上下文，可能额外计费）" : "Enable independent observation (shares context, may incur charges)"}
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
    </fieldset>
  );
}
