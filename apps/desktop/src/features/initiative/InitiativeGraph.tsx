import { useId, useState } from "react";
import type { InitiativeChangeMaterial, InitiativeCheckResult } from "../../types/session";

type Props = {
  members: InitiativeChangeMaterial[];
  check: InitiativeCheckResult | null;
  stale: boolean;
  zh: boolean;
  onOpen?: ((changeId: string) => void) | undefined;
  onEdit?: ((members: InitiativeChangeMaterial[]) => void) | undefined;
};

import { removeMember } from "./initiativeGraphState";

export function InitiativeGraph({ members, check, stale, zh, onOpen, onEdit }: Props) {
  const [from, setFrom] = useState<string | null>(null);
  const marker = useId();
  const output = members.find(member => member.changeId === from);
  const indexes = new Map(members.map((member, index) => [member.changeId, index]));
  const outcomes = new Map(check?.members.map(item => [item.memberKey, item]));
  const name = (id: string) => members[indexes.get(id) ?? -1]?.title ?? id;
  const changeEdge = (source: string, target: string, connect: boolean) => {
    onEdit?.(members.map(member => member.changeId === target ? {
      ...member,
      dependsOn: connect ? [...new Set([...member.dependsOn, source])] : member.dependsOn.filter(id => id !== source),
    } : member));
    setFrom(null);
  };
  return <div className="initiative-graph" aria-label={zh ? "成员依赖画布" : "Member dependency canvas"}>
    <div className="initiative-graph__layout">
      <svg className="initiative-graph__edges" width="306" height={members.length * 94 + 16} aria-hidden="true">
        <defs><marker id={marker} markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0 0 L8 4 L0 8 Z" /></marker></defs>
        {members.flatMap((member, index) => member.dependsOn.map(id => {
          const source = indexes.get(id);
          if (source === undefined) return null;
          const start = source * 94 + 38;
          const end = index * 94 + 38;
          const exit = start + 46 + (source % 3) * 3;
          const lane = 3 + (source % 4) * 4;
          return <path key={JSON.stringify([id, member.changeId])} d={`M276 ${start} H296 V${exit} H${lane} V${end} H29`} markerEnd={`url(#${marker})`} />;
        }))}
      </svg>
      <ol className="initiative-graph__nodes">
        {members.map(member => {
          const title = member.title ?? member.changeId;
          const result = outcomes.get(member.changeId);
          const status = !stale ? result?.status : undefined;
          const message = status === "passed" ? (zh ? "同依据已通过" : "Passed on matching basis")
            : status === "conflict" ? (zh ? "存在冲突" : "Conflict")
            : status === "notExecuted" ? (zh ? "未执行：前序或材料阻断" : "Not executed: blocked by predecessors or materials")
            : stale ? (zh ? "检查结果已过期" : "Result out of date") : (zh ? "待检查" : "Unchecked");
          return <li key={member.changeId} className="initiative-node" data-check={status ?? "pending"}>
            {onEdit ? <button type="button" className="initiative-node__port initiative-node__port--in"
              aria-label={zh ? `连接至 ${title} 的输入端` : `Connect to ${title} input`}
              disabled={!output || output.changeId === member.changeId}
              onClick={() => { if (output) changeEdge(output.changeId, member.changeId, true); }}>●</button>
              : <span className="initiative-node__port initiative-node__port--in" aria-hidden="true">●</span>}
            <div className="initiative-node__info">
              {onOpen ? <button className="initiative-node__title" type="button" title={title} onClick={() => onOpen(member.changeId)}>{title}</button> : <strong>{title}</strong>}
              <small>{member.stage} · {message}</small>
              {member.dependsOn.length > 0 && <small title={member.dependsOn.map(name).join("、")}>
                {zh ? "直接前序" : "Predecessors"} {member.dependsOn.map(name).join("、")}
              </small>}
              {status && result?.diagnostics?.length ? <details className="initiative-node__diagnostics">
                <summary>{zh ? "诊断" : "Diagnostics"}</summary><pre>{JSON.stringify(result.diagnostics, null, 2)}</pre>
              </details> : null}
            </div>
            {onEdit && <button type="button" className="initiative-node__remove" onClick={() => onEdit(removeMember(members, member.changeId))}
              aria-label={zh ? `移出 ${title}` : `Remove ${title}`}>×</button>}
            {onEdit ? <button type="button" className="initiative-node__port initiative-node__port--out"
              aria-label={zh ? `选择 ${title} 的输出端` : `Select ${title} output`} aria-pressed={output?.changeId === member.changeId}
              onClick={() => setFrom(output?.changeId === member.changeId ? null : member.changeId)}>●</button>
              : <span className="initiative-node__port initiative-node__port--out" aria-hidden="true">●</span>}
          </li>;
        })}
      </ol>
      {onEdit && <ul className="initiative-graph__links" aria-label={zh ? "直接前序连线" : "Direct dependency links"}>
        {members.flatMap(member => member.dependsOn.map(id => <li key={JSON.stringify([id, member.changeId])}>
          <button type="button" onClick={() => changeEdge(id, member.changeId, false)}
            aria-label={zh ? `断开 ${name(id)} → ${name(member.changeId)}` : `Disconnect ${name(id)} → ${name(member.changeId)}`}>
            {name(id)} → {name(member.changeId)} ×
          </button>
        </li>))}
      </ul>}
    </div>
  </div>;
}
