import type { HTMLAttributes, ReactElement, ReactNode } from "react";
import "./ActionGroup.scss";

type ActionGroupProps = Omit<HTMLAttributes<HTMLElement>, "children"> & {
  as?: "div" | "footer" | "span";
  secondary?: ReactNode;
  primary?: ReactElement | false | null | undefined;
};

export function ActionGroup({ as: Element = "div", secondary, primary, className = "", ...props }: ActionGroupProps) {
  return <Element className={`action-group ${className}`.trim()} {...props}>
    {secondary}
    {primary}
  </Element>;
}
