import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import type { ApplicationCommandError } from "../../lib/errors";
import { useState } from "react";
import { invoke } from "../../lib/desktop";
import { AddIcon, FolderIcon, RefreshIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";

type NodeRuntimePanelProps = {
  showOpenSpec?: boolean;
  runtime: OpenSpecRuntimeStatus | null;
  historical?: boolean;
  refreshing: boolean;
  busy: boolean;
  error: string | ApplicationCommandError | null;
  onRefresh: () => void;
  onSelect: (command: string | null) => void;
  onChoose: () => void;
  t: Translation;
};

export function NodeRuntimePanel({ showOpenSpec = true, runtime, historical = false, refreshing, busy, error, onRefresh, onSelect, onChoose, t }: NodeRuntimePanelProps) {
  const [opening, setOpening] = useState<string | null>(null);
  async function openFolder(command: string) {

    setOpening(command);
    try {
      await invoke("reveal_node_runtime_directory", { command });
    } catch {  } finally {
      setOpening(null);
    }
  }
  const selected = runtime?.node;
  const activeCommand = selected?.command ?? null;
  const operationBusy = refreshing || busy;

  return <div className="node-runtime-panel">
    <SettingsGroup title={t.nodeRuntimeTitle} className="node-runtime-group">
      <div className="node-runtime-toolbar">
        <IconButton purpose="assist" className={refreshing ? "agent-refresh agent-refresh--active" : "agent-refresh"} label={t.agentRefresh} onClick={onRefresh} disabled={operationBusy}><RefreshIcon size={14} aria-hidden="true" /></IconButton>
        <ActionButton purpose="entry" onClick={onChoose} disabled={operationBusy}><AddIcon size={14} aria-hidden="true" />{t.runtimeChoose}</ActionButton>
      </div>
      {runtime && <EnvironmentCheckList checks={runtime.checks} historical={historical} t={t} />}
      <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />


      <div className="node-runtime-cells">
        {runtime?.nodeCandidates.map((candidate) => {
          const active = activeCommand === candidate.command || (runtime.nodeSelection === "automatic" && candidate.command === runtime.node.command);
          return <div className={active ? "node-runtime-cell active" : "node-runtime-cell"} key={`${candidate.source}:${candidate.command}`}>
            <button type="button" className="node-runtime-cell__select" aria-pressed={active} onClick={() => (!active || runtime.nodeSelection === "automatic") && candidate.command && onSelect(candidate.command)} disabled={operationBusy}>
              <span>
                <strong>{candidate.version ? `v${candidate.version.replace(/^v/i, "")}` : t.notAvailable}</strong>
                <small className={candidate.npm ? "node-runtime-cell__status" : "node-runtime-cell__status node-runtime-cell__status--missing"}>{candidate.npm ? `npm ${candidate.npm.version.replace(/^v/i, "")}` : t.runtimeNpmMissing}</small>
                {active && <b aria-label={t.runtimeSelected}>✓</b>}
              </span>
              <code title={candidate.command ?? undefined}>{candidate.command ?? "—"}</code>
            </button>
            <IconButton purpose="assist" className="node-runtime-cell__folder" label={t.openFolder} disabled={!candidate.command || opening !== null} onClick={(event) => { event.stopPropagation(); if (candidate.command) void openFolder(candidate.command); }}><FolderIcon size={14} aria-hidden="true" /></IconButton>
          </div>;
        })}
      </div>
    </SettingsGroup>

    {showOpenSpec && <SettingsGroup title={t.openSpecName} className="node-runtime-static">
      <SettingsRow label={t.version} description={t.builtIn}>{runtime?.cliVersion ?? t.notAvailable}</SettingsRow>
    </SettingsGroup>}
  </div>;
}
