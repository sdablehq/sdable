import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  BaseEdge, EdgeToolbar, Handle, MarkerType, Position, ReactFlow,
  getSmoothStepPath, type Connection, type Edge, type EdgeProps, type EdgeTypes,
  type Node, type NodeProps, type NodeTypes,
} from "@xyflow/react";
import dagre from "@dagrejs/dagre";
import "@xyflow/react/dist/style.css";
import { DeleteIcon } from "../../components/ui/icons";
import type { InitiativeChangeMaterial, InitiativeCheckResult } from "../../types/session";

const NODE_WIDTH = 168;
const NODE_HEIGHT = 44;

type CanvasNodeData = {
  changeId: string;
  title: string;
  status: string;
  onOpen?: ((changeId: string) => void) | undefined;
};
type CanvasEdgeData = {
  removeLabel: string;
  onRemove: () => void;
};
type CanvasNode = Node<CanvasNodeData, "initiative">;
type CanvasEdge = Edge<CanvasEdgeData, "initiative">;

const InitiativeNodeView = memo(({ data }: NodeProps<CanvasNode>) => (
  <div className="initiative-node" data-check={data.status}>
    <Handle className="initiative-node__handle" type="target" position={Position.Left} />
    {data.onOpen
      ? <button type="button" className="initiative-node__title" title={data.title} onClick={() => data.onOpen?.(data.changeId)}>{data.title}</button>
      : <strong className="initiative-node__title">{data.title}</strong>}
    <Handle className="initiative-node__handle" type="source" position={Position.Right} />
  </div>
));

const InitiativeEdgeView = ({ id, data, selected, sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, markerEnd }: EdgeProps<CanvasEdge>) => {
  const [active, setActive] = useState(false);
  const [focused, setFocused] = useState(false);
  const shown = active || focused || selected;
  const hide = useRef<ReturnType<typeof setTimeout>>(undefined);
  const show = () => {
    if (hide.current !== undefined) clearTimeout(hide.current);
    hide.current = undefined;
    setActive(true);
  };
  const scheduleHide = () => {
    if (hide.current !== undefined) clearTimeout(hide.current);
    hide.current = setTimeout(() => { hide.current = undefined; setActive(false); }, 240);
  };
  useEffect(() => () => { if (hide.current !== undefined) clearTimeout(hide.current); }, []);
  const [path, labelX, labelY] = getSmoothStepPath({ sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition });
  return <>
    <g onMouseEnter={show} onMouseLeave={scheduleHide}>
      <BaseEdge id={id} path={path} interactionWidth={20} {...(markerEnd ? { markerEnd } : {})} />
    </g>
    <EdgeToolbar edgeId={id} x={labelX} y={labelY} isVisible
      className="initiative-edge__toolbar"
      style={{ opacity: shown ? 1 : 0, pointerEvents: shown ? "all" : "none", transition: "opacity 120ms ease" }}
      onMouseEnter={show} onMouseLeave={scheduleHide}>
      <button type="button" className="initiative-edge__remove" aria-label={data?.removeLabel}
        onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} onClick={() => data?.onRemove()}>
        <DeleteIcon size={14} aria-hidden="true" />
      </button>
    </EdgeToolbar>
  </>;
};

const nodeTypes: NodeTypes = { initiative: InitiativeNodeView };
const edgeTypes: EdgeTypes = { initiative: InitiativeEdgeView };

function layoutNodes(members: InitiativeChangeMaterial[]) {
  const graph = new dagre.graphlib.Graph();
  graph.setDefaultEdgeLabel(() => ({}));
  graph.setGraph({ rankdir: "LR", nodesep: 24, ranksep: 72, marginx: 12, marginy: 12 });
  for (const member of members) graph.setNode(member.changeId, { width: NODE_WIDTH, height: NODE_HEIGHT });
  for (const member of members) {
    for (const previous of member.dependsOn) {
      if (graph.hasNode(previous)) graph.setEdge(previous, member.changeId);
    }
  }
  dagre.layout(graph);
  return new Map(members.map(member => {
    const point = graph.node(member.changeId);
    return [member.changeId, { x: point.x - NODE_WIDTH / 2, y: point.y - NODE_HEIGHT / 2 }];
  }));
}

