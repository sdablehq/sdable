import { AgentMark } from "./AgentMark";

type AgentIconProps = {
  agent: string;
  className?: string;
};

export function AgentIcon({ agent, className = "" }: AgentIconProps) {
  return <span className={`agent-brand-icon agent-brand-icon--${agent} ${className}`.trim()} aria-hidden="true">
    <AgentMark agent={agent} />
  </span>;
}
