import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import type { ReactNode } from "react";
import type { ProjectServiceDefinition, StartupTestView } from "../../types/runtime";
import "./WorkspaceDependencyGraph.scss";

type Props = {
  services: ProjectServiceDefinition[];
  targets: string[];
  busy: boolean;
  t: Translation;
  children?: ReactNode;
  testView?: StartupTestView | null;
  onInspect?: (service: ProjectServiceDefinition) => void;
  onSelect: (service: ProjectServiceDefinition) => void;
  onPrepare: () => void;
  onCreate: () => void;
  onDisconnect: (dependency: string, consumer: string) => Promise<void>;
};

export function WorkspaceDependencyGraph({ services, targets, busy, t, children, testView, onInspect, onSelect, onPrepare, onCreate, onDisconnect }: Props) {
  const levels = new Map<string, number>();
  function level(id: string, visiting = new Set<string>()): number {
    if (levels.has(id)) return levels.get(id)!;
    if (visiting.has(id)) return 0;
    const service = services.find((item) => item.id === id);
    const next = new Set(visiting).add(id);
    const result = Math.max(0, ...(service?.dependsOnServiceIds.map((dependency) => level(dependency, next) + 1) ?? []));
    levels.set(id, result);
    return result;
  }
  services.forEach((service) => level(service.id));
  const rows = new Map<number, number>();
  const positions = new Map(services.map((service) => {
    const column = levels.get(service.id)!;
    const row = rows.get(column) ?? 0;
    rows.set(column, row + 1);
    return [service.id, { x: (column + 1) * 280 + 24, y: row * 180 + 40 }];
  }));
  const addX = services.length ? (Math.max(0, ...levels.values()) + 2) * 280 + 24 : 304;
  const width = addX + 220;
  const height = Math.max(1, ...rows.values()) * 180 + 40;
  return <section className="workspace-graph" aria-label={t.environmentGraph} aria-busy={busy}>
    {children}
    <div className="workspace-graph__viewport">
      <div className="workspace-graph__canvas" style={{ width, height }}>
        <svg width={width} height={height}>
          <defs><marker id="workspace-dependency-arrow" markerWidth="8" markerHeight="8" refX="7" refY="3" orient="auto"><path d="M0,0 L0,6 L7,3 z" /></marker></defs>
          {services.filter((service) => service.dependsOnServiceIds.length === 0).map((service) => { const to = positions.get(service.id)!; return <path aria-hidden="true" key={`prepare:${service.id}`} d={`M 220 76 C 260 76, ${to.x - 40} ${to.y + 36}, ${to.x} ${to.y + 36}`} markerEnd="url(#workspace-dependency-arrow)" />; })}
          {services.flatMap((service) => service.dependsOnServiceIds.map((dependency) => {
            const from = positions.get(dependency); const to = positions.get(service.id);
            if (!from || !to) return null;
            const label = `${t.environmentDisconnect}: ${services.find((item) => item.id === dependency)?.name} → ${service.name}`;
            const remove = () => { if (!busy) void onDisconnect(dependency, service.id); };
            return <path className="workspace-graph__edge" role="button" tabIndex={busy ? -1 : 0} aria-label={label} aria-disabled={busy} key={`${dependency}:${service.id}`} d={`M ${from.x + 196} ${from.y + 36} C ${from.x + 238} ${from.y + 36}, ${to.x - 42} ${to.y + 36}, ${to.x} ${to.y + 36}`} markerEnd="url(#workspace-dependency-arrow)" onClick={remove} onKeyDown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); remove(); } }}><title>{label}</title></path>;
          }))}
        </svg>
        <button type="button" className="workspace-graph__node workspace-graph__preparation" style={{ left: 24, top: 40 }} disabled={busy} onClick={onPrepare}><strong>{t.workspacePreparationTitle}</strong><small>{t.environmentPreparationDependency}</small></button>
        {services.map((service) => {
          const position = positions.get(service.id)!;
          const tested = testView?.run?.nodes.find(node => node.service.id === service.id);
          return <div className="workspace-graph__node" key={service.id} style={{ left: position.x, top: position.y }}>
            {targets.includes(service.id) && <span className="workspace-graph__default">{t.environmentDefaultTarget}</span>}
            <button type="button" className="workspace-graph__select" disabled={busy} onClick={() => onSelect(service)}><strong>{service.name}</strong><small>{service.bundle.id}</small></button>
            {tested && <small className="workspace-graph__test">{tested.status ? t.workspaceTestStatus(tested.status) : t.startupTestPending} · {tested.service.bundle.version}</small>}
            {service.bundle.id === "tauri" && onInspect && <ActionButton purpose="assist" type="button" className="workspace-graph__inspect" disabled={busy} onClick={() => onInspect(service)}>{t.workspaceInspectIntegration}</ActionButton>}
          </div>;
        })}
        <button type="button" className="workspace-graph__node workspace-graph__add" style={{ left: addX, top: 40 }} disabled={busy} onClick={onCreate}><span aria-hidden="true">+</span><strong>{t.addService}</strong></button>
      </div>
    </div>
  </section>;
}