function reachesTarget(from: string, target: string, members: Map<string, InitiativeChangeMaterial>, seen = new Set<string>()): boolean {
  if (from === target) return true;
  if (seen.has(from)) return false;
  seen.add(from);
  return (members.get(from)?.dependsOn ?? []).some(previous => reachesTarget(previous, target, members, seen));
}

export function wouldCreateCycle(members: InitiativeChangeMaterial[], source: string, target: string): boolean {
  if (source === target) return true;
  return reachesTarget(source, target, new Map(members.map(member => [member.changeId, member])));
}

type Props = {
  members: InitiativeChangeMaterial[];
  check: InitiativeCheckResult | null;
  stale: boolean;
  zh: boolean;
  checkAction?: ReactNode;
  onOpen?: ((changeId: string) => void) | undefined;
  onEdit?: ((members: InitiativeChangeMaterial[]) => void) | undefined;
};

export function InitiativeCanvas({ members, check, stale, zh, checkAction, onOpen, onEdit }: Props) {
  const container = useRef<HTMLDivElement>(null);
  const [hasCanvasSize, setHasCanvasSize] = useState(false);
  useEffect(() => {
    if (!container.current) return;
    // A reopened dialog can mount the graph before showModal() gives it a size.
    const observer = new ResizeObserver(([entry]) => {
      if (entry && entry.contentRect.width > 0 && entry.contentRect.height > 0) {
        observer.disconnect();
        setHasCanvasSize(true);
      }
    });
    observer.observe(container.current);
    return () => observer.disconnect();
  }, []);
  const positions = useMemo(() => layoutNodes(members), [members]);
  const outcomes = useMemo(() => new Map(check?.members.map(item => [item.memberKey, item.status]) ?? []), [check]);
  const byId = useMemo(() => new Map(members.map(member => [member.changeId, member])), [members]);
  const nodes = useMemo<CanvasNode[]>(() => members.map(member => ({
    id: member.changeId,
    type: "initiative",
    position: positions.get(member.changeId) ?? { x: 0, y: 0 },
    data: {
      changeId: member.changeId,
      title: member.title ?? member.changeId,
      status: !stale ? outcomes.get(member.changeId) ?? "pending" : "pending",
      onOpen,
    },
    draggable: false,
  })), [members, positions, outcomes, onOpen, stale]);
  const edges = useMemo<CanvasEdge[]>(() => members.flatMap(member => member.dependsOn.map(previous => {
    const source = byId.get(previous);
    const target = member;
    return {
      id: `${previous}->${member.changeId}`,
      type: "initiative",
      source: previous,
      target: member.changeId,
      markerEnd: { type: MarkerType.ArrowClosed, width: 16, height: 16 },
      data: {
        removeLabel: zh
          ? `断开 ${source?.title ?? previous} → ${target.title ?? target.changeId}`
          : `Disconnect ${source?.title ?? previous} → ${target.title ?? target.changeId}`,
        onRemove: () => onEdit?.(members.map(item => item.changeId === member.changeId
          ? { ...item, dependsOn: item.dependsOn.filter(id => id !== previous) }
          : item)),
      },
    };
  })), [members, byId, onEdit, zh]);
  const isValidConnection = (connection: Connection | Edge) => {
    const { source, target } = connection;
    return Boolean(source && target && !wouldCreateCycle(members, source, target));
  };
  const connect = (connection: Connection) => {
    if (!isValidConnection(connection) || !onEdit) return;
    const source = connection.source;
    const target = connection.target;
    onEdit(members.map(member => member.changeId === target
      ? { ...member, dependsOn: [...new Set([...member.dependsOn, source])].sort() }
      : member));
  };
  return <div ref={container} className="initiative-canvas" aria-label={zh ? "成员依赖画布" : "Member dependency canvas"}>
    {checkAction && <div className="initiative-canvas__check">{checkAction}</div>}
    {members.length === 0 && <p className="initiative-canvas__empty">{zh ? "此专项暂无成员。" : "This initiative has no members."}</p>}
    {hasCanvasSize && nodes.length > 0 && <ReactFlow nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes}
      nodesDraggable={false} nodesConnectable={Boolean(onEdit)} edgesFocusable
      isValidConnection={isValidConnection} {...(onEdit ? { onConnect: connect } : {})}
      fitView minZoom={0.2} proOptions={{ hideAttribution: true }} />}
  </div>;
}
