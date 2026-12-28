import { createContext, type ComponentType, type ReactNode } from "react";

export const workDestination = /^sdable-(space|change|experiment|artifact|conversation):([^\s/?#]+)$/;

// A document outside a project can display the label but cannot resolve the target.
export const MarkdownWorkLink = createContext<ComponentType<{ href: string; children: ReactNode }>>(
  ({ children }) => children,
);
