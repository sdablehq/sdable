import { createContext, useContext, type ComponentType, type ReactNode } from "react";

export const workDestination = /^sdable-(space|change|experiment|artifact|conversation):([^\s/?#]+)$/;

type Props = { href: string; children: ReactNode };
export const MarkdownMentionRenderer = createContext<ComponentType<Props> | null>(null);

export function MarkdownMention(props: Props) {
  const Renderer = useContext(MarkdownMentionRenderer);
  return Renderer ? <Renderer {...props} /> : <>{props.children}</>;
}
