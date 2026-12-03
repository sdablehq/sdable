import type { ComponentProps, ReactNode } from "react";
import { useSessionViewIds } from "../chat/ChatWorkspace";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import { SubagentSessionsPopover } from "./SubagentSessionsPopover";

type Props = {
  definition: Omit<ComponentProps<typeof DefinitionPlanWorkspace>, "children">;
  subsessions?: ComponentProps<typeof SubagentSessionsPopover> | undefined;
  children: ReactNode;
};

export function SessionViews({ definition, subsessions, children }: Props) {
  const selected = useSessionViewIds();
  return <DefinitionPlanWorkspace key="definition-plan" {...definition}>
    {selected.includes("subsessions") && subsessions && <SubagentSessionsPopover key="subsessions" {...subsessions} />}
    {children}
  </DefinitionPlanWorkspace>;
}
