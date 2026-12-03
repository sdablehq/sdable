import { MessagePrimitive } from "@assistant-ui/react";
import type { ComponentProps, ReactNode } from "react";

export type ProcessControl = { expanded: boolean; controls: string; toggle(): void };

export type PartRenderer = NonNullable<ComponentProps<typeof MessagePrimitive.Parts>["children"]>;
type Part = Parameters<PartRenderer>[0]["part"];

function partId(part: Part): string | undefined {
  if (part.type === "tool-call") return part.toolCallId;
  if (part.type === "data" && part.name === "sdable-content-range") return part.id;
  if (part.type === "data" && part.name === "sdable-content-block") return part.id;
  if (part.type !== "text" && part.type !== "reasoning") return undefined;
  const id = part.providerMetadata?.sdable?.partId;
  return typeof id === "string" ? id : undefined;
}

export const processRowId = (owner: string, id: string) => `process-${encodeURIComponent(owner)}-${encodeURIComponent(id)}`;

export function AssistantProcessParts({ ids, header, children, expanded, ownerId }: {
  ids: Set<string>;
  header: ReactNode;
  children: PartRenderer;
  expanded: boolean;
  ownerId: string;
}) {
  const rowId = (id: string) => processRowId(ownerId, id);
  return <>{header}<MessagePrimitive.Parts>{(info) => {
    const id = partId(info.part);
    const process = id !== undefined && ids.has(id);
    return <div id={id === undefined ? undefined : rowId(id)} hidden={process && !expanded}
      data-reading-part={JSON.stringify([ownerId, id])}>
      {!process || expanded ? children(info) : null}
    </div>;
  }}</MessagePrimitive.Parts></>;
}
